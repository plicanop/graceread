use reqwest::{Client, StatusCode, header::HeaderValue, redirect::Policy};
use std::time::Duration;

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
    let auth = subscription(key)?;
    let client = Client::builder()
        .https_only(true)
        .redirect(Policy::none())
        .timeout(Duration::from_secs(60))
        .connect_timeout(Duration::from_secs(10))
        .build()
        .map_err(|_| "Could not start a secure connection.")?;
    Ok(client
        .request(method, format!("https://api.sarvam.ai/{path}"))
        .header("api-subscription-key", auth))
}

pub(super) async fn send(
    request: reqwest::RequestBuilder,
) -> Result<reqwest::Response, &'static str> {
    let response = request.send().await.map_err(|err| {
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
    let code = response.json::<serde_json::Value>().await.ok();
    Err(message(
        status,
        code.as_ref().and_then(|v| v["error"]["code"].as_str()),
    ))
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
}
