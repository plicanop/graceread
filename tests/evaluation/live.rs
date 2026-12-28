// This ignored test has its own entry point. It cannot accept arbitrary prompt or fixture data.
use super::{client, credentials};
use serde_json::{Value, json};

const MODEL: &str = "sarvam-105b-conversations";
const PROMPT: &str = "A report measured a delay of 12 ms. It suggests that changing the buffer might reduce the delay, but did not test this. Classify the delay and the suggested improvement in that order. Reply only with two comma-separated labels chosen from measured,hypothesis.";

#[test]
#[ignore = "one paid synthetic request, only via --live sarvam"]
fn synthetic_evidence() {
    assert_eq!(std::env::var("GRACEREAD_LIVE").as_deref(), Ok("sarvam"));
    let mut result = json!({"model":MODEL,"prompt_version":1,"requests":0,"status":"blocked","reason":"key_unavailable"});
    tauri::async_runtime::block_on(async {
        let Ok(Some(key)) = credentials::load("com.graceread.app".into()).await else {
            return;
        };
        result["requests"] = json!(1);
        result["status"] = json!("fail");
        result["reason"] = json!("provider_error");
        let body = json!({"model":MODEL,"messages":[{"role":"user","content":PROMPT}],"temperature":0,"max_tokens":64});
        let Ok(reply) = client::post("v2/chat/completions", &key, &body).await else {
            return;
        };
        let Ok(value) = reply.json::<Value>().await else {
            return;
        };
        result["reason"] = json!("unexpected_response");
        if let Some(answer) = value["choices"][0]["message"]["content"].as_str()
            && answer
                .split(',')
                .map(str::trim)
                .eq(["measured", "hypothesis"])
        {
            result["status"] = json!("pass");
            result["reason"] = Value::Null;
        }
    });
    std::fs::write("result.json", serde_json::to_vec(&result).unwrap()).unwrap();
}
