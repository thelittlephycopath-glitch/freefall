//! Provider-neutral asynchronous model routing with capability-aware fallback.

use std::future::Future;
use std::pin::Pin;

pub type ProviderFuture<'a> = Pin<Box<dyn Future<Output = Result<ModelResponse, ProviderError>> + Send + 'a>>;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProviderCapabilities {
    pub text: bool,
    pub vision: bool,
    pub audio: bool,
    pub tool_use: bool,
    pub streaming: bool,
}

impl ProviderCapabilities {
    pub fn supports(self, required: Self) -> bool {
        (!required.text || self.text) && (!required.vision || self.vision)
            && (!required.audio || self.audio) && (!required.tool_use || self.tool_use)
            && (!required.streaming || self.streaming)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderDescriptor {
    pub id: String,
    pub priority: u16,
    pub free_tier: bool,
    pub enabled: bool,
    pub capabilities: ProviderCapabilities,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModelRequest {
    pub prompt: String,
    pub system: Option<String>,
    pub model: Option<String>,
    pub required: ProviderCapabilities,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModelResponse {
    pub text: String,
    pub model: String,
    pub provider_id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderErrorKind { RateLimited, Unavailable, Timeout, Authentication, Unsupported, InvalidRequest, Other }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderError {
    pub kind: ProviderErrorKind,
    pub message: String,
    pub retry_after_ms: Option<u64>,
}

impl ProviderError {
    pub fn new(kind: ProviderErrorKind, message: impl Into<String>) -> Self {
        Self { kind, message: message.into(), retry_after_ms: None }
    }
    fn permits_fallback(&self) -> bool { self.kind != ProviderErrorKind::InvalidRequest }
}

pub trait ModelProvider: Send + Sync {
    fn descriptor(&self) -> ProviderDescriptor;
    fn generate<'a>(&'a self, request: &'a ModelRequest) -> ProviderFuture<'a>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderAttempt {
    pub provider_id: String,
    pub kind: ProviderErrorKind,
    pub message: String,
    pub retry_after_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouterError { pub message: String, pub attempts: Vec<ProviderAttempt> }

struct ProviderSlot { descriptor: ProviderDescriptor, provider: Box<dyn ModelProvider> }

/// Free-tier providers are preferred by default, with deterministic priority
/// ordering and fallback when a provider is unavailable or misconfigured.
pub struct ModelRouter { prefer_free: bool, providers: Vec<ProviderSlot> }

impl ModelRouter {
    pub fn new(prefer_free: bool) -> Self { Self { prefer_free, providers: Vec::new() } }

    pub fn register<P: ModelProvider + 'static>(&mut self, provider: P) -> Result<(), String> {
        let descriptor = provider.descriptor();
        if descriptor.id.trim().is_empty() { return Err("provider id cannot be empty".into()); }
        if self.providers.iter().any(|slot| slot.descriptor.id == descriptor.id) {
            return Err(format!("provider already registered: {}", descriptor.id));
        }
        self.providers.push(ProviderSlot { descriptor, provider: Box::new(provider) });
        self.providers.sort_by_key(|slot| {
            let tier = if self.prefer_free && slot.descriptor.free_tier { 0u8 } else { 1u8 };
            (tier, slot.descriptor.priority)
        });
        Ok(())
    }

    pub fn provider_ids(&self) -> Vec<&str> {
        self.providers.iter().filter(|p| p.descriptor.enabled).map(|p| p.descriptor.id.as_str()).collect()
    }

    pub async fn generate(&self, request: &ModelRequest) -> Result<ModelResponse, RouterError> {
        let mut attempts = Vec::new();
        let mut eligible = 0usize;
        for slot in &self.providers {
            if !slot.descriptor.enabled || !slot.descriptor.capabilities.supports(request.required) { continue; }
            eligible += 1;
            match slot.provider.generate(request).await {
                Ok(mut response) => { response.provider_id = slot.descriptor.id.clone(); return Ok(response); }
                Err(error) => {
                    let can_fallback = error.permits_fallback();
                    attempts.push(ProviderAttempt { provider_id: slot.descriptor.id.clone(), kind: error.kind,
                        message: error.message, retry_after_ms: error.retry_after_ms });
                    if !can_fallback { return Err(RouterError { message: "request rejected; provider fallback stopped".into(), attempts }); }
                }
            }
        }
        let message = if eligible == 0 { "no enabled provider supports the requested capabilities" }
            else { "all eligible providers failed" };
        Err(RouterError { message: message.into(), attempts })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future;

    struct FakeProvider { desc: ProviderDescriptor, result: Result<ModelResponse, ProviderError> }
    impl ModelProvider for FakeProvider {
        fn descriptor(&self) -> ProviderDescriptor { self.desc.clone() }
        fn generate<'a>(&'a self, _request: &'a ModelRequest) -> ProviderFuture<'a> {
            Box::pin(future::ready(self.result.clone()))
        }
    }
    fn desc(id: &str, free_tier: bool, priority: u16) -> ProviderDescriptor {
        ProviderDescriptor { id: id.into(), priority, free_tier, enabled: true,
            capabilities: ProviderCapabilities { text: true, ..Default::default() } }
    }
    fn block_on<F: Future>(future: F) -> F::Output {
        use std::task::{Context, Poll, Waker};
        let waker = Waker::noop();
        let mut context = Context::from_waker(waker);
        let mut future = std::pin::pin!(future);
        loop { match future.as_mut().poll(&mut context) {
            Poll::Ready(value) => return value,
            Poll::Pending => std::thread::yield_now(),
        }}
    }
    #[test]
    fn prefers_free_provider_then_falls_back() {
        let mut router = ModelRouter::new(true);
        router.register(FakeProvider { desc: desc("free", true, 9),
            result: Err(ProviderError::new(ProviderErrorKind::Unavailable, "offline")) }).unwrap();
        router.register(FakeProvider { desc: desc("backup", false, 0),
            result: Ok(ModelResponse { text: "ok".into(), model: "backup-model".into(), provider_id: String::new() }) }).unwrap();
        let request = ModelRequest { prompt: "hello".into(), required: ProviderCapabilities { text: true, ..Default::default() }, ..Default::default() };
        assert_eq!(block_on(router.generate(&request)).unwrap().provider_id, "backup");
    }
    #[test]
    fn skips_provider_without_required_vision() {
        let mut router = ModelRouter::new(true);
        router.register(FakeProvider { desc: desc("text-only", true, 0), result: Ok(ModelResponse::default()) }).unwrap();
        let request = ModelRequest { required: ProviderCapabilities { vision: true, ..Default::default() }, ..Default::default() };
        assert!(block_on(router.generate(&request)).unwrap_err().attempts.is_empty());
    }
}
