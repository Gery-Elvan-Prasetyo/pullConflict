use std::time::Duration;

use reqwest::Client;

use crate::constants::{MAX_RETRY_ATTEMPTS, USER_AGENT};
use crate::error::{AppError, AppResult};

const MAX_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

pub struct FeedClient {
    client: Client,
}

/// Hosts like dev.to resolve to several edge IPs, and one edge can be
/// unreachable from a given network. reqwest only tries the next resolved
/// address after a per-address connect timeout expires, so keep a bounded
/// connect budget below the overall request timeout.
pub fn connect_timeout_for(total: Duration) -> Duration {
    total.min(MAX_CONNECT_TIMEOUT)
}

impl FeedClient {
    pub fn new(timeout: Duration) -> AppResult<Self> {
        let client = Client::builder()
            .user_agent(USER_AGENT)
            .connect_timeout(connect_timeout_for(timeout))
            .timeout(timeout)
            .build()?;
        Ok(Self { client })
    }

    pub async fn fetch(&self, url: &str) -> AppResult<Vec<u8>> {
        let mut last_error: Option<AppError> = None;
        for attempt in 1..=MAX_RETRY_ATTEMPTS {
            match self.fetch_once(url).await {
                Ok(bytes) => return Ok(bytes),
                Err(error) => {
                    if !is_retryable(&error) || attempt == MAX_RETRY_ATTEMPTS {
                        return Err(error);
                    }
                    tracing::warn!(
                        "Sumber gagal ({url}), percobaan {attempt}/{}: {}",
                        MAX_RETRY_ATTEMPTS,
                        error.detailed()
                    );
                    tokio::time::sleep(backoff_delay(attempt)).await;
                    last_error = Some(error);
                }
            }
        }
        Err(last_error.unwrap_or_else(|| AppError::Feed("Permintaan feed gagal".to_string())))
    }

    async fn fetch_once(&self, url: &str) -> AppResult<Vec<u8>> {
        let response = self.client.get(url).send().await?;
        let response = response.error_for_status()?;
        Ok(response.bytes().await?.to_vec())
    }
}

pub fn is_retryable(error: &AppError) -> bool {
    if let AppError::Http(http_error) = error {
        if let Some(status) = http_error.status() {
            return matches!(
                status,
                reqwest::StatusCode::REQUEST_TIMEOUT
                    | reqwest::StatusCode::TOO_MANY_REQUESTS
                    | reqwest::StatusCode::INTERNAL_SERVER_ERROR
                    | reqwest::StatusCode::BAD_GATEWAY
                    | reqwest::StatusCode::SERVICE_UNAVAILABLE
                    | reqwest::StatusCode::GATEWAY_TIMEOUT
            );
        }
        return http_error.is_connect() || http_error.is_timeout();
    }
    false
}

pub fn backoff_delay(attempt: u32) -> Duration {
    Duration::from_secs(2u64.saturating_pow(attempt))
}
