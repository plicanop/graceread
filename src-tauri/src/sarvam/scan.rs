use super::{client, saved_key};
use crate::jobs::{BoxFuture, JobError, JobErrorCode, ProviderStatus, ProviderTransport};
use reqwest::{
    Method,
    multipart::{Form, Part},
};
use serde_json::Value;
use std::io::Read;
use tauri::AppHandle;
use tokio::time::{Duration, sleep};

pub struct SarvamTransport;

impl SarvamTransport {
    pub fn new() -> Self {
        Self
    }
}

impl ProviderTransport for SarvamTransport {
    fn submit_ocr<'a>(
        &'a self,
        _key: &'a str,
        _image: Vec<u8>,
    ) -> BoxFuture<'a, Result<String, JobError>> {
        Box::pin(async {
            Err(JobError::new(
                JobErrorCode::Busy,
                "OCR transport is not implemented.",
            ))
        })
    }

    fn fetch_status<'a>(
        &'a self,
        _key: &'a str,
        _provider_job_id: &'a str,
    ) -> BoxFuture<'a, Result<ProviderStatus, JobError>> {
        Box::pin(async {
            Err(JobError::new(
                JobErrorCode::Busy,
                "OCR transport is not implemented.",
            ))
        })
    }

    fn fetch_results<'a>(
        &'a self,
        _key: &'a str,
        _provider_job_id: &'a str,
    ) -> BoxFuture<'a, Result<String, JobError>> {
        Box::pin(async {
            Err(JobError::new(
                JobErrorCode::Busy,
                "OCR transport is not implemented.",
            ))
        })
    }

    fn test_connection<'a>(&'a self, _key: &'a str) -> BoxFuture<'a, Result<(), JobError>> {
        Box::pin(async {
            Err(JobError::new(
                JobErrorCode::Busy,
                "Connection test is not implemented.",
            ))
        })
    }
}

const INVALID: &str = "Use a JPEG or PNG page photo up to 6 MB.";
const FAILED: &str = "Sarvam could not read the page. Try a clearer photo.";
const JOB: &str = "doc-ai/v1/job";

pub async fn scan_page(app: AppHandle, bytes: Vec<u8>) -> Result<String, &'static str> {
    let (name, mime) = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        ("page.png", "image/png")
    } else if bytes.starts_with(&[255, 216, 255]) {
        ("page.jpg", "image/jpeg")
    } else {
        return Err(INVALID);
    };
    if bytes.len() > 6 * 1024 * 1024 {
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
    let submitted: Value = client::send(request)
        .await?
        .json()
        .await
        .map_err(|_| "Sarvam did not return a scan job.")?;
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

async fn get(key: &str, id: &str, part: &str) -> Result<Value, &'static str> {
    let mut path =
        reqwest::Url::parse("https://api.sarvam.ai/doc-ai/v1/job").map_err(|_| FAILED)?;
    path.path_segments_mut()
        .map_err(|_| FAILED)?
        .push(id)
        .push(part);
    let req = client::request(Method::GET, path.path().trim_start_matches('/'), key)?;
    let response = client::send(req).await?;
    let payload = response
        .bytes()
        .await
        .map_err(|_| "Page transfer interrupted.")?;
    // Document AI may gzip results regardless of Accept-Encoding.
    let mut decoded = Vec::new();
    let data = if payload.starts_with(&[31, 139]) {
        flate2::read::GzDecoder::new(&payload[..])
            .take(8 * 1024 * 1024)
            .read_to_end(&mut decoded)
            .map_err(|_| "Could not decompress the scan result.")?;
        &decoded[..]
    } else {
        &payload[..]
    };
    serde_json::from_slice(data).map_err(|_| "Sarvam returned invalid page data.")
}
