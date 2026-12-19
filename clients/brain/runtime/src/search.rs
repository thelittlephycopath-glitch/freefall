//! Bounded parallel online-search orchestration. The concrete provider owns HTTP,
//! authentication, cancellation and per-request timeout behavior; this module
//! keeps the runtime provider-neutral and dependency-free.

use std::future::{poll_fn, Future};
use std::pin::Pin;
use std::task::Poll;

pub type SearchFuture<'a> = Pin<Box<dyn Future<Output = Result<Vec<SearchHit>, SearchError>> + Send + 'a>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub title: String,
    pub url: String,
    pub snippet: String,
    pub published_at_unix: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchError {
    pub message: String,
}

pub trait SearchBackend: Send + Sync {
    /// Implementations should apply a short provider timeout and return promptly.
    fn search<'a>(&'a self, query: &'a str) -> SearchFuture<'a>;
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SearchOutcome {
    pub hits: Vec<SearchHit>,
    pub queries_started: usize,
    pub queries_succeeded: usize,
    pub queries_failed: usize,
}

pub struct SearchCoordinator<B> {
    backend: B,
    max_parallel: usize,
}

impl<B: SearchBackend> SearchCoordinator<B> {
    pub fn new(backend: B) -> Self {
        Self { backend, max_parallel: 4 }
    }

    pub fn with_max_parallel(mut self, max_parallel: usize) -> Self {
        self.max_parallel = max_parallel.clamp(1, 4);
        self
    }

    /// Polls every provider future in the same task, allowing network I/O to
    /// overlap without introducing a runtime dependency or spawning threads.
    /// Query expansion belongs to the local model; this layer caps fan-out.
    pub async fn search(&self, queries: &[String], now_unix: u64) -> SearchOutcome {
        let cleaned: Vec<String> = queries.iter()
            .map(|q| q.trim())
            .filter(|q| !q.is_empty())
            .map(str::to_owned)
            .fold(Vec::new(), |mut acc, q| {
                let key = q.to_lowercase();
                if !acc.iter().any(|seen: &String| seen.to_lowercase() == key) {
                    acc.push(q);
                }
                acc
            })
            .into_iter()
            .take(self.max_parallel)
            .collect();

        let mut pending: Vec<Option<SearchFuture<'_>>> = cleaned.iter()
            .map(|query| Some(self.backend.search(query)))
            .collect();
        let mut completed: Vec<Option<Result<Vec<SearchHit>, SearchError>>> =
            std::iter::repeat_with(|| None).take(pending.len()).collect();

        poll_fn(|cx| {
            let mut all_done = true;
            for (index, slot) in pending.iter_mut().enumerate() {
                if let Some(future) = slot {
                    match future.as_mut().poll(cx) {
                        Poll::Ready(result) => {
                            completed[index] = Some(result);
                            *slot = None;
                        }
                        Poll::Pending => all_done = false,
                    }
                }
            }
            if all_done { Poll::Ready(()) } else { Poll::Pending }
        }).await;

        let mut outcome = SearchOutcome {
            queries_started: cleaned.len(),
            ..SearchOutcome::default()
        };
        for result in completed.into_iter().flatten() {
            match result {
                Ok(mut hits) => {
                    outcome.queries_succeeded += 1;
                    outcome.hits.append(&mut hits);
                }
                Err(_) => outcome.queries_failed += 1,
            }
        }

        outcome.hits.sort_by(|a, b| {
            relevance_score(b, &cleaned, now_unix)
                .cmp(&relevance_score(a, &cleaned, now_unix))
        });
        let mut seen = std::collections::BTreeSet::new();
        outcome.hits.retain(|hit| {
            let key = hit.url.split('#').next().unwrap_or(&hit.url)
                .trim_end_matches('/').to_lowercase();
            !key.is_empty() && seen.insert(key)
        });
        outcome
    }
}

fn relevance_score(hit: &SearchHit, queries: &[String], now_unix: u64) -> i64 {
    let haystack = format!("{} {}", hit.title.to_lowercase(), hit.snippet.to_lowercase());
    let mut score = 0i64;
    for query in queries {
        for term in query.split_whitespace().filter(|term| term.len() > 2) {
            if hit.title.to_lowercase().contains(term) { score += 5; }
            else if haystack.contains(term) { score += 2; }
        }
    }
    if let Some(published) = hit.published_at_unix {
        let age_days = now_unix.saturating_sub(published) / 86_400;
        score += (30i64 - age_days.min(30) as i64).max(0);
    }
    score
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future;

    struct FakeSearch;
    impl SearchBackend for FakeSearch {
        fn search<'a>(&'a self, query: &'a str) -> SearchFuture<'a> {
            let q = query.to_owned();
            Box::pin(future::ready(Ok(vec![SearchHit {
                title: format!("Result {q}"), url: format!("https://example.test/{q}"),
                snippet: q, published_at_unix: None,
            }])))
        }
    }

    fn block_on<F: Future>(future: F) -> F::Output {
        use std::task::{Context, Waker};
        let waker = Waker::noop();
        let mut cx = Context::from_waker(waker);
        let mut future = std::pin::pin!(future);
        loop {
            if let Poll::Ready(value) = future.as_mut().poll(&mut cx) { return value; }
            std::thread::yield_now();
        }
    }

    #[test]
    fn caps_fanout_at_four_and_deduplicates_queries_and_urls() {
        let coordinator = SearchCoordinator::new(FakeSearch);
        let queries = vec!["rust".into(), "android".into(), "rust".into(), "voice".into(), "memory".into(), "extra".into()];
        let result = block_on(coordinator.search(&queries, 1_800_000_000));
        assert_eq!(result.queries_started, 4);
        assert_eq!(result.queries_succeeded, 4);
        assert_eq!(result.hits.len(), 4);
    }

    #[test]
    fn concurrency_can_be_lowered_but_never_exceeds_four() {
        let result = block_on(SearchCoordinator::new(FakeSearch).with_max_parallel(2)
            .search(&["a".into(), "b".into(), "c".into()], 0));
        assert_eq!(result.queries_started, 2);
    }
}
