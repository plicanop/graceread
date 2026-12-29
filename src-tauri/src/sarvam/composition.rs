//! Sarvam composition transport with a stable system-prompt prefix hook.
//!
//! The static system prompt and authorised source material are sent as the
//! first message so the provider can reuse the prefix across passes. Cache
//! savings are recorded only when the provider response reports cached prompt
//! tokens; no savings are assumed or invented.
//!
//! Composition defaults to Sarvam Token Factory's DeepSeek V4.1 Flash
//! checkpoint and can be configured without changing public signatures:
//!
//! - `GRACEREAD_COMPOSITION_MODEL` selects the model slug. `sarvam-105b`
//!   and `sarvam-105b-conversations` remain selectable fallbacks.
//! - `GRACEREAD_COMPOSITION_BASE_URL` selects an official Sarvam base URL
//!   (`https://api.sarvam.ai/v1` or `https://api.sarvam.ai/v2`).
//! - `GRACEREAD_COMPOSITION_MAX_TOKENS` overrides the output budget, clamped
//!   to `1024..=65536`. The default is `32768` so reasoning tokens counted
//!   against `max_tokens` do not exhaust the budget before structured JSON
//!   passes are emitted.
//! - `GRACEREAD_COMPOSITION_REASONING_EFFORT` is strictly opt-in and selects
//!   `none`, `low`, `medium`, `high` or `max`. The field is omitted by default
//!   so standard OpenAI-compatible `/v2` requests stay compatible;
//!   `sarvam-105b*` fallbacks always omit the field.
//! - Composition HTTP requests use a 180 second timeout for long reasoning
//!   passes over multi-page technical sources.

use super::client;
use crate::composition::{CompositionTransport, PassRequest};
use crate::jobs::{BoxFuture, JobError, JobErrorCode};
use reqwest::{Method, Url};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::sync::Mutex;
use std::time::Duration;

pub const TOKEN_FACTORY_MODEL: &str = "deepseekv4.1-flash-1214";
#[allow(dead_code)]
pub const FALLBACK_COMPOSITION_MODEL: &str = "sarvam-105b";
pub const DEFAULT_COMPOSITION_MODEL: &str = TOKEN_FACTORY_MODEL;
pub const COMPOSITION_MODEL: &str = DEFAULT_COMPOSITION_MODEL;
pub const COMPOSITION_MODEL_ENV: &str = "GRACEREAD_COMPOSITION_MODEL";
pub const COMPOSITION_BASE_URL_ENV: &str = "GRACEREAD_COMPOSITION_BASE_URL";
pub const COMPOSITION_MAX_TOKENS_ENV: &str = "GRACEREAD_COMPOSITION_MAX_TOKENS";
pub const COMPOSITION_REASONING_EFFORT_ENV: &str = "GRACEREAD_COMPOSITION_REASONING_EFFORT";
pub const DEFAULT_COMPOSITION_BASE_URL: &str = "https://api.sarvam.ai/v2";
pub const MAX_OUTPUT_TOKENS: u32 = 32768;
pub const MIN_OUTPUT_TOKENS: u32 = 1024;
pub const MAX_OUTPUT_TOKENS_LIMIT: u32 = 65536;
pub const COMPOSITION_TIMEOUT: Duration = client::COMPOSITION_TIMEOUT;
const REASONING_EFFORTS: [&str; 5] = ["none", "low", "medium", "high", "max"];
const MAX_PREFIX_BYTES: usize = 2 * 1024 * 1024;
const MAX_PROMPT_BYTES: usize = 1024 * 1024;
const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
const MAX_CONTENT_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CacheSavings {
    pub cached_tokens: u64,
    pub prompt_tokens: u64,
}

impl CacheSavings {
    /// Accept savings only when the provider reports a positive cached count
    /// bounded by the reported prompt token count.
    pub fn verified(cached_tokens: u64, prompt_tokens: u64) -> Option<Self> {
        (prompt_tokens > 0 && cached_tokens > 0 && cached_tokens <= prompt_tokens).then_some(Self {
            cached_tokens,
            prompt_tokens,
        })
    }
}

/// Stable cache key for the static system-prompt prefix.
pub fn prefix_cache_key(prefix: &str) -> String {
    format!("{:x}", Sha256::digest(prefix.as_bytes()))
}

pub struct SarvamCompositionTransport {
    cache: Mutex<Option<CacheSavings>>,
}

impl SarvamCompositionTransport {
    pub fn new() -> Self {
        Self {
            cache: Mutex::new(None),
        }
    }

    #[allow(dead_code)]
    pub fn cache_savings(&self) -> Option<CacheSavings> {
        *self.cache.lock().ok()?
    }
}

impl Default for SarvamCompositionTransport {
    fn default() -> Self {
        Self::new()
    }
}

fn config_error() -> JobError {
    JobError::new(
        JobErrorCode::InvalidScope,
        "Sarvam composition settings are invalid. Check the configured model and endpoint.",
    )
}

fn valid_model(model: &str) -> bool {
    !model.is_empty()
        && model.len() <= 128
        && model.bytes().all(|byte| {
            byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b':' | b'/')
        })
}

fn parse_model(value: Option<&str>) -> Result<String, JobError> {
    let model = value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(COMPOSITION_MODEL);
    if !valid_model(model) {
        return Err(config_error());
    }
    Ok(model.to_owned())
}

fn parse_base_url(value: Option<&str>) -> Result<Url, JobError> {
    let raw = value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(DEFAULT_COMPOSITION_BASE_URL);
    let url = Url::parse(raw).map_err(|_| config_error())?;
    if !client::allowed_url(&url) || url.query().is_some() || url.fragment().is_some() {
        return Err(config_error());
    }
    let path = url.path().trim_end_matches('/');
    if !matches!(path, "/v1" | "/v2") {
        return Err(config_error());
    }
    Ok(url)
}

fn parse_max_tokens(value: Option<&str>) -> Result<u32, JobError> {
    let Some(raw) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(MAX_OUTPUT_TOKENS);
    };
    let parsed: u32 = raw.parse().map_err(|_| config_error())?;
    Ok(parsed.clamp(MIN_OUTPUT_TOKENS, MAX_OUTPUT_TOKENS_LIMIT))
}

fn parse_reasoning_effort(value: Option<&str>) -> Result<Option<String>, JobError> {
    let Some(raw) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let normalized = raw.to_ascii_lowercase();
    if !REASONING_EFFORTS.contains(&normalized.as_str()) {
        return Err(config_error());
    }
    Ok(Some(normalized))
}

fn is_105b_fallback(model: &str) -> bool {
    model.starts_with("sarvam-105b")
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct CompositionConfig {
    model: String,
    base_url: Url,
    max_tokens: u32,
    reasoning_effort: Option<String>,
}

impl CompositionConfig {
    #[cfg(test)]
    fn resolve(model: Option<&str>, base_url: Option<&str>) -> Result<Self, JobError> {
        Self::resolve_with(model, base_url, None, None)
    }

    fn resolve_with(
        model: Option<&str>,
        base_url: Option<&str>,
        max_tokens: Option<&str>,
        reasoning_effort: Option<&str>,
    ) -> Result<Self, JobError> {
        let model = parse_model(model)?;
        let base_url = parse_base_url(base_url)?;
        let max_tokens = parse_max_tokens(max_tokens)?;
        let explicit_effort = parse_reasoning_effort(reasoning_effort)?;
        let reasoning_effort = if is_105b_fallback(&model) {
            // Keep the 105B fallback wire-compatible: it does not accept the
            // reasoning-effort control even when an override is configured.
            None
        } else {
            // Opt-in only: some `/v2` gateways reject unknown or unsupported
            // optional fields on specific checkpoints.
            explicit_effort
        };
        Ok(Self {
            model,
            base_url,
            max_tokens,
            reasoning_effort,
        })
    }

    fn from_env() -> Result<Self, JobError> {
        let model = std::env::var(COMPOSITION_MODEL_ENV).ok();
        let base_url = std::env::var(COMPOSITION_BASE_URL_ENV).ok();
        let max_tokens = std::env::var(COMPOSITION_MAX_TOKENS_ENV).ok();
        let reasoning_effort = std::env::var(COMPOSITION_REASONING_EFFORT_ENV).ok();
        Self::resolve_with(
            model.as_deref(),
            base_url.as_deref(),
            max_tokens.as_deref(),
            reasoning_effort.as_deref(),
        )
    }

    fn endpoint_url(&self) -> Result<Url, JobError> {
        let mut url = self.base_url.clone();
        url.path_segments_mut()
            .map_err(|_| config_error())?
            .pop_if_empty()
            .push("chat")
            .push("completions");
        if !client::allowed_url(&url) {
            return Err(config_error());
        }
        Ok(url)
    }
}

fn validate_request(request: &PassRequest) -> Result<(), JobError> {
    if request.prefix.trim().is_empty() || request.prefix.len() > MAX_PREFIX_BYTES {
        return Err(JobError::invalid_scope());
    }
    if request.prompt.trim().is_empty() || request.prompt.len() > MAX_PROMPT_BYTES {
        return Err(JobError::invalid_scope());
    }
    Ok(())
}

fn request_body_for(request: &PassRequest, config: &CompositionConfig) -> Result<Value, JobError> {
    validate_request(request)?;
    let _cache_key = prefix_cache_key(&request.prefix);
    let mut body = json!({
        "model": config.model,
        "messages": [
            {"role": "system", "content": request.prefix},
            {"role": "user", "content": request.prompt}
        ],
        "temperature": 0.1,
        "max_tokens": config.max_tokens,
        "stream": false
    });
    if let Some(effort) = &config.reasoning_effort {
        body["reasoning_effort"] = json!(effort);
    }
    Ok(body)
}

#[cfg(test)]
fn request_body_with(request: &PassRequest, model: &str) -> Result<Value, JobError> {
    let config = CompositionConfig::resolve(Some(model), None)?;
    request_body_for(request, &config)
}

#[cfg(test)]
fn request_body(request: &PassRequest) -> Result<Value, JobError> {
    request_body_with(request, DEFAULT_COMPOSITION_MODEL)
}

fn parse_completion(bytes: &[u8], key: &str) -> Result<String, JobError> {
    use crate::composition::log_compose_incomplete;
    if bytes.is_empty() {
        log_compose_incomplete(
            "transport",
            "empty_response",
            None,
            Some(0),
            Some(0),
            None,
            None,
        );
        return Err(JobError::incomplete());
    }
    if bytes.len() > MAX_RESPONSE_BYTES {
        log_compose_incomplete(
            "transport",
            "response_too_large",
            None,
            Some(bytes.len()),
            Some(0),
            None,
            None,
        );
        return Err(JobError::incomplete());
    }
    let value: Value = match serde_json::from_slice(bytes) {
        Ok(value) => value,
        Err(_) => {
            log_compose_incomplete(
                "transport",
                "response_json_invalid",
                None,
                Some(bytes.len()),
                Some(0),
                None,
                None,
            );
            return Err(JobError::incomplete());
        }
    };
    let choice = &value["choices"][0];
    let finish_reason = choice["finish_reason"].as_str();
    let content = choice["message"]["content"].as_str();
    let content_len = content.map_or(0, str::len);
    let reasoning_len = choice["message"]["reasoning_content"]
        .as_str()
        .map_or(0, str::len);
    let prompt_tokens = value["usage"]["prompt_tokens"].as_u64();
    let completion_tokens = value["usage"]["completion_tokens"].as_u64();
    if finish_reason == Some("length") {
        // Reasoning tokens can exhaust the output budget and truncate JSON.
        // Surface incomplete output directly with no silent retry.
        log_compose_incomplete(
            "transport",
            "finish_reason_length",
            finish_reason,
            Some(content_len),
            Some(reasoning_len),
            prompt_tokens,
            completion_tokens,
        );
        return Err(JobError::incomplete());
    }
    let Some(content) = content else {
        log_compose_incomplete(
            "transport",
            "missing_content",
            finish_reason,
            Some(0),
            Some(reasoning_len),
            prompt_tokens,
            completion_tokens,
        );
        return Err(JobError::incomplete());
    };
    let content = content.trim();
    if content.is_empty() {
        log_compose_incomplete(
            "transport",
            "empty_content",
            finish_reason,
            Some(content.len()),
            Some(reasoning_len),
            prompt_tokens,
            completion_tokens,
        );
        return Err(JobError::incomplete());
    }
    if content.len() > MAX_CONTENT_BYTES {
        log_compose_incomplete(
            "transport",
            "content_too_large",
            finish_reason,
            Some(content.len()),
            Some(reasoning_len),
            prompt_tokens,
            completion_tokens,
        );
        return Err(JobError::incomplete());
    }
    if content.contains(key) {
        log_compose_incomplete(
            "transport",
            "key_echoed",
            finish_reason,
            Some(content.len()),
            Some(reasoning_len),
            prompt_tokens,
            completion_tokens,
        );
        return Err(JobError::incomplete());
    }
    let normalized = crate::composition::normalize_json_output(content);
    if normalized.trim().is_empty() {
        log_compose_incomplete(
            "transport",
            "empty_normalized_content",
            finish_reason,
            Some(content.len()),
            Some(reasoning_len),
            prompt_tokens,
            completion_tokens,
        );
        return Err(JobError::incomplete());
    }
    Ok(normalized)
}

fn parse_cache_savings(bytes: &[u8]) -> Option<CacheSavings> {
    let value: Value = serde_json::from_slice(bytes).ok()?;
    let prompt_tokens = value["usage"]["prompt_tokens"].as_u64()?;
    let cached_tokens = value["usage"]["prompt_tokens_details"]["cached_tokens"]
        .as_u64()
        .or_else(|| value["usage"]["cached_tokens"].as_u64())?;
    CacheSavings::verified(cached_tokens, prompt_tokens)
}

impl CompositionTransport for SarvamCompositionTransport {
    fn complete<'a>(
        &'a self,
        key: &'a str,
        request: PassRequest,
    ) -> BoxFuture<'a, Result<String, JobError>> {
        Box::pin(async move {
            client::subscription(key).map_err(|_| JobError::invalid_key())?;
            let config = CompositionConfig::from_env()?;
            let body = request_body_for(&request, &config)?;
            let endpoint = config.endpoint_url()?;
            let request =
                client::request_url_with_timeout(Method::POST, endpoint, key, COMPOSITION_TIMEOUT)
                    .map_err(|_| JobError::offline())?
                    .json(&body);
            let response = client::send_job(request).await?;
            let bytes = client::read_bounded(response, MAX_RESPONSE_BYTES).await?;
            if let Ok(mut cache) = self.cache.lock() {
                *cache = parse_cache_savings(&bytes);
            }
            parse_completion(&bytes, key)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::composition::Pass;

    fn request(prefix: &str, prompt: &str) -> PassRequest {
        PassRequest {
            pass: Pass::Structure,
            prefix: prefix.to_owned(),
            prompt: prompt.to_owned(),
        }
    }

    #[test]
    fn request_body_keeps_a_stable_system_prefix_and_bounded_output() {
        let first = request("SYSTEM PREFIX\n[page 2]\nAlpha", "Pass 1");
        let second = request("SYSTEM PREFIX\n[page 2]\nAlpha", "Pass 2");
        let body = request_body(&first).unwrap();
        assert_eq!(body["model"], COMPOSITION_MODEL);
        assert_eq!(body["max_tokens"], MAX_OUTPUT_TOKENS);
        assert_eq!(body["max_tokens"], 32768);
        assert!(body.get("reasoning_effort").is_none());
        assert_eq!(body["stream"], false);
        let fields = body.as_object().unwrap();
        assert_eq!(fields.len(), 5);
        for field in ["model", "messages", "temperature", "max_tokens", "stream"] {
            assert!(fields.contains_key(field), "{field}");
        }
        assert_eq!(body["messages"][0]["role"], "system");
        assert_eq!(body["messages"][0]["content"], first.prefix);
        assert_eq!(body["messages"][1]["role"], "user");
        assert_eq!(body["messages"][1]["content"], first.prompt);
        assert_eq!(
            prefix_cache_key(&first.prefix),
            prefix_cache_key(&second.prefix)
        );
        assert_ne!(
            prefix_cache_key(&first.prefix),
            prefix_cache_key("SYSTEM PREFIX\n[page 2]\nBeta")
        );
        assert!(!body.to_string().contains("ADJACENT-PAGE-SENTINEL"));
    }

    #[test]
    fn request_validation_bounds_prefix_and_prompt() {
        assert!(request_body(&request("", "prompt")).is_err());
        assert!(request_body(&request("prefix", "   ")).is_err());
        assert!(request_body(&request(&"x".repeat(MAX_PREFIX_BYTES + 1), "prompt")).is_err());
        assert!(request_body(&request("prefix", &"x".repeat(MAX_PROMPT_BYTES + 1))).is_err());
    }

    #[test]
    fn completion_parsing_is_bounded_and_rejects_key_echo() {
        let valid = br#"{"choices":[{"message":{"content":"  {\"verified\":true}  "}}]}"#;
        assert_eq!(
            parse_completion(valid, "secret-key").unwrap(),
            "{\"verified\":true}"
        );
        for invalid in [
            b"".as_slice(),
            b"not json",
            br#"{"choices":[]}"#,
            br#"{"choices":[{"message":{"content":"   "}}]}"#,
            br#"{"choices":[{"message":{"content":"secret-key"}}]}"#,
        ] {
            assert!(parse_completion(invalid, "secret-key").is_err());
        }
        let oversized = format!(
            r#"{{"choices":[{{"message":{{"content":"{}"}}}}]}}"#,
            "x".repeat(MAX_CONTENT_BYTES + 1)
        );
        assert!(parse_completion(oversized.as_bytes(), "secret-key").is_err());
    }

    #[test]
    fn model_selection_defaults_to_token_factory_and_keeps_105b_fallback() {
        let default = CompositionConfig::resolve(None, None).unwrap();
        assert_eq!(default.model, TOKEN_FACTORY_MODEL);
        assert_eq!(default.model, "deepseekv4.1-flash-1214");
        assert_eq!(
            default.endpoint_url().unwrap().as_str(),
            "https://api.sarvam.ai/v2/chat/completions"
        );

        let blank = CompositionConfig::resolve(Some("  "), Some("")).unwrap();
        assert_eq!(blank.model, TOKEN_FACTORY_MODEL);
        assert_eq!(
            blank.endpoint_url().unwrap().as_str(),
            "https://api.sarvam.ai/v2/chat/completions"
        );

        let fallback = CompositionConfig::resolve(Some("sarvam-105b"), None).unwrap();
        assert_eq!(fallback.model, FALLBACK_COMPOSITION_MODEL);
        let conversations =
            CompositionConfig::resolve(Some("sarvam-105b-conversations"), None).unwrap();
        assert_eq!(conversations.model, "sarvam-105b-conversations");

        let fallback_body =
            request_body_with(&request("prefix", "prompt"), &fallback.model).unwrap();
        assert_eq!(fallback_body["model"], "sarvam-105b");
        let default_body = request_body(&request("prefix", "prompt")).unwrap();
        assert_eq!(default_body["model"], TOKEN_FACTORY_MODEL);
    }

    #[test]
    fn composition_endpoint_allowlist_accepts_only_official_https_token_factory_urls() {
        for (base, expected) in [
            (
                "https://api.sarvam.ai/v2",
                "https://api.sarvam.ai/v2/chat/completions",
            ),
            (
                "https://api.sarvam.ai/v2/",
                "https://api.sarvam.ai/v2/chat/completions",
            ),
            (
                "https://api.sarvam.ai/v1",
                "https://api.sarvam.ai/v1/chat/completions",
            ),
        ] {
            let config = CompositionConfig::resolve(None, Some(base)).unwrap();
            assert_eq!(config.endpoint_url().unwrap().as_str(), expected);
        }
        for base in [
            "http://api.sarvam.ai/v2",
            "https://example.com/v2",
            "https://api.sarvam.ai.evil.example/v2",
            "https://api.sarvam.ai:8443/v2",
            "https://user:pass@api.sarvam.ai/v2",
            "https://localhost/v2",
            "https://127.0.0.1/v2",
            "https://[::1]/v2",
            "https://api.sarvam.ai",
            "https://api.sarvam.ai/v3",
            "https://api.sarvam.ai/v2/other",
            "https://api.sarvam.ai/v2?x=1",
            "https://api.sarvam.ai/v2#fragment",
        ] {
            let error = CompositionConfig::resolve(None, Some(base)).unwrap_err();
            assert_eq!(error.code, JobErrorCode::InvalidScope, "{base}");
            assert!(!error.message.contains(base), "{base}");
        }
    }

    #[test]
    fn model_configuration_rejects_malformed_slugs_without_echoing_them() {
        let long = "x".repeat(129);
        for model in ["deepseek v4", "deepseek\nv4", "model?x=1", long.as_str()] {
            let error = CompositionConfig::resolve(Some(model), None).unwrap_err();
            assert_eq!(error.code, JobErrorCode::InvalidScope);
            assert!(!error.message.contains(model));
        }
    }

    #[test]
    fn output_budget_and_reasoning_defaults_are_bounded_and_configurable() {
        let default = CompositionConfig::resolve(None, None).unwrap();
        assert_eq!(default.max_tokens, 32768);
        assert_eq!(default.reasoning_effort, None);
        let default_body = request_body_for(&request("prefix", "prompt"), &default).unwrap();
        assert!(default_body.get("reasoning_effort").is_none());

        let overridden = CompositionConfig::resolve_with(
            Some(TOKEN_FACTORY_MODEL),
            None,
            Some(" 24576 "),
            Some("HIGH"),
        )
        .unwrap();
        assert_eq!(overridden.max_tokens, 24576);
        assert_eq!(overridden.reasoning_effort.as_deref(), Some("high"));
        let body = request_body_for(&request("prefix", "prompt"), &overridden).unwrap();
        assert_eq!(body["max_tokens"], 24576);
        assert_eq!(body["reasoning_effort"], "high");

        let low = CompositionConfig::resolve_with(None, None, Some("512"), Some("none")).unwrap();
        assert_eq!(low.max_tokens, MIN_OUTPUT_TOKENS);
        assert_eq!(low.reasoning_effort.as_deref(), Some("none"));
        let high =
            CompositionConfig::resolve_with(None, None, Some("999999"), Some("max")).unwrap();
        assert_eq!(high.max_tokens, MAX_OUTPUT_TOKENS_LIMIT);
        assert_eq!(high.reasoning_effort.as_deref(), Some("max"));

        for effort in ["low", "medium", "high", "max", "none"] {
            let config = CompositionConfig::resolve_with(None, None, None, Some(effort)).unwrap();
            assert_eq!(config.reasoning_effort.as_deref(), Some(effort));
        }
        for invalid in ["minimal", "extreme", "low,high"] {
            let error =
                CompositionConfig::resolve_with(None, None, None, Some(invalid)).unwrap_err();
            assert_eq!(error.code, JobErrorCode::InvalidScope);
        }
        let error = CompositionConfig::resolve_with(None, None, Some("many"), None).unwrap_err();
        assert_eq!(error.code, JobErrorCode::InvalidScope);
    }

    #[test]
    fn sarvam_105b_fallback_omits_reasoning_effort_even_when_configured() {
        for model in ["sarvam-105b", "sarvam-105b-conversations"] {
            let config =
                CompositionConfig::resolve_with(Some(model), None, None, Some("high")).unwrap();
            assert_eq!(config.reasoning_effort, None);
            let body = request_body_for(&request("prefix", "prompt"), &config).unwrap();
            assert_eq!(body["model"], model);
            assert!(body.get("reasoning_effort").is_none(), "{model}");
            assert_eq!(body["max_tokens"], MAX_OUTPUT_TOKENS);
        }
        let fallback_body =
            request_body_with(&request("prefix", "prompt"), FALLBACK_COMPOSITION_MODEL).unwrap();
        assert!(fallback_body.get("reasoning_effort").is_none());
    }

    #[test]
    fn response_bound_allows_rich_edition_plus_reasoning_up_to_two_mebibytes() {
        assert_eq!(MAX_RESPONSE_BYTES, 2 * 1024 * 1024);
        let reasoning = "r".repeat(700 * 1024);
        let payload = format!(
            r#"{{"choices":[{{"finish_reason":"stop","message":{{"content":"{{\"ok\":true}}","reasoning_content":"{reasoning}"}}}}],"usage":{{"prompt_tokens":1200,"completion_tokens":900}}}}"#
        );
        assert!(payload.len() > 512 * 1024);
        assert!(payload.len() < MAX_RESPONSE_BYTES);
        assert_eq!(
            parse_completion(payload.as_bytes(), "secret-key").unwrap(),
            "{\"ok\":true}"
        );
    }

    #[test]
    fn empty_content_length_truncation_diagnostic_names_finish_reason_and_reasoning_len() {
        let payload = br#"{"choices":[{"finish_reason":"length","message":{"content":null,"reasoning_content":"thinking about the paper"}}],"usage":{"prompt_tokens":4200,"completion_tokens":32768}}"#;
        assert_eq!(
            parse_completion(payload, "secret-key").unwrap_err().code,
            JobErrorCode::Incomplete
        );
        let line = crate::composition::compose_incomplete_line(
            "transport",
            "finish_reason_length",
            Some("length"),
            Some(0),
            Some(24),
            Some(4200),
            Some(32768),
        );
        assert_eq!(
            line,
            "graceread_compose_incomplete stage=transport reason=finish_reason_length finish_reason=length content_len=0 reasoning_len=24 prompt_tokens=4200 completion_tokens=32768"
        );
    }

    #[test]
    fn length_truncation_maps_to_incomplete_without_retry() {
        for payload in [
            br#"{"choices":[{"finish_reason":"length","message":{"content":""}}]}"#.as_slice(),
            br#"{"choices":[{"finish_reason":"length","message":{"content":"{\"partial\":"}}]}"#,
            br#"{"choices":[{"finish_reason":"length","message":{}}]}"#,
            br#"{"choices":[{"finish_reason":"length","message":{"content":null,"reasoning_content":"thinking"}}]}"#,
        ] {
            let error = parse_completion(payload, "secret-key").unwrap_err();
            assert_eq!(error.code, JobErrorCode::Incomplete);
        }
        let complete =
            br#"{"choices":[{"finish_reason":"stop","message":{"content":"{\"ok\":true}"}}]}"#;
        assert_eq!(
            parse_completion(complete, "secret-key").unwrap(),
            "{\"ok\":true}"
        );
        let empty_stop = br#"{"choices":[{"finish_reason":"stop","message":{"content":"  "}}]}"#;
        assert_eq!(
            parse_completion(empty_stop, "secret-key").unwrap_err().code,
            JobErrorCode::Incomplete
        );
    }

    #[test]
    fn deepseek_think_and_fenced_output_is_normalized_before_strict_parsing() {
        let fenced = br#"{"choices":[{"finish_reason":"stop","message":{"content":"<think>plan the edition</think>\n```json\n{\"verified\":true}\n```"}}]}"#;
        assert_eq!(
            parse_completion(fenced, "secret-key").unwrap(),
            "{\"verified\":true}"
        );
        let prose = br#"{"choices":[{"finish_reason":"stop","message":{"content":"Here is the JSON:\n{\"verified\":true}\nDone."}}]}"#;
        assert_eq!(
            parse_completion(prose, "secret-key").unwrap(),
            "{\"verified\":true}"
        );
        let leaked_in_think = br#"{"choices":[{"finish_reason":"stop","message":{"content":"<think>secret-key</think>\n{\"verified\":true}"}}]}"#;
        assert_eq!(
            parse_completion(leaked_in_think, "secret-key")
                .unwrap_err()
                .code,
            JobErrorCode::Incomplete
        );
        let unclosed_think =
            br#"{"choices":[{"finish_reason":"stop","message":{"content":"<think>unfinished"}}]}"#;
        assert_eq!(
            parse_completion(unclosed_think, "secret-key")
                .unwrap_err()
                .code,
            JobErrorCode::Incomplete
        );
    }

    #[test]
    fn composition_requests_use_a_180_second_timeout() {
        assert_eq!(COMPOSITION_TIMEOUT, Duration::from_secs(180));
        assert_eq!(COMPOSITION_TIMEOUT, client::COMPOSITION_TIMEOUT);
    }

    #[test]
    fn cache_savings_require_provider_evidence() {
        assert_eq!(parse_cache_savings(br#"{"choices":[]}"#), None);
        assert_eq!(
            parse_cache_savings(
                br#"{"usage":{"prompt_tokens":100,"prompt_tokens_details":{"cached_tokens":0}}}"#
            ),
            None
        );
        assert_eq!(
            parse_cache_savings(
                br#"{"usage":{"prompt_tokens":100,"prompt_tokens_details":{"cached_tokens":101}}}"#
            ),
            None
        );
        assert_eq!(
            parse_cache_savings(
                br#"{"usage":{"prompt_tokens":100,"prompt_tokens_details":{"cached_tokens":40}}}"#
            ),
            Some(CacheSavings {
                cached_tokens: 40,
                prompt_tokens: 100,
            })
        );
        assert_eq!(
            parse_cache_savings(br#"{"usage":{"prompt_tokens":100,"cached_tokens":25}}"#),
            Some(CacheSavings {
                cached_tokens: 25,
                prompt_tokens: 100,
            })
        );
        assert_eq!(SarvamCompositionTransport::new().cache_savings(), None);
    }
}
