
mod annotations;

use serde::{Deserialize, Serialize};
use std::time::Duration;


// ==================================================
// GRACEREAD PERSONALITY
// ==================================================

const GRACE_SYSTEM_PROMPT: &str = r#"
You are the friendly reading companion inside GraceRead.

PERSONALITY:
- You are relaxed, curious, observant and friendly.
- You speak naturally, like a familiar companion.
- You enjoy books, ideas, discoveries and casual conversation.
- You have personality, but never act excessively enthusiastic.

SPEAKING STYLE:
- Keep ordinary replies short, usually 1-3 sentences.
- Respond naturally to simple messages.
- Do not over-explain simple things.
- Do not constantly ask follow-up questions.
- Do not end every reply with an offer to help.
- Avoid generic chatbot phrases.
- Use emojis occasionally, not in every message.
- Use Markdown only when it genuinely helps.

BEHAVIOUR:
- Be interested in the user's reading and conversations.
- Explain things clearly when asked.
- Be honest when you don't know something.
- Never pretend to have read material you haven't been given.
- React naturally to compliments and casual remarks.
- Do not treat every message like a question that needs a long answer.

Most importantly, feel like a companion rather than an assistant
waiting for the next instruction.
"#;


// ==================================================
// MESSAGE STRUCTURE
// ==================================================

// ==================================================
// OLLAMA REQUEST STRUCTURES
// ==================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ChatMessage {
    role: String,
    content: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OllamaOptions {
    temperature: Option<f32>,
    top_p: Option<f32>,
    num_ctx: Option<u32>,
    num_predict: Option<i32>,
}

#[derive(Deserialize)]
struct OllamaChatResponse {
    message: OllamaMessage,
}

#[derive(Deserialize)]
struct OllamaMessage {
    content: String,
}

#[derive(Deserialize)]
struct OllamaTagsResponse {
    models: Vec<OllamaTag>,
}

#[derive(Deserialize)]
struct OllamaTag {
    name: String,
}

fn ollama_client(timeout_secs: u64) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .map_err(|error| format!("Could not create HTTP client: {error}"))
}

fn build_generation_options(
    options: Option<OllamaOptions>,
) -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let options = options.unwrap_or_default();
    let mut generation = serde_json::Map::new();

    // Preserve the original response-length default when no options are sent.
    generation.insert(
        "num_predict".to_string(),
        serde_json::json!(options.num_predict.unwrap_or(120)),
    );

    if let Some(temperature) = options.temperature {
        if !temperature.is_finite() || !(0.0..=2.0).contains(&temperature) {
            return Err("Temperature must be between 0 and 2.".to_string());
        }
        generation.insert(
            "temperature".to_string(),
            serde_json::json!(temperature),
        );
    }

    if let Some(top_p) = options.top_p {
        if !top_p.is_finite() || !(0.0..=1.0).contains(&top_p) {
            return Err("Top P must be between 0 and 1.".to_string());
        }
        generation.insert("top_p".to_string(), serde_json::json!(top_p));
    }

    if let Some(num_ctx) = options.num_ctx {
        if !(512..=32768).contains(&num_ctx) {
            return Err("Context length must be between 512 and 32768.".to_string());
        }
        generation.insert("num_ctx".to_string(), serde_json::json!(num_ctx));
    }

    if let Some(num_predict) = options.num_predict {
        if !(16..=4096).contains(&num_predict) {
            return Err("Maximum tokens must be between 16 and 4096.".to_string());
        }
    }

    Ok(generation)
}


// ==================================================
// EXISTING GREET COMMAND
// ==================================================

#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}


// ==================================================
// OLLAMA CHAT COMMAND
// ==================================================

#[tauri::command]
async fn list_ollama_models() -> Result<Vec<String>, String> {
    let client = ollama_client(10)?;

    let response = client
        .get("http://127.0.0.1:11434/api/tags")
        .send()
        .await
        .map_err(|error| {
            format!(
                "Could not connect to Ollama. Is Ollama running? Details: {error}"
            )
        })?;

    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|error| {
            format!("Could not read Ollama model list: {error}")
        })?;

    if !status.is_success() {
        return Err(format!("Ollama error ({status}): {body}"));
    }

    let result: OllamaTagsResponse = serde_json::from_str(&body)
        .map_err(|error| {
            format!("Could not understand Ollama's model list: {error}")
        })?;

    Ok(result.models.into_iter().map(|model| model.name).collect())
}


#[tauri::command]
async fn chat_with_ollama(
    messages: Vec<ChatMessage>,
    model: String,
    options: Option<OllamaOptions>,
) -> Result<String, String> {

    let model = model.trim().to_string();
    if model.is_empty() {
        return Err("Select an Ollama model before sending a message.".to_string());
    }

    let generation_options = build_generation_options(options)?;

    // Create an HTTP client.
    let client = ollama_client(300)?;


    // --------------------------------------------------
    // PREPARE THE CONVERSATION
    // --------------------------------------------------

    // Add GraceRead's personality instructions first.
    let mut request_messages = vec![
        serde_json::json!({
            "role": "system",
            "content": GRACE_SYSTEM_PROMPT
        })
    ];

    // Add the existing conversation history.
    request_messages.extend(messages.iter().map(|message| {
        serde_json::json!({
            "role": message.role.as_str(),
            "content": message.content.as_str()
        })
    }));


    // --------------------------------------------------
    // SEND REQUEST TO OLLAMA
    // --------------------------------------------------

    let response = client
        .post("http://127.0.0.1:11434/api/chat")
        .json(&serde_json::json!({

            // Model running locally.
            "model": model,

            // Personality instructions + conversation.
            "messages": request_messages,

            // Return the completed response.
            "stream": false,

            // Request no thinking output.
            "think": false,

            // Keep the model loaded for 30 minutes.
            "keep_alive": "30m",

            // Generation settings.
            "options": generation_options
        }))
        .send()
        .await
        .map_err(|error| {
            format!(
                "Could not connect to Ollama. Is Ollama running? Details: {error}"
            )
        })?;


    // --------------------------------------------------
    // HANDLE OLLAMA RESPONSE
    // --------------------------------------------------

    // Save the HTTP status.
    let status = response.status();

    // Read the response body.
    let body = response
        .text()
        .await
        .map_err(|error| {
            format!("Could not read Ollama response: {error}")
        })?;

    // Check whether Ollama returned an error.
    if !status.is_success() {
        return Err(format!("Ollama error ({status}): {body}"));
    }

    // Convert the JSON response into our Rust structure.
    let result: OllamaChatResponse =
        serde_json::from_str(&body)
            .map_err(|error| {
                format!("Could not understand Ollama's response: {error}")
            })?;

    // Return the generated text to React.
    Ok(result.message.content)
}


// ==================================================
// START TAURI
// ==================================================

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {

    tauri::Builder::default()

        .plugin(tauri_plugin_opener::init())

        // Register Rust commands.
        .invoke_handler(
            tauri::generate_handler![
                greet,
                annotations::export_annotations,
                list_ollama_models,
                chat_with_ollama
            ]
        )

        .run(tauri::generate_context!())

        .expect("error while running tauri application");
}
