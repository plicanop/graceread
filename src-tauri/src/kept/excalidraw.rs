use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::KeptError;
use super::model::{KeptItem, contains_script_tag};

pub const EXCALIDRAW_SCENE_VERSION: u32 = 2;
pub const MAX_SAFE_JSON_INTEGER: u64 = 9_007_199_254_740_991;
pub const MAX_SCENE_BYTES: usize = 4 * 1024 * 1024;

const CARD_WIDTH: f64 = 360.0;
const CARD_PADDING: f64 = 16.0;
const CARD_MIN_HEIGHT: f64 = 120.0;
const CARD_FONT_SIZE: f64 = 16.0;
const CARD_LINE_HEIGHT: f64 = 1.25;
const PROJECTION_GAP: f64 = 24.0;
const GRID_SCAN_LIMIT: usize = 64;

/// Persisted Excalidraw scene contract. The JSON strings are kept verbatim so
/// Excalidraw-specific fields survive round trips, while validation bounds
/// size, shape, scripts and external URLs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExcalidrawSceneSnapshot {
    pub version: u32,
    pub revision: u64,
    pub elements_json: String,
    pub app_state_json: String,
}

impl ExcalidrawSceneSnapshot {
    pub fn new(elements: &Value, app_state: &Value) -> Result<Self, KeptError> {
        let elements_json =
            serde_json::to_string(elements).map_err(|_| KeptError::InvalidSceneJson {
                field: "elements_json",
                reason: "could not serialize",
            })?;
        let app_state_json =
            serde_json::to_string(app_state).map_err(|_| KeptError::InvalidSceneJson {
                field: "app_state_json",
                reason: "could not serialize",
            })?;
        Self::from_parts(EXCALIDRAW_SCENE_VERSION, 0, elements_json, app_state_json)
    }

    pub fn from_parts(
        version: u32,
        revision: u64,
        elements_json: String,
        app_state_json: String,
    ) -> Result<Self, KeptError> {
        let snapshot = Self {
            version,
            revision,
            elements_json,
            app_state_json,
        };
        snapshot.validate()?;
        Ok(snapshot)
    }

    pub fn validate(&self) -> Result<(), KeptError> {
        if !(1..=EXCALIDRAW_SCENE_VERSION).contains(&self.version) {
            return Err(KeptError::InvalidSceneVersion(self.version));
        }
        if self.revision > MAX_SAFE_JSON_INTEGER {
            return Err(KeptError::InvalidRevision(self.revision));
        }
        let bytes = self
            .elements_json
            .len()
            .saturating_add(self.app_state_json.len());
        if bytes > MAX_SCENE_BYTES {
            return Err(KeptError::SceneTooLarge {
                bytes,
                max: MAX_SCENE_BYTES,
            });
        }

        let elements: Value =
            serde_json::from_str(&self.elements_json).map_err(|_| KeptError::InvalidSceneJson {
                field: "elements_json",
                reason: "must be valid JSON",
            })?;
        let app_state: Value = serde_json::from_str(&self.app_state_json).map_err(|_| {
            KeptError::InvalidSceneJson {
                field: "app_state_json",
                reason: "must be valid JSON",
            }
        })?;

        let elements_array = elements.as_array().ok_or(KeptError::InvalidSceneShape(
            "elements_json must be a JSON array",
        ))?;
        validate_elements_shape(elements_array)?;
        if !app_state.is_object() {
            return Err(KeptError::InvalidSceneShape(
                "app_state_json must be a JSON object",
            ));
        }

        scan_json_security(&elements, "elements_json", false, false)?;
        scan_json_security(&app_state, "app_state_json", false, false)?;
        Ok(())
    }

    pub fn payload_bytes(&self) -> usize {
        self.elements_json
            .len()
            .saturating_add(self.app_state_json.len())
    }

    pub fn elements(&self) -> Result<Value, KeptError> {
        serde_json::from_str(&self.elements_json).map_err(|_| KeptError::InvalidSceneJson {
            field: "elements_json",
            reason: "must be valid JSON",
        })
    }

    pub fn app_state(&self) -> Result<Value, KeptError> {
        serde_json::from_str(&self.app_state_json).map_err(|_| KeptError::InvalidSceneJson {
            field: "app_state_json",
            reason: "must be valid JSON",
        })
    }

    /// Optimistic concurrency: a write must name the revision it observed. A
    /// stale write returns `RevisionConflict` and never alters the snapshot.
    pub fn commit(
        &self,
        expected_revision: u64,
        elements_json: String,
        app_state_json: String,
    ) -> Result<Self, KeptError> {
        self.validate()?;
        if expected_revision != self.revision {
            return Err(KeptError::RevisionConflict {
                expected: expected_revision,
                actual: self.revision,
            });
        }
        let next_revision = self
            .revision
            .checked_add(1)
            .ok_or(KeptError::RevisionOverflow)?;
        if next_revision > MAX_SAFE_JSON_INTEGER {
            return Err(KeptError::RevisionOverflow);
        }
        Self::from_parts(self.version, next_revision, elements_json, app_state_json)
    }

    pub fn commit_values(
        &self,
        expected_revision: u64,
        elements: &Value,
        app_state: &Value,
    ) -> Result<Self, KeptError> {
        let elements_json =
            serde_json::to_string(elements).map_err(|_| KeptError::InvalidSceneJson {
                field: "elements_json",
                reason: "could not serialize",
            })?;
        let app_state_json =
            serde_json::to_string(app_state).map_err(|_| KeptError::InvalidSceneJson {
                field: "app_state_json",
                reason: "could not serialize",
            })?;
        self.commit(expected_revision, elements_json, app_state_json)
    }
}

fn validate_elements_shape(elements: &[Value]) -> Result<(), KeptError> {
    for element in elements {
        let Some(object) = element.as_object() else {
            return Err(KeptError::InvalidSceneShape(
                "each element must be a JSON object",
            ));
        };
        let id = object.get("id").and_then(Value::as_str).unwrap_or("");
        if id.trim().is_empty() {
            return Err(KeptError::InvalidSceneShape(
                "each element needs a non-empty string id",
            ));
        }
        let kind = object.get("type").and_then(Value::as_str).unwrap_or("");
        if kind.trim().is_empty() {
            return Err(KeptError::InvalidSceneShape(
                "each element needs a non-empty string type",
            ));
        }
        for field in ["x", "y", "width", "height"] {
            let Some(number) = object.get(field).and_then(Value::as_f64) else {
                return Err(KeptError::InvalidSceneShape(
                    "each element needs numeric x, y, width and height",
                ));
            };
            if !number.is_finite() {
                return Err(KeptError::InvalidSceneJson {
                    field: "elements_json",
                    reason: "element coordinates must be finite",
                });
            }
            if (field == "width" || field == "height") && number < 0.0 {
                return Err(KeptError::InvalidSceneShape(
                    "element width and height must not be negative",
                ));
            }
        }
        if let Some(deleted) = object.get("isDeleted")
            && !deleted.is_boolean()
        {
            return Err(KeptError::InvalidSceneShape("isDeleted must be a boolean"));
        }
    }
    Ok(())
}

fn is_external_url_string(value: &str) -> bool {
    let trimmed = value.trim().to_ascii_lowercase();
    trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("ftp://")
        || trimmed.starts_with("ws://")
        || trimmed.starts_with("wss://")
        || trimmed.starts_with("//")
        || trimmed.starts_with("javascript:")
        || trimmed.starts_with("data:text/html")
}

fn contains_external_url(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    lower.contains("http://")
        || lower.contains("https://")
        || lower.contains("ftp://")
        || lower.contains("javascript:")
        || lower.contains("data:text/html")
        || lower.trim_start().starts_with("//")
}

fn is_url_key(key: &str) -> bool {
    matches!(
        key.to_ascii_lowercase().as_str(),
        "link" | "src" | "url" | "imageurl" | "dataurl" | "href"
    )
}

fn scan_json_security(
    value: &Value,
    field: &'static str,
    url_context: bool,
    image_context: bool,
) -> Result<(), KeptError> {
    match value {
        Value::String(text) => {
            if contains_script_tag(text) {
                return Err(KeptError::UnsafeSceneContent("script tag"));
            }
            let lower = text.to_ascii_lowercase();
            if lower.contains("javascript:") || lower.contains("data:text/html") {
                return Err(KeptError::UnsafeSceneContent("active URL scheme"));
            }
            if is_external_url_string(text) {
                return Err(KeptError::UnsafeSceneContent("external URL"));
            }
            if (url_context || image_context) && contains_external_url(text) {
                return Err(KeptError::UnsafeSceneContent("external image URL"));
            }
            Ok(())
        }
        Value::Number(number) => {
            if number.as_f64().is_none_or(|value| !value.is_finite()) {
                return Err(KeptError::InvalidSceneJson {
                    field,
                    reason: "numbers must be finite",
                });
            }
            Ok(())
        }
        Value::Array(items) => {
            for item in items {
                scan_json_security(item, field, url_context, image_context)?;
            }
            Ok(())
        }
        Value::Object(object) => {
            let is_image =
                image_context || object.get("type").and_then(Value::as_str) == Some("image");
            for (key, item) in object {
                if contains_script_tag(key) {
                    return Err(KeptError::UnsafeSceneContent("script tag"));
                }
                scan_json_security(item, field, is_url_key(key), is_image)?;
            }
            Ok(())
        }
        Value::Null | Value::Bool(_) => Ok(()),
    }
}

#[derive(Debug, Clone, Copy)]
struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

fn collect_bounding_boxes(elements: &[Value]) -> Vec<Rect> {
    let mut boxes = Vec::new();
    for element in elements {
        let Some(object) = element.as_object() else {
            continue;
        };
        if object.get("isDeleted").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        let Some(x) = object.get("x").and_then(Value::as_f64) else {
            continue;
        };
        let Some(y) = object.get("y").and_then(Value::as_f64) else {
            continue;
        };
        let Some(width) = object.get("width").and_then(Value::as_f64) else {
            continue;
        };
        let Some(height) = object.get("height").and_then(Value::as_f64) else {
            continue;
        };
        if ![x, y, width, height].iter().all(|value| value.is_finite()) {
            continue;
        }
        let width = width.abs();
        let height = height.abs();
        let angle = object
            .get("angle")
            .and_then(Value::as_f64)
            .filter(|value| value.is_finite())
            .unwrap_or(0.0)
            .to_radians();
        let (sin, cos) = angle.sin_cos();
        let rotated_width = width * cos.abs() + height * sin.abs();
        let rotated_height = width * sin.abs() + height * cos.abs();
        let center_x = x + width / 2.0;
        let center_y = y + height / 2.0;
        boxes.push(Rect {
            x: center_x - rotated_width / 2.0,
            y: center_y - rotated_height / 2.0,
            width: rotated_width,
            height: rotated_height,
        });
    }
    boxes
}

fn overlaps(a: Rect, b: Rect, gap: f64) -> bool {
    a.x < b.x + b.width + gap
        && a.x + a.width + gap > b.x
        && a.y < b.y + b.height + gap
        && a.y + a.height + gap > b.y
}

fn find_position(width: f64, height: f64, boxes: &[Rect]) -> (f64, f64) {
    if boxes.is_empty() {
        return (0.0, 0.0);
    }
    let step_x = width + PROJECTION_GAP;
    let step_y = height + PROJECTION_GAP;
    for row in 0..GRID_SCAN_LIMIT {
        for column in 0..GRID_SCAN_LIMIT {
            let candidate = Rect {
                x: column as f64 * step_x,
                y: row as f64 * step_y,
                width,
                height,
            };
            if boxes
                .iter()
                .all(|existing| !overlaps(candidate, *existing, PROJECTION_GAP))
            {
                return (candidate.x, candidate.y);
            }
        }
    }
    let right_edge = boxes
        .iter()
        .map(|existing| existing.x + existing.width)
        .fold(f64::NEG_INFINITY, f64::max);
    let top_edge = boxes
        .iter()
        .map(|existing| existing.y)
        .fold(f64::INFINITY, f64::min);
    (right_edge + PROJECTION_GAP, top_edge)
}

fn fnv1a32(input: &str) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in input.bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

fn stable_id_token(id: &str) -> String {
    let mut token = String::new();
    for byte in id.bytes() {
        if byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_' {
            token.push(char::from(byte));
        } else {
            token.push('_');
        }
    }
    if token.is_empty() {
        token.push_str("item");
    }
    format!("{token}-{:08x}", fnv1a32(id))
}

fn unique_id(base: &str, used: &mut BTreeSet<String>) -> String {
    if used.insert(base.to_string()) {
        return base.to_string();
    }
    let mut suffix = 2u32;
    loop {
        let candidate = format!("{base}-{suffix}");
        if used.insert(candidate.clone()) {
            return candidate;
        }
        suffix += 1;
    }
}

fn estimate_text_height(text: &str, chars_per_line: usize, line_height_px: f64) -> f64 {
    let mut lines = 0usize;
    for paragraph in text.split('\n') {
        if paragraph.is_empty() {
            lines += 1;
        } else {
            lines += paragraph.chars().count().div_ceil(chars_per_line);
        }
    }
    lines.max(1) as f64 * line_height_px
}

/// Deterministically projects a Kept item into an Excalidraw container
/// rectangle plus its bound text element. The returned elements carry the
/// `customData` provenance needed to jump back to the source edition beat.
pub fn project_kept_item_to_excalidraw(
    item: &KeptItem,
    existing_elements: &[Value],
) -> Result<Vec<Value>, KeptError> {
    item.validate()?;

    let display_text = format!("{}\n\n{}", item.title, item.body);
    let line_height_px = CARD_FONT_SIZE * CARD_LINE_HEIGHT;
    let chars_per_line =
        (((CARD_WIDTH - 2.0 * CARD_PADDING) / (CARD_FONT_SIZE * 0.55)).floor() as usize).max(1);
    let text_height = estimate_text_height(&display_text, chars_per_line, line_height_px);
    let text_width = CARD_WIDTH - 2.0 * CARD_PADDING;
    let card_height = (text_height + 2.0 * CARD_PADDING).max(CARD_MIN_HEIGHT);

    let boxes = collect_bounding_boxes(existing_elements);
    let (x, y) = find_position(CARD_WIDTH, card_height, &boxes);

    let mut used_ids = BTreeSet::new();
    for element in existing_elements {
        if let Some(id) = element.get("id").and_then(Value::as_str) {
            used_ids.insert(id.to_string());
        }
    }
    let token = stable_id_token(&item.id);
    let container_id = unique_id(&format!("graceread-kept-{token}-container"), &mut used_ids);
    let text_id = unique_id(&format!("{container_id}-text"), &mut used_ids);

    let seed = fnv1a32(&format!("{}:container:seed", item.id)).max(1);
    let nonce = fnv1a32(&format!("{}:container:nonce", item.id));
    let text_seed = fnv1a32(&format!("{}:text:seed", item.id)).max(1);
    let text_nonce = fnv1a32(&format!("{}:text:nonce", item.id));

    let custom_data = serde_json::json!({
        "gracereadKeptId": item.id,
        "documentId": item.provenance.document_id,
        "editionId": item.provenance.edition_id,
        "beatId": item.provenance.beat_id,
        "epistemicStatus": item.epistemic_status.as_str(),
    });

    let container = serde_json::json!({
        "id": container_id,
        "type": "rectangle",
        "x": x,
        "y": y,
        "width": CARD_WIDTH,
        "height": card_height,
        "angle": 0.0,
        "strokeColor": "#1f1f1f",
        "backgroundColor": "transparent",
        "fillStyle": "solid",
        "strokeWidth": 1,
        "strokeStyle": "solid",
        "roughness": 0,
        "opacity": 100,
        "groupIds": [],
        "frameId": null,
        "roundness": null,
        "seed": seed,
        "version": 1,
        "versionNonce": nonce,
        "isDeleted": false,
        "boundElements": [{"type": "text", "id": text_id}],
        "updated": 0,
        "link": null,
        "locked": false,
        "customData": custom_data,
    });

    let text = serde_json::json!({
        "id": text_id,
        "type": "text",
        "x": x + CARD_PADDING,
        "y": y + CARD_PADDING,
        "width": text_width,
        "height": text_height,
        "angle": 0.0,
        "strokeColor": "#1f1f1f",
        "backgroundColor": "transparent",
        "fillStyle": "solid",
        "strokeWidth": 1,
        "strokeStyle": "solid",
        "roughness": 0,
        "opacity": 100,
        "groupIds": [],
        "frameId": null,
        "roundness": null,
        "seed": text_seed,
        "version": 1,
        "versionNonce": text_nonce,
        "isDeleted": false,
        "boundElements": null,
        "updated": 0,
        "link": null,
        "locked": false,
        "text": display_text,
        "originalText": display_text,
        "fontSize": CARD_FONT_SIZE,
        "fontFamily": 1,
        "textAlign": "left",
        "verticalAlign": "top",
        "containerId": container_id,
        "lineHeight": CARD_LINE_HEIGHT,
        "autoResize": true,
        "customData": custom_data,
    });

    Ok(vec![container, text])
}
