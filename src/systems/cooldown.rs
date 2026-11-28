use crate::models::{VexoraError, VexoraResult};
use dashmap::DashMap;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// In-memory sliding-window anti-spam guard for Discord interactions.
#[derive(Debug)]
pub struct AntiSpamGuard {
    windows: DashMap<String, VecDeque<Instant>>,
    max_requests: usize,
    window: Duration,
}

impl Default for AntiSpamGuard {
    fn default() -> Self {
        Self::new(8, Duration::from_secs(4))
    }
}

impl AntiSpamGuard {
    pub fn new(max_requests: usize, window: Duration) -> Self {
        Self {
            windows: DashMap::new(),
            max_requests,
            window,
        }
    }

    /// Checks and records an interaction for `user_id`.
    pub fn check(&self, user_id: &str) -> VexoraResult<()> {
        let now = Instant::now();
        let mut entry = self.windows.entry(user_id.to_string()).or_default();
        while let Some(front) = entry.front() {
            if now.duration_since(*front) > self.window {
                entry.pop_front();
            } else {
                break;
            }
        }
        if entry.len() >= self.max_requests {
            return Err(VexoraError::RateLimited);
        }
        entry.push_back(now);
        Ok(())
    }
}
