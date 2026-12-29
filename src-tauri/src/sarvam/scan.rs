use super::{client, saved_key};
use crate::jobs::{BoxFuture, JobError, JobErrorCode, ProviderStatus, ProviderTransport};
use reqwest::{
    Method,
    multipart::{Form, Part},
};
use serde_json::{Value, json};
use std::io::Read;
use tauri::AppHandle;
use tokio::time::{Duration, sleep};

const INVALID: &str = "Use a JPEG or PNG page photo up to 6 MB.";
#[allow(dead_code)]
const FAILED: &str = "Sarvam could not read the page. Try a clearer photo.";
const JOB: &str = "doc-ai/v1/job";
const MAX_IMAGE_BYTES: usize = 6 * 1024 * 1024;
const MAX_SUBMIT_RESPONSE: usize = 64 * 1024;
const MAX_STATUS_RESPONSE: usize = 64 * 1024;
const MAX_TEST_RESPONSE: usize = 64 * 1024;
const MAX_RESULTS_COMPRESSED: usize = 8 * 1024 * 1024;
const MAX_RESULTS_DECOMPRESSED: usize = 8 * 1024 * 1024;
const MAX_TRANSCRIPTION_BYTES: usize = 1024 * 1024;
const TEST_ENDPOINT: &str = "v2/chat/completions";
const TEST_MODEL: &str = "sarvam-105b-conversations";
const TEST_PROMPT: &str = "Reply OK";

pub struct SarvamTransport;

impl SarvamTransport {
    pub fn new() -> Self {
        Self
    }
}

fn invalid_image() -> JobError {
    JobError::new(JobErrorCode::InvalidScope, INVALID)
}

fn validate_key(key: &str) -> Result<(), JobError> {
    client::subscription(key).map_err(|_| JobError::invalid_key())?;
    Ok(())
}

fn validate_provider_job_id(id: &str) -> Result<(), JobError> {
    if id.is_empty() || id.len() > 256 || id == "." || id == ".." {
        return Err(JobError::new(
            JobErrorCode::InvalidScope,
            "Invalid Sarvam job identifier.",
        ));
    }
    Ok(())
}

fn image_part(bytes: &[u8]) -> Result<(&'static str, &'static str), JobError> {
    if bytes.is_empty() || bytes.len() > MAX_IMAGE_BYTES {
        return Err(invalid_image());
    }
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Ok(("page.png", "image/png"))
    } else if bytes.starts_with(&[255, 216, 255]) {
        Ok(("page.jpg", "image/jpeg"))
    } else {
        Err(invalid_image())
    }
}

fn job_url(id: &str, part: &str) -> Result<reqwest::Url, JobError> {
    let mut url = reqwest::Url::parse("https://api.sarvam.ai/doc-ai/v1/job")
        .map_err(|_| JobError::offline())?;
    url.path_segments_mut()
        .map_err(|_| JobError::offline())?
        .push(id)
        .push(part);
    Ok(url)
}

fn parse_submit_response(bytes: &[u8]) -> Result<String, JobError> {
    let value: Value = serde_json::from_slice(bytes).map_err(|_| JobError::incomplete())?;
    let id = value["job_id"].as_str().ok_or_else(JobError::incomplete)?;
    if id.is_empty() || id.len() > 256 || id == "." || id == ".." {
        return Err(JobError::incomplete());
    }
    Ok(id.to_owned())
}

fn parse_status(bytes: &[u8]) -> Result<ProviderStatus, JobError> {
    let value: Value = serde_json::from_slice(bytes).map_err(|_| JobError::incomplete())?;
    let status = value["status"].as_str().ok_or_else(JobError::incomplete)?;
    match status {
        "completed" => Ok(ProviderStatus::Completed),
        "partially_completed" => Ok(ProviderStatus::PartiallyCompleted),
        "failed" | "rejected" | "cancelled" | "canceled" => Ok(ProviderStatus::Failed),
        "pending" | "queued" | "processing" | "in_progress" | "running" | "submitted" => {
            Ok(ProviderStatus::Pending)
        }
        _ => Err(JobError::incomplete()),
    }
}

fn parse_results(bytes: &[u8]) -> Result<String, JobError> {
    let value: Value = serde_json::from_slice(bytes).map_err(|_| JobError::incomplete())?;
    let documents = value["documents"]
        .as_array()
        .ok_or_else(JobError::incomplete)?;
    if documents.len() != 1 {
        return Err(JobError::incomplete());
    }
    let pages = documents[0]["pages"]
        .as_array()
        .ok_or_else(JobError::incomplete)?;
    if pages.len() != 1 {
        return Err(JobError::incomplete());
    }
    let blocks = pages[0]["blocks"]
        .as_array()
        .ok_or_else(JobError::incomplete)?;
    if blocks.is_empty() {
        return Err(JobError::incomplete());
    }
    let mut lines = Vec::with_capacity(blocks.len());
    for block in blocks {
        let order = block["reading_order"]
            .as_u64()
            .ok_or_else(JobError::incomplete)?;
        let text = block["text"].as_str().ok_or_else(JobError::incomplete)?;
        lines.push((order, text.trim()));
    }
    lines.sort_by_key(|(order, _)| *order);
    let text = lines
        .into_iter()
        .map(|(_, text)| text)
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    if text.trim().is_empty() || text.len() > MAX_TRANSCRIPTION_BYTES {
        return Err(JobError::incomplete());
    }
    Ok(text)
}

fn decode_body(payload: &[u8], limit: usize) -> Result<Vec<u8>, JobError> {
    if payload.is_empty() {
        return Err(JobError::incomplete());
    }
    if payload.starts_with(&[31, 139]) {
        let mut decoder = flate2::read::GzDecoder::new(payload);
        let mut decoded = Vec::new();
        let mut limited = (&mut decoder).take((limit as u64).saturating_add(1));
        limited
            .read_to_end(&mut decoded)
            .map_err(|_| JobError::incomplete())?;
        if decoded.len() > limit {
            return Err(JobError::incomplete());
        }
        Ok(decoded)
    } else {
        if payload.len() > limit {
            return Err(JobError::incomplete());
        }
        Ok(payload.to_vec())
    }
}

fn test_connection_body() -> Value {
    json!({
        "model": TEST_MODEL,
        "messages": [{"role": "user", "content": TEST_PROMPT}],
        "max_tokens": 4,
        "stream": false
    })
}

fn parse_test_response(bytes: &[u8], key: &str) -> Result<(), JobError> {
    let value: Value = serde_json::from_slice(bytes).map_err(|_| JobError::incomplete())?;
    let content = value["choices"][0]["message"]["content"]
        .as_str()
        .ok_or_else(JobError::incomplete)?;
    if content.trim().is_empty() || content.contains(key) {
        return Err(JobError::incomplete());
    }
    Ok(())
}

impl ProviderTransport for SarvamTransport {
    fn submit_ocr<'a>(
        &'a self,
        key: &'a str,
        image: Vec<u8>,
    ) -> BoxFuture<'a, Result<String, JobError>> {
        Box::pin(async move {
            validate_key(key)?;
            let (name, mime) = image_part(&image)?;
            let photo = Part::bytes(image)
                .file_name(name)
                .mime_str(mime)
                .map_err(|_| invalid_image())?;
            let form = Form::new()
                .part("file", photo)
                .text("model", "sarvam-vision-v1")
                .text("output_format", "json");
            let request = client::request(Method::POST, &format!("{JOB}/parse"), key)
                .map_err(|_| JobError::offline())?
                .multipart(form);
            let response = client::send_job(request).await?;
            let body = client::read_bounded(response, MAX_SUBMIT_RESPONSE).await?;
            parse_submit_response(&body)
        })
    }

    fn fetch_status<'a>(
        &'a self,
        key: &'a str,
        provider_job_id: &'a str,
    ) -> BoxFuture<'a, Result<ProviderStatus, JobError>> {
        Box::pin(async move {
            validate_key(key)?;
            validate_provider_job_id(provider_job_id)?;
            let url = job_url(provider_job_id, "status")?;
            let request =
                client::request_url(Method::GET, url, key).map_err(|_| JobError::offline())?;
            let response = client::send_job(request).await?;
            let body = client::read_bounded(response, MAX_STATUS_RESPONSE).await?;
            parse_status(&body)
        })
    }

    fn fetch_results<'a>(
        &'a self,
        key: &'a str,
        provider_job_id: &'a str,
    ) -> BoxFuture<'a, Result<String, JobError>> {
        Box::pin(async move {
            validate_key(key)?;
            validate_provider_job_id(provider_job_id)?;
            let url = job_url(provider_job_id, "results")?;
            let request =
                client::request_url(Method::GET, url, key).map_err(|_| JobError::offline())?;
            let response = client::send_job(request).await?;
            let body = client::read_bounded(response, MAX_RESULTS_COMPRESSED).await?;
            let decoded = decode_body(&body, MAX_RESULTS_DECOMPRESSED)?;
            parse_results(&decoded)
        })
    }

    fn test_connection<'a>(&'a self, key: &'a str) -> BoxFuture<'a, Result<(), JobError>> {
        Box::pin(async move {
            validate_key(key)?;
            let body = test_connection_body();
            let request = client::request(Method::POST, TEST_ENDPOINT, key)
                .map_err(|_| JobError::offline())?
                .json(&body);
            let response = client::send_job(request).await?;
            let bytes = client::read_bounded(response, MAX_TEST_RESPONSE).await?;
            parse_test_response(&bytes, key)
        })
    }
}

#[allow(dead_code)]
pub async fn scan_page(app: AppHandle, bytes: Vec<u8>) -> Result<String, &'static str> {
    let (name, mime) = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        ("page.png", "image/png")
    } else if bytes.starts_with(&[255, 216, 255]) {
        ("page.jpg", "image/jpeg")
    } else {
        return Err(INVALID);
    };
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(INVALID);
    }
    let key = saved_key(&app).await?;
    let photo = Part::bytes(bytes)
        .file_name(name)
        .mime_str(mime)
        .map_err(|_| INVALID)?;
    let form = Form::new()
        .part("file", photo)
        .text("model", "sarvam-vision-v1")
        .text("output_format", "json");
    let request = client::request(Method::POST, &format!("{JOB}/parse"), &key)?.multipart(form);
    let response = client::send(request).await?;
    let body = client::read_bounded(response, MAX_SUBMIT_RESPONSE)
        .await
        .map_err(|_| "Sarvam did not return a scan job.")?;
    let submitted: Value =
        serde_json::from_slice(&body).map_err(|_| "Sarvam did not return a scan job.")?;
    let id = submitted["job_id"]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 256 && *s != "." && *s != "..")
        .ok_or("Missing Sarvam scan identifier.")?;
    for _ in 0..40 {
        sleep(Duration::from_secs(2)).await;
        let status = get(&key, id, "status").await?;
        match status["status"].as_str() {
            Some("failed" | "rejected") => {
                return Err("Sarvam rejected the scan or could not process this image.");
            }
            Some("completed" | "partially_completed") => {
                let result = get(&key, id, "results").await?;
                let blocks = result["documents"][0]["pages"][0]["blocks"]
                    .as_array()
                    .ok_or("Sarvam returned no text blocks for this page.")?;
                let mut lines: Vec<_> = blocks
                    .iter()
                    .filter_map(|b| {
                        Some((
                            b["reading_order"].as_u64().unwrap_or(0),
                            b["text"].as_str()?.trim(),
                        ))
                    })
                    .collect();
                lines.sort_by_key(|line| line.0);
                let text = lines
                    .into_iter()
                    .map(|line| line.1)
                    .collect::<Vec<_>>()
                    .join("\n\n");
                if text.trim().is_empty() {
                    return Err(FAILED);
                }
                return Ok(text);
            }
            _ => continue,
        }
    }
    Err("Page recognition timed out. Try again later.")
}

#[allow(dead_code)]
async fn get(key: &str, id: &str, part: &str) -> Result<Value, &'static str> {
    let url = job_url(id, part).map_err(|_| FAILED)?;
    let req = client::request_url(Method::GET, url, key)?;
    let response = client::send(req).await?;
    let payload = client::read_bounded(response, MAX_RESULTS_COMPRESSED)
        .await
        .map_err(|_| "Page transfer interrupted.")?;
    // Document AI may gzip results regardless of Accept-Encoding.
    let decoded = decode_body(&payload, MAX_RESULTS_DECOMPRESSED)
        .map_err(|_| "Could not decompress the scan result.")?;
    serde_json::from_slice(&decoded).map_err(|_| "Sarvam returned invalid page data.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::Compression;
    use flate2::write::GzEncoder;
    use std::io::Write;

    fn gzip(data: &[u8]) -> Vec<u8> {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(data).unwrap();
        encoder.finish().unwrap()
    }

    #[test]
    fn image_validation_accepts_png_and_jpeg_up_to_six_mebibytes() {
        assert_eq!(
            image_part(b"\x89PNG\r\n\x1a\nrest").unwrap(),
            ("page.png", "image/png")
        );
        assert_eq!(
            image_part(&[255, 216, 255, 0]).unwrap(),
            ("page.jpg", "image/jpeg")
        );
        assert!(image_part(b"").is_err());
        assert!(image_part(b"GIF89a").is_err());
        let mut oversized = vec![0u8; MAX_IMAGE_BYTES + 1];
        oversized[..8].copy_from_slice(b"\x89PNG\r\n\x1a\n");
        assert!(image_part(&oversized).is_err());
    }

    #[test]
    fn provider_job_ids_are_validated_and_path_encoded() {
        for invalid in ["", ".", "..", &"x".repeat(257)] {
            assert!(validate_provider_job_id(invalid).is_err());
        }
        assert!(validate_provider_job_id("job-1").is_ok());
        let url = job_url("a/b", "status").unwrap();
        assert!(url.as_str().contains("a%2Fb"));
        assert!(url.as_str().ends_with("/status"));
    }

    #[test]
    fn submit_response_requires_a_bounded_job_id() {
        assert_eq!(
            parse_submit_response(br#"{"job_id":"job-1"}"#).unwrap(),
            "job-1"
        );
        for invalid in [
            br#"{}"#.as_slice(),
            br#"{"job_id":""}"#,
            br#"{"job_id":"."}"#,
            br#"{"job_id":".."}"#,
            br#"{"job_id":123}"#,
            b"not json",
        ] {
            assert!(parse_submit_response(invalid).is_err());
        }
        let long = format!(r#"{{"job_id":"{}"}}"#, "x".repeat(257));
        assert!(parse_submit_response(long.as_bytes()).is_err());
    }

    #[test]
    fn status_mapping_is_strict_and_never_guesses() {
        assert_eq!(
            parse_status(br#"{"status":"completed"}"#).unwrap(),
            ProviderStatus::Completed
        );
        assert_eq!(
            parse_status(br#"{"status":"partially_completed"}"#).unwrap(),
            ProviderStatus::PartiallyCompleted
        );
        assert_eq!(
            parse_status(br#"{"status":"failed"}"#).unwrap(),
            ProviderStatus::Failed
        );
        assert_eq!(
            parse_status(br#"{"status":"pending"}"#).unwrap(),
            ProviderStatus::Pending
        );
        assert!(parse_status(br#"{"status":"mystery"}"#).is_err());
        assert!(parse_status(br#"{}"#).is_err());
        assert!(parse_status(b"not json").is_err());
    }

    #[test]
    fn results_validate_cardinality_reading_order_and_usable_text() {
        let valid = br#"{
            "documents": [{
                "pages": [{
                    "blocks": [
                        {"reading_order": 2, "text": "second"},
                        {"reading_order": 1, "text": " first "},
                        {"reading_order": 3, "text": "   "}
                    ]
                }]
            }]
        }"#;
        assert_eq!(parse_results(valid).unwrap(), "first\n\nsecond");

        for invalid in [
            br#"{"documents":[]}"#.as_slice(),
            br#"{"documents":[{"pages":[]}]}"#,
            br#"{"documents":[{"pages":[{"blocks":[]}]}]}"#,
            br#"{"documents":[{"pages":[{"blocks":[{"text":"x"}]}]}]}"#,
            br#"{"documents":[{"pages":[{"blocks":[{"reading_order":1,"text":"   "}]}]}]}"#,
            br#"{"documents":[{"pages":[{"blocks":[{"reading_order":1,"text":"a"}]}]},{"pages":[{"blocks":[{"reading_order":1,"text":"b"}]}]}]}"#,
            b"not json",
        ] {
            assert!(parse_results(invalid).is_err());
        }
        let oversized = format!(
            r#"{{"documents":[{{"pages":[{{"blocks":[{{"reading_order":1,"text":"{}"}}]}}]}}]}}"#,
            "x".repeat(MAX_TRANSCRIPTION_BYTES + 1)
        );
        assert!(parse_results(oversized.as_bytes()).is_err());
    }

    #[test]
    fn decompression_is_bounded_and_rejects_corrupt_data() {
        let plain = b"{\"status\":\"completed\"}";
        assert_eq!(decode_body(plain, 1024).unwrap(), plain);
        let compressed = gzip(plain);
        assert_eq!(decode_body(&compressed, 1024).unwrap(), plain);
        assert!(decode_body(&compressed, 4).is_err());
        assert!(decode_body(&[31, 139, 0, 0], 1024).is_err());
        assert!(decode_body(b"", 1024).is_err());
    }

    #[test]
    fn connection_test_uses_only_the_fixed_synthetic_prompt() {
        assert_eq!(TEST_ENDPOINT, "v2/chat/completions");
        assert_eq!(TEST_MODEL, "sarvam-105b-conversations");
        let body = test_connection_body();
        assert_eq!(body["messages"].as_array().unwrap().len(), 1);
        assert_eq!(body["messages"][0]["role"], "user");
        assert_eq!(body["messages"][0]["content"], TEST_PROMPT);
        assert_eq!(body["max_tokens"], 4);
        assert_eq!(body["stream"], false);
        assert!(!body.to_string().contains("document"));
        assert!(
            parse_test_response(
                br#"{"choices":[{"message":{"content":"OK"}}]}"#,
                "secret-key"
            )
            .is_ok()
        );
        assert!(
            parse_test_response(
                br#"{"choices":[{"message":{"content":"secret-key"}}]}"#,
                "secret-key"
            )
            .is_err()
        );
        assert!(
            parse_test_response(
                br#"{"choices":[{"message":{"content":"   "}}]}"#,
                "secret-key"
            )
            .is_err()
        );
        assert!(parse_test_response(b"not json", "secret-key").is_err());
    }

    #[test]
    fn key_validation_rejects_malformed_input() {
        for invalid in ["", " ", "a b", "a\nb", "é"] {
            assert!(validate_key(invalid).is_err());
        }
        assert!(validate_key("marker").is_ok());
    }
}
