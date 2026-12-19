//! Conservative, reversible context processing inspired by Headroom and Caveman.
//!
//! A transform is accepted only when it makes input smaller. Exact originals
//! are stored before a recovery handle is returned. Failed transforms preserve
//! the last valid input.

use std::collections::BTreeMap;

pub trait ContextTransform: Send + Sync {
    fn name(&self) -> &'static str;
    fn transform(&self, input: &str) -> Result<Option<String>, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransformFailure { pub transform: String, pub message: String }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextResult {
    pub content: String,
    pub recovery_handle: Option<String>,
    pub original_bytes: usize,
    pub processed_bytes: usize,
    pub failures: Vec<TransformFailure>,
}

#[derive(Debug, Default)]
pub struct ContextStore { originals: BTreeMap<String, String>, next_id: u64 }

impl ContextStore {
    fn save(&mut self, original: &str) -> String {
        self.next_id = self.next_id.saturating_add(1);
        let handle = format!("ctx-{:016x}", self.next_id);
        self.originals.insert(handle.clone(), original.to_string());
        handle
    }
    pub fn recover(&self, handle: &str) -> Option<&str> { self.originals.get(handle).map(String::as_str) }
    pub fn forget(&mut self, handle: &str) -> bool { self.originals.remove(handle).is_some() }
    pub fn len(&self) -> usize { self.originals.len() }
    pub fn is_empty(&self) -> bool { self.originals.is_empty() }
}

#[derive(Debug, Default)]
pub struct ContextPipeline { store: ContextStore }

impl ContextPipeline {
    pub fn process(&mut self, input: &str, transforms: &[&dyn ContextTransform]) -> ContextResult {
        let mut content = input.to_string();
        let mut failures = Vec::new();
        for transform in transforms {
            match transform.transform(&content) {
                Ok(Some(candidate)) if candidate.len() < content.len() => content = candidate,
                Ok(_) => {},
                Err(message) => failures.push(TransformFailure { transform: transform.name().into(), message }),
            }
        }
        let recovery_handle = if content.len() < input.len() { Some(self.store.save(input)) } else { None };
        ContextResult { original_bytes: input.len(), processed_bytes: content.len(), content, recovery_handle, failures }
    }
    pub fn recover(&self, handle: &str) -> Option<&str> { self.store.recover(handle) }
    pub fn forget(&mut self, handle: &str) -> bool { self.store.forget(handle) }
    pub fn stored_originals(&self) -> usize { self.store.len() }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct WhitespaceCompressor;
    impl ContextTransform for WhitespaceCompressor {
        fn name(&self) -> &'static str { "test-whitespace" }
        fn transform(&self, input: &str) -> Result<Option<String>, String> {
            Ok(Some(input.split_whitespace().collect::<Vec<_>>().join(" ")))
        }
    }
    #[test]
    fn smaller_context_has_exact_recovery_copy() {
        let mut pipeline = ContextPipeline::default();
        let original = "alpha   beta   gamma";
        let result = pipeline.process(original, &[&WhitespaceCompressor]);
        let handle = result.recovery_handle.unwrap();
        assert!(result.processed_bytes < result.original_bytes);
        assert_eq!(pipeline.recover(&handle), Some(original));
        assert!(pipeline.forget(&handle));
        assert_eq!(pipeline.recover(&handle), None);
    }
    #[test]
    fn expansion_is_never_accepted() {
        struct Expander;
        impl ContextTransform for Expander {
            fn name(&self) -> &'static str { "expander" }
            fn transform(&self, _input: &str) -> Result<Option<String>, String> { Ok(Some("much longer output".into())) }
        }
        let mut pipeline = ContextPipeline::default();
        let result = pipeline.process("tiny", &[&Expander]);
        assert_eq!(result.content, "tiny");
        assert!(result.recovery_handle.is_none());
    }
}
