//! Sarvam 105B composition transport with a stable system-prompt prefix hook.
//!
//! The static system prompt and authorised source material are sent as the
//! first message so the provider can reuse the prefix across passes. Cache
//! savings are recorded only when the provider response reports cached prompt
//! tokens; no savings are assumed or invented.

use super::client;
use crate::composition::{CompositionTransport, PassRequest};
use crate::jobs::{BoxFuture, JobError};
use reqwest::Method;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::sync::Mutex;

pub const COMPOSITION_MODEL: &str = "sarvam-105b-conversations";
pub const MAX_OUTPUT_TOKENS: u32 = 8192;
const MAX_PREFIX_BYTES: usize = 512 * 1024;
const MAX_PROMPT_BYTES: usize = 512 * 1024;
const MAX_RESPONSE_BYTES: usize = 512 * 1024;
const MAX_CONTENT_BYTES: usize = 512 * 1024;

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

fn validate_request(request: &PassRequest) -> Result<(), JobError> {
    if request.prefix.trim().is_empty() || request.prefix.len() > MAX_PREFIX_BYTES {
        return Err(JobError::invalid_scope());
    }
    if request.prompt.trim().is_empty() || request.prompt.len() > MAX_PROMPT_BYTES {
        return Err(JobError::invalid_scope());
    }
    Ok(())
}

fn request_body(request: &PassRequest) -> Result<Value, JobError> {
    validate_request(request)?;
    let _cache_key = prefix_cache_key(&request.prefix);
    Ok(json!({
        "model": COMPOSITION_MODEL,
        "messages": [
            {"role": "system", "content": request.prefix},
            {"role": "user", "content": request.prompt}
        ],
        "temperature": 0.1,
        "max_tokens": MAX_OUTPUT_TOKENS,
        "stream": false
    }))
}

fn parse_completion(bytes: &[u8], key: &str) -> Result<String, JobError> {
    if bytes.is_empty() || bytes.len() > MAX_RESPONSE_BYTES {
        return Err(JobError::incomplete());
    }
    let value: Value = serde_json::from_slice(bytes).map_err(|_| JobError::incomplete())?;
    let content = value["choices"][0]["message"]["content"]
        .as_str()
        .ok_or_else(JobError::incomplete)?;
    let content = content.trim();
    if content.is_empty() || content.len() > MAX_CONTENT_BYTES || content.contains(key) {
        return Err(JobError::incomplete());
    }
    Ok(content.to_owned())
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
            let body = request_body(&request)?;
            let request = client::request(Method::POST, "v2/chat/completions", key)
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
        assert_eq!(body["stream"], false);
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
