//! Connectivity detection, cached for a short time.

use std::sync::Mutex;
use std::time::{Duration, Instant};

pub struct Connectivity {
    probe_url: String,
    http: reqwest::Client,
    cache: Mutex<Option<(Instant, bool)>>,
    ttl: Duration,
}

impl Connectivity {
    pub fn new(probe_url: &str) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(4))
            .build()
            .expect("http client");
        Self {
            probe_url: probe_url.to_string(),
            http,
            cache: Mutex::new(None),
            ttl: Duration::from_secs(30),
        }
    }

    /// Returns whether the internet is reachable. Never blocks more than ~4s.
    pub async fn is_online(&self) -> bool {
        if let Some((t, v)) = *self.cache.lock().unwrap() {
            if t.elapsed() < self.ttl {
                return v;
            }
        }
        let v = if self.probe_url.is_empty() {
            false
        } else {
            matches!(self.http.get(&self.probe_url).send().await, Ok(r) if r.status().is_success())
        };
        *self.cache.lock().unwrap() = Some((Instant::now(), v));
        v
    }

    #[cfg(test)]
    pub fn force(&self, v: bool) {
        *self.cache.lock().unwrap() = Some((Instant::now(), v));
    }
}
