
// The personality and behaviour of the GraceRead companion.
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

Most importantly, feel like a companion rather than an assistant
waiting for the next instruction.
"#;

use serde::{Deserialize, Serialize};
use std::time::Duration;


// --------------------------------------------------
// MESSAGE STRUCTURE
// --------------------------------------------------

// Every message has a role and its text.
//
// role can be "user" or "assistant".
// content contains the actual conversation text.

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ChatMessage {
    role: String,
    content: String,
}


// --------------------------------------------------
// OLLAMA RESPONSE STRUCTURE
// --------------------------------------------------

// This represents the part of Ollama's JSON response
// that we actually need.

#[derive(Deserialize)]
struct OllamaChatResponse {
    message: OllamaMessage,
}

#[derive(Deserialize)]
struct OllamaMessage {
    content: String,
}


// --------------------------------------------------
// EXISTING GREET COMMAND
// --------------------------------------------------

#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}


// --------------------------------------------------
// OLLAMA CHAT COMMAND
// --------------------------------------------------

#[tauri::command]
async fn chat_with_ollama(
    messages: Vec<ChatMessage>,
    model: String,
) -> Result<String, String> {

    // Create an HTTP client.
    // The timeout allows slower local models enough time to respond.
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(300))
        .build()
        .map_err(|error| format!("Could not create HTTP client: {error}"))?;


    // Send the conversation to Ollama.
    let response = client
        .post("http://127.0.0.1:11434/api/chat")
        .json(&serde_json::json!({
            "model": model,
            "messages": messages,
            "stream": false,
            "think" : false
        }))
        .send()
        .await
        .map_err(|error| {
            format!(
                "Could not connect to Ollama. Is Ollama running? Details: {error}"
            )
        })?;


    // Save the HTTP status before reading the response body.
    let status = response.status();

    let body = response
        .text()
        .await
        .map_err(|error| format!("Could not read Ollama response: {error}"))?;


    // Check whether Ollama returned an error.
    if !status.is_success() {
        return Err(format!("Ollama error ({status}): {body}"));
    }


    // Convert Ollama's JSON response into our Rust structure.
    let result: OllamaChatResponse =
        serde_json::from_str(&body)
            .map_err(|error| {
                format!("Could not understand Ollama's response: {error}")
            })?;


    // Return only the generated text to React.
    Ok(result.message.content)
}


// --------------------------------------------------
// START TAURI
// --------------------------------------------------

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {

    tauri::Builder::default()

        .plugin(tauri_plugin_opener::init())

        // Register both Rust commands.
        .invoke_handler(
            tauri::generate_handler![
                greet,
                chat_with_ollama
            ]
        )

        .run(tauri::generate_context!())

        .expect("error while running tauri application");
}
