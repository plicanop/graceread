use crate::jobs::{JobError, JobErrorCode};
use reqwest::{Client, StatusCode, header::HeaderValue, redirect::Policy};
use std::time::Duration;

const MAX_ERROR_BODY: usize = 8 * 1024;
const SARVAM_HOST: &str = "api.sarvam.ai";

pub(super) fn subscription(key: &str) -> Result<HeaderValue, &'static str> {
    if key.is_empty() || !key.bytes().all(|b| b.is_ascii_graphic()) {
        return Err("Enter a Sarvam API subscription key without spaces.");
    }
    let mut header = HeaderValue::from_str(key).map_err(|_| "Invalid key format.")?;
    header.set_sensitive(true);
    Ok(header)
}

pub async fn post(
    path: &'static str,
    key: &str,
    body: &serde_json::Value,
) -> Result<reqwest::Response, &'static str> {
    send(request(reqwest::Method::POST, path, key)?.json(body)).await
}

pub(super) fn request(
    method: reqwest::Method,
    path: &str,
    key: &str,
) -> Result<reqwest::RequestBuilder, &'static str> {
    let url = reqwest::Url::parse(&format!("https://{SARVAM_HOST}/{path}"))
        .map_err(|_| "Could not start a secure connection.")?;
    request_url(method, url, key)
}

pub(super) fn allowed_url(url: &reqwest::Url) -> bool {
    url.scheme() == "https"
        && url.host_str() == Some(SARVAM_HOST)
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
}

pub(super) fn request_url(
    method: reqwest::Method,
    url: reqwest::Url,
    key: &str,
) -> Result<reqwest::RequestBuilder, &'static str> {
    if !allowed_url(&url) {
        return Err("Could not start a secure connection.");
    }
    let auth = subscription(key)?;
    let client = Client::builder()
        .https_only(true)
        .redirect(Policy::none())
        .retry(reqwest::retry::never())
        .timeout(Duration::from_secs(60))
        .connect_timeout(Duration::from_secs(10))
        .build()
        .map_err(|_| "Could not start a secure connection.")?;
    Ok(client
        .request(method, url)
        .header("api-subscription-key", auth))
}

pub(super) async fn send(
    request: reqwest::RequestBuilder,
) -> Result<reqwest::Response, &'static str> {
    let mut response = request.send().await.map_err(|err| {
        if err.is_timeout() {
            "Sarvam timed out. Try again."
        } else {
            "Could not reach Sarvam. Check your internet connection."
        }
    })?;
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    // Never forward raw server errors, headers or request bodies to the WebView.
    let body = read_bounded_lossy(&mut response, MAX_ERROR_BODY).await;
    let code = serde_json::from_slice::<serde_json::Value>(&body).ok();
    Err(message(
        status,
        code.as_ref().and_then(|v| v["error"]["code"].as_str()),
    ))
}

pub(super) async fn send_job(
    request: reqwest::RequestBuilder,
) -> Result<reqwest::Response, JobError> {
    let mut response = request.send().await.map_err(map_transport_job)?;
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    let body = read_bounded_lossy(&mut response, MAX_ERROR_BODY).await;
    let code = serde_json::from_slice::<serde_json::Value>(&body).ok();
    Err(job_error(
        status,
        code.as_ref().and_then(|v| v["error"]["code"].as_str()),
    ))
}

pub(super) async fn read_bounded(
    mut response: reqwest::Response,
    limit: usize,
) -> Result<Vec<u8>, JobError> {
    if let Some(length) = response.content_length()
        && length > limit as u64
    {
        return Err(JobError::incomplete());
    }
    let mut data = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(map_transport_job)? {
        if data.len().saturating_add(chunk.len()) > limit {
            return Err(JobError::incomplete());
        }
        data.extend_from_slice(&chunk);
    }
    Ok(data)
}

async fn read_bounded_lossy(response: &mut reqwest::Response, limit: usize) -> Vec<u8> {
    let mut data = Vec::new();
    while data.len() < limit {
        match response.chunk().await {
            Ok(Some(chunk)) => {
                let remaining = limit - data.len();
                let take = chunk.len().min(remaining);
                data.extend_from_slice(&chunk[..take]);
                if take < chunk.len() {
                    break;
                }
            }
            Ok(None) | Err(_) => break,
        }
    }
    data
}

fn map_transport_job(error: reqwest::Error) -> JobError {
    if error.is_timeout() {
        JobError::timeout()
    } else {
        JobError::offline()
    }
}

pub(super) fn job_error(status: StatusCode, code: Option<&str>) -> JobError {
    match status {
        StatusCode::UNAUTHORIZED => JobError::invalid_key(),
        StatusCode::FORBIDDEN if code == Some("invalid_api_key_error") => JobError::invalid_key(),
        StatusCode::FORBIDDEN => JobError::denied(),
        StatusCode::PAYMENT_REQUIRED => JobError::credits(),
        StatusCode::TOO_MANY_REQUESTS => JobError::rate_limited(),
        StatusCode::REQUEST_TIMEOUT => JobError::timeout(),
        _ if status.is_server_error() => JobError::new(
            JobErrorCode::Offline,
            "Sarvam is temporarily unavailable. Try again later.",
        ),
        _ => JobError::new(
            JobErrorCode::InvalidScope,
            "Sarvam could not process the request. Check the request and try again.",
        ),
    }
}

pub(super) fn message(status: StatusCode, code: Option<&str>) -> &'static str {
    match status {
        StatusCode::UNAUTHORIZED => "Sarvam rejected the key. Check your subscription key.",
        StatusCode::FORBIDDEN if code == Some("invalid_api_key_error") => {
            "Sarvam rejected the key. Check your subscription key."
        }
        StatusCode::FORBIDDEN => "Sarvam denied access. Check your key and model permissions.",
        StatusCode::PAYMENT_REQUIRED => "Check your Sarvam credits and billing settings.",
        StatusCode::TOO_MANY_REQUESTS => {
            "Sarvam's rate limit was reached. Wait a moment and retry."
        }
        _ if status.is_server_error() => "Sarvam is temporarily unavailable. Try again later.",
        _ => "Sarvam could not process the request. Check the request and try again.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_input_never_becomes_a_header() {
        for input in ["", " ", "a b", "a\nb", "a\rb", "é"] {
            assert!(subscription(input).is_err());
        }
        assert!(subscription("marker").unwrap().is_sensitive());
    }

    #[test]
    fn errors_distinguish_invalid_keys_from_permissions_without_echoing_input() {
        let invalid = message(StatusCode::FORBIDDEN, Some("invalid_api_key_error"));
        let forbidden = message(StatusCode::FORBIDDEN, Some("private marker"));
        assert_ne!(invalid, forbidden);
        assert!(!forbidden.contains("private marker"));
    }

    #[test]
    fn job_errors_map_safely_without_echoing_provider_codes() {
        assert_eq!(
            job_error(StatusCode::UNAUTHORIZED, None).code,
            JobErrorCode::InvalidKey
        );
        assert_eq!(
            job_error(StatusCode::FORBIDDEN, Some("invalid_api_key_error")).code,
            JobErrorCode::InvalidKey
        );
        assert_eq!(
            job_error(StatusCode::FORBIDDEN, Some("private marker")).code,
            JobErrorCode::Denied
        );
        assert_eq!(
            job_error(StatusCode::PAYMENT_REQUIRED, None).code,
            JobErrorCode::Credits
        );
        assert_eq!(
            job_error(StatusCode::TOO_MANY_REQUESTS, None).code,
            JobErrorCode::RateLimited
        );
        assert_eq!(
            job_error(StatusCode::REQUEST_TIMEOUT, None).code,
            JobErrorCode::Timeout
        );
        assert_eq!(
            job_error(StatusCode::INTERNAL_SERVER_ERROR, None).code,
            JobErrorCode::Offline
        );
        assert_eq!(
            job_error(StatusCode::BAD_REQUEST, Some("private marker")).code,
            JobErrorCode::InvalidScope
        );
        let error = job_error(StatusCode::FORBIDDEN, Some("private marker"));
        assert!(!error.message.contains("private marker"));
    }

    #[test]
    fn only_the_sarvam_https_host_is_accepted() {
        let key = "marker";
        for url in [
            "https://api.sarvam.ai/doc-ai/v1/job",
            "https://api.sarvam.ai/v2/chat/completions",
        ] {
            let url = reqwest::Url::parse(url).unwrap();
            assert!(request_url(reqwest::Method::GET, url, key).is_ok());
        }
        for url in [
            "http://api.sarvam.ai/doc-ai/v1/job",
            "https://example.com/doc-ai/v1/job",
            "https://api.sarvam.ai.evil.example/doc-ai/v1/job",
            "https://api.sarvam.ai:8443/v2/chat/completions",
            "https://user:pass@api.sarvam.ai/v2/chat/completions",
            "https://localhost/v2/chat/completions",
            "https://127.0.0.1/v2/chat/completions",
            "https://[::1]/v2/chat/completions",
        ] {
            let url = reqwest::Url::parse(url).unwrap();
            assert!(request_url(reqwest::Method::GET, url, key).is_err());
        }
    }
}
