use crate::jobs::{JobError, JobErrorCode};
use reqwest::{
    Client, StatusCode,
    header::{AUTHORIZATION, HeaderValue},
    redirect::Policy,
};
use std::time::Duration;

const MAX_ERROR_BODY: usize = 8 * 1024;
const SARVAM_HOST: &str = "api.sarvam.ai";
pub(super) const DEFAULT_TIMEOUT: Duration = Duration::from_secs(60);
pub(super) const COMPOSITION_TIMEOUT: Duration = Duration::from_secs(180);
const SAFE_PROVIDER_CODES: [&str; 17] = [
    "invalid_request_error",
    "invalid_api_key_error",
    "invalid_scope",
    "unsupported_parameter",
    "not_found_error",
    "insufficient_quota_error",
    "rate_limit_exceeded",
    "model_call_failed",
    "model_overloaded",
    "content_filter",
    "request_too_large",
    "authentication_error",
    "permission_error",
    "bad_request",
    "unauthorized",
    "forbidden",
    "too_many_requests",
];

pub(super) fn subscription(key: &str) -> Result<HeaderValue, &'static str> {
    if key.is_empty() || !key.bytes().all(|b| b.is_ascii_graphic()) {
        return Err("Enter a Sarvam API subscription key without spaces.");
    }
    let mut header = HeaderValue::from_str(key).map_err(|_| "Invalid key format.")?;
    header.set_sensitive(true);
    Ok(header)
}

fn bearer(key: &str) -> Result<HeaderValue, &'static str> {
    let mut header =
        HeaderValue::from_str(&format!("Bearer {key}")).map_err(|_| "Invalid key format.")?;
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
    request_url_with_timeout(method, url, key, DEFAULT_TIMEOUT)
}

pub(super) fn request_url_with_timeout(
    method: reqwest::Method,
    url: reqwest::Url,
    key: &str,
    timeout: Duration,
) -> Result<reqwest::RequestBuilder, &'static str> {
    if !allowed_url(&url) {
        return Err("Could not start a secure connection.");
    }
    let auth = subscription(key)?;
    let chat_completions = url.path().ends_with("/chat/completions");
    let client = Client::builder()
        .https_only(true)
        .redirect(Policy::none())
        .retry(reqwest::retry::never())
        .timeout(timeout)
        .connect_timeout(Duration::from_secs(10))
        .build()
        .map_err(|_| "Could not start a secure connection.")?;
    let mut builder = client
        .request(method, url)
        .header("api-subscription-key", auth);
    if chat_completions {
        // `/v2/chat/completions` accepts `api-subscription-key` and also
        // OpenAI-compatible `Authorization: Bearer <key>`; send both.
        builder = builder.header(AUTHORIZATION, bearer(key)?);
    }
    Ok(builder)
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
    let code = provider_code(&body);
    log_http_failure(status, code.as_deref());
    Err(message(status, code.as_deref()))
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
    let code = provider_code(&body);
    log_http_failure(status, code.as_deref());
    Err(job_error(status, code.as_deref()))
}

fn provider_code(body: &[u8]) -> Option<String> {
    let value: serde_json::Value = serde_json::from_slice(body).ok()?;
    value["error"]["code"]
        .as_str()
        .or_else(|| value["code"].as_str())
        .map(str::to_owned)
}

fn safe_provider_code(code: Option<&str>) -> Option<&str> {
    code.filter(|code| SAFE_PROVIDER_CODES.contains(code))
}

fn http_failure_detail(status: StatusCode, code: Option<&str>) -> String {
    let reason = status.canonical_reason().unwrap_or("Error");
    match safe_provider_code(code) {
        Some(code) => format!("HTTP {} {reason} ({code})", status.as_u16()),
        None => format!("HTTP {} {reason}", status.as_u16()),
    }
}

fn log_http_failure(status: StatusCode, code: Option<&str>) {
    // Only the numeric status, canonical reason and allowlisted provider code
    // are logged. Never log keys, request bodies, document text or payloads.
    let reason = status
        .canonical_reason()
        .unwrap_or("error")
        .replace(' ', "_");
    let code = safe_provider_code(code).unwrap_or("unknown");
    eprintln!(
        "graceread_provider_error status={} reason={} code={}",
        status.as_u16(),
        reason,
        code
    );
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
    let detail = http_failure_detail(status, code);
    match status {
        StatusCode::UNAUTHORIZED => JobError::new(
            JobErrorCode::InvalidKey,
            format!("Sarvam rejected the key ({detail}). Check your subscription key."),
        ),
        StatusCode::FORBIDDEN if code == Some("invalid_api_key_error") => JobError::new(
            JobErrorCode::InvalidKey,
            format!("Sarvam rejected the key ({detail}). Check your subscription key."),
        ),
        StatusCode::FORBIDDEN => JobError::new(
            JobErrorCode::Denied,
            format!("Sarvam denied access ({detail}). Check your key and model permissions."),
        ),
        StatusCode::PAYMENT_REQUIRED => JobError::new(
            JobErrorCode::Credits,
            format!("Check your Sarvam credits and billing settings ({detail})."),
        ),
        StatusCode::TOO_MANY_REQUESTS => JobError::new(
            JobErrorCode::RateLimited,
            format!("Sarvam's rate limit was reached ({detail}). Wait a moment and retry."),
        ),
        StatusCode::REQUEST_TIMEOUT => JobError::new(
            JobErrorCode::Timeout,
            format!("Sarvam timed out ({detail}). Try again."),
        ),
        _ if status.is_server_error() => JobError::new(
            JobErrorCode::Offline,
            format!("Sarvam is temporarily unavailable ({detail}). Try again later."),
        ),
        _ => JobError::new(
            JobErrorCode::InvalidScope,
            format!(
                "Sarvam could not process the request ({detail}). Check the request and try again."
            ),
        ),
    }
}

pub(super) fn message(status: StatusCode, code: Option<&str>) -> &'static str {
    match status {
        StatusCode::UNAUTHORIZED => {
            "Sarvam rejected the key (HTTP 401). Check your subscription key."
        }
        StatusCode::FORBIDDEN if code == Some("invalid_api_key_error") => {
            "Sarvam rejected the key (HTTP 403). Check your subscription key."
        }
        StatusCode::FORBIDDEN => {
            "Sarvam denied access (HTTP 403). Check your key and model permissions."
        }
        StatusCode::PAYMENT_REQUIRED => {
            "Check your Sarvam credits and billing settings (HTTP 402)."
        }
        StatusCode::TOO_MANY_REQUESTS => {
            "Sarvam's rate limit was reached (HTTP 429). Wait a moment and retry."
        }
        StatusCode::BAD_REQUEST => {
            "Sarvam rejected the request (HTTP 400). Check the request and try again."
        }
        StatusCode::NOT_FOUND => {
            "Sarvam could not find the requested model or endpoint (HTTP 404)."
        }
        StatusCode::PAYLOAD_TOO_LARGE => {
            "Sarvam rejected the request because it was too large (HTTP 413)."
        }
        StatusCode::REQUEST_TIMEOUT => "Sarvam timed out (HTTP 408). Try again.",
        _ if status.is_server_error() => {
            "Sarvam is temporarily unavailable (HTTP 5xx). Try again later."
        }
        _ => "Sarvam could not process the request (HTTP 4xx). Check the request and try again.",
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
    fn composition_timeout_is_three_minutes_and_default_stays_one_minute() {
        assert_eq!(DEFAULT_TIMEOUT, Duration::from_secs(60));
        assert_eq!(COMPOSITION_TIMEOUT, Duration::from_secs(180));
    }

    #[test]
    fn chat_completions_include_both_supported_auth_headers() {
        let key = "marker-key";
        let chat = reqwest::Url::parse("https://api.sarvam.ai/v2/chat/completions").unwrap();
        let request =
            request_url_with_timeout(reqwest::Method::POST, chat, key, COMPOSITION_TIMEOUT)
                .unwrap()
                .build()
                .unwrap();
        assert_eq!(
            request
                .headers()
                .get("api-subscription-key")
                .unwrap()
                .to_str()
                .unwrap(),
            key
        );
        assert_eq!(
            request
                .headers()
                .get(AUTHORIZATION)
                .unwrap()
                .to_str()
                .unwrap(),
            "Bearer marker-key"
        );

        let doc_ai = reqwest::Url::parse("https://api.sarvam.ai/doc-ai/v1/job").unwrap();
        let request = request_url(reqwest::Method::GET, doc_ai, key)
            .unwrap()
            .build()
            .unwrap();
        assert!(request.headers().get("api-subscription-key").is_some());
        assert!(request.headers().get(AUTHORIZATION).is_none());
    }

    #[test]
    fn http_failures_keep_safe_status_and_allowlisted_code_diagnostics() {
        assert_eq!(
            http_failure_detail(StatusCode::BAD_REQUEST, Some("invalid_request_error")),
            "HTTP 400 Bad Request (invalid_request_error)"
        );
        assert_eq!(
            http_failure_detail(StatusCode::BAD_REQUEST, Some("private marker")),
            "HTTP 400 Bad Request"
        );
        let error = job_error(StatusCode::BAD_REQUEST, Some("invalid_request_error"));
        assert_eq!(error.code, JobErrorCode::InvalidScope);
        assert!(error.message.contains("HTTP 400"));
        assert!(error.message.contains("invalid_request_error"));
        assert!(!error.message.contains("marker-key"));
        let private = job_error(StatusCode::BAD_REQUEST, Some("private marker"));
        assert!(!private.message.contains("private marker"));
        assert!(message(StatusCode::BAD_REQUEST, None).contains("HTTP 400"));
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
