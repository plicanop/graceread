use serde::{Deserialize, Serialize};
use std::time::Duration;


// ==================================================
// CONFIGURATION
// ==================================================

const SARVAM_API_URL: &str =
    "https://api.sarvam.ai/v2/chat/completions";

const SARVAM_MODEL: &str = "sarvam-105b";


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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

impl ChatMessage {
    pub fn new(
        role: impl Into<String>,
        content: impl Into<String>,
    ) -> Self {
        Self {
            role: role.into(),
            content: content.into(),
        }
    }
}


// ==================================================
// SARVAM RESPONSE STRUCTURES
// ==================================================

#[derive(Debug, Deserialize)]
struct SarvamApiResponse {
    model: Option<String>,
    choices: Vec<SarvamChoice>,
}

#[derive(Debug, Deserialize)]
struct SarvamChoice {
    message: SarvamAssistantMessage,
}

#[derive(Debug, Deserialize)]
struct SarvamAssistantMessage {
    content: Option<String>,
}


// ==================================================
// PUBLIC SARVAM RESPONSE
// ==================================================

#[derive(Debug)]
pub struct SarvamReply {
    pub model: String,
    pub content: String,
}


// ==================================================
// SARVAM API SERVICE
// ==================================================

pub async fn request_sarvam(
    messages: Vec<ChatMessage>,
) -> Result<SarvamReply, String> {

    // --------------------------------------------------
    // LOAD API KEY
    // --------------------------------------------------

    let api_key = std::env::var("SARVAM_API_KEY")
        .map_err(|_| {
            "SARVAM_API_KEY environment variable is missing."
                .to_string()
        })?;

    if api_key.trim().is_empty() {
        return Err("SARVAM_API_KEY is empty.".to_string());
    }


    // --------------------------------------------------
    // CREATE HTTP CLIENT
    // --------------------------------------------------

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(300))
        .build()
        .map_err(|error| {
            format!("Could not create HTTP client: {error}")
        })?;


    // --------------------------------------------------
    // PREPARE CONVERSATION
    // --------------------------------------------------

    // Add Grace's personality instructions first.
    let mut request_messages = vec![
        serde_json::json!({
            "role": "system",
            "content": GRACE_SYSTEM_PROMPT
        })
    ];


    // Add previous conversation messages.
    for message in &messages {

        // Only user and assistant messages are accepted
        // from the conversation history.
        if message.role != "user"
            && message.role != "assistant"
        {
            return Err(format!(
                "Unsupported message role: {}",
                message.role
            ));
        }

        // Skip empty messages.
        if message.content.trim().is_empty() {
            continue;
        }

        request_messages.push(
            serde_json::json!({
                "role": message.role.as_str(),
                "content": message.content.as_str()
            })
        );
    }

    if request_messages.len() == 1 {
        return Err(
            "No valid conversation messages provided.".to_string()
        );
    }


    // --------------------------------------------------
    // SEND REQUEST TO SARVAM
    // --------------------------------------------------

    let response = client

        .post(SARVAM_API_URL)

        // Sarvam API authentication.
        .header("api-subscription-key", api_key)

        // Send JSON request.
        .json(&serde_json::json!({

            // Sarvam flagship model.
            "model": SARVAM_MODEL,

            // Grace personality + conversation history.
            "messages": request_messages,

            // Receive one complete JSON response.
            "stream": false

        }))

        .send()
        .await
        .map_err(|error| {
            format!("Could not connect to Sarvam API: {error}")
        })?;


    // --------------------------------------------------
    // HANDLE HTTP RESPONSE
    // --------------------------------------------------

    let status = response.status();

    let body = response
        .text()
        .await
        .map_err(|error| {
            format!("Could not read Sarvam response: {error}")
        })?;


    // Check whether the API request succeeded.
    if !status.is_success() {
        return Err(format!(
            "Sarvam API error ({status}): {body}"
        ));
    }


    // --------------------------------------------------
    // PARSE JSON RESPONSE
    // --------------------------------------------------

    let result: SarvamApiResponse =
        serde_json::from_str(&body)
            .map_err(|error| {
                format!(
                    "Could not parse Sarvam response: {error}. Body: {body}"
                )
            })?;


    // Extract the first response choice.
    let choice = result
        .choices
        .into_iter()
        .next()
        .ok_or_else(|| {
            "Sarvam returned no response choices.".to_string()
        })?;


    // Extract generated text.
    let content = choice
        .message
        .content
        .unwrap_or_default();


    if content.trim().is_empty() {
        return Err(
            "Sarvam returned an empty assistant response. \
             Check the token budget and API response."
                .to_string()
        );
    }


    // --------------------------------------------------
    // RETURN RESULT
    // --------------------------------------------------

    Ok(SarvamReply {
        model: result
            .model
            .unwrap_or_else(|| SARVAM_MODEL.to_string()),

        content,
    })
}


// ==================================================
// EXISTING GREET COMMAND
// ==================================================

#[tauri::command]
fn greet(name: &str) -> String {
    format!(
        "Hello, {}! You've been greeted from Rust!",
        name
    )
}


// ==================================================
// TAURI SARVAM CHAT COMMAND
// ==================================================

#[tauri::command]
async fn chat_with_sarvam(
    messages: Vec<ChatMessage>,
) -> Result<String, String> {

    let result = request_sarvam(messages).await?;

    Ok(result.content)
}


// ==================================================
// START TAURI
// ==================================================

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {

    tauri::Builder::default()

        .plugin(tauri_plugin_opener::init())

        .invoke_handler(
            tauri::generate_handler![
                greet,
                chat_with_sarvam
            ]
        )

        .run(tauri::generate_context!())

        .expect("error while running tauri application");
}