use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct RateLimiter {
    buckets: Mutex<HashMap<String, VecDeque<Instant>>>,
}

impl RateLimiter {
    /// Checks whether `key` is within `max_calls` inside the trailing `window_secs` window.
    pub fn check_and_record(
        &self,
        key: &str,
        max_calls: usize,
        window_secs: u64,
    ) -> Result<(), String> {
        let now = Instant::now();
        let window = Duration::from_secs(window_secs.max(1));
        let mut guard = self
            .buckets
            .lock()
            .map_err(|_| "Rate limiter lock poisoned".to_string())?;
        let queue = guard.entry(key.to_string()).or_default();

        while let Some(oldest) = queue.front() {
            if now.duration_since(*oldest) >= window {
                queue.pop_front();
            } else {
                break;
            }
        }

        if queue.len() >= max_calls {
            return Err(format!(
                "RATE_LIMITED: Too many '{key}' requests. Wait a few seconds and retry."
            ));
        }

        queue.push_back(now);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rate_limiter_blocks_excess_calls() {
        let limiter = RateLimiter::default();
        assert!(limiter.check_and_record("ask", 2, 60).is_ok());
        assert!(limiter.check_and_record("ask", 2, 60).is_ok());
        let blocked = limiter.check_and_record("ask", 2, 60);
        assert!(blocked.is_err());
        assert!(blocked.unwrap_err().starts_with("RATE_LIMITED:"));
        assert!(limiter.check_and_record("weather", 2, 60).is_ok());
    }
}
