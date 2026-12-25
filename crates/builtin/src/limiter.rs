use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::sync::Mutex;
use tokio::time::Instant;

pub struct RateLimiter {
    interval: Duration,
    next: Mutex<Instant>,
}

impl RateLimiter {
    pub fn new(interval: Duration) -> Self {
        Self {
            interval,
            next: Mutex::new(Instant::now()),
        }
    }

    pub async fn wait(&self) {
        let mut next = self.next.lock().await;
        let now = Instant::now();
        if *next > now {
            tokio::time::sleep_until(*next).await;
        }
        *next = (*next).max(now) + self.interval;
    }

    pub async fn pause(&self, delay: Duration) {
        let mut next = self.next.lock().await;
        *next = (*next).max(Instant::now() + delay);
    }
}

pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn retry_delay(headers: &reqwest::header::HeaderMap, now: u64) -> Duration {
    let get = |name: &str| {
        headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.trim().parse::<u64>().ok())
    };
    let secs = get("retry-after")
        .or_else(|| get("x-ratelimit-retry-after").map(|at| at.saturating_sub(now)))
        .unwrap_or(5);
    Duration::from_secs(secs.clamp(1, 60))
}

#[cfg(test)]
mod tests {
    use reqwest::header::{HeaderMap, HeaderValue};

    use super::*;

    #[test]
    fn reads_retry_headers() {
        let mut h = HeaderMap::new();
        assert_eq!(retry_delay(&h, 100), Duration::from_secs(5));
        h.insert("x-ratelimit-retry-after", HeaderValue::from_static("112"));
        assert_eq!(retry_delay(&h, 100), Duration::from_secs(12));
        h.insert("retry-after", HeaderValue::from_static("3"));
        assert_eq!(retry_delay(&h, 100), Duration::from_secs(3));
        h.insert("retry-after", HeaderValue::from_static("9999"));
        assert_eq!(retry_delay(&h, 100), Duration::from_secs(60));
        let mut past = HeaderMap::new();
        past.insert("x-ratelimit-retry-after", HeaderValue::from_static("50"));
        assert_eq!(retry_delay(&past, 100), Duration::from_secs(1));
    }

    #[tokio::test(start_paused = true)]
    async fn spaces_requests() {
        let l = RateLimiter::new(Duration::from_millis(200));
        let start = Instant::now();
        for _ in 0..5 {
            l.wait().await;
        }
        assert!(start.elapsed() >= Duration::from_millis(800));
        l.pause(Duration::from_secs(2)).await;
        let before = Instant::now();
        l.wait().await;
        assert!(before.elapsed() >= Duration::from_secs(2) - Duration::from_millis(1));
    }
}
