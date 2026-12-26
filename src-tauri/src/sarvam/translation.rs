use super::{client, saved_key};
use serde_json::{Value, json};

fn supported(code: &str, extended: bool) -> bool {
    matches!(
        code,
        "en-IN"
            | "hi-IN"
            | "bn-IN"
            | "gu-IN"
            | "kn-IN"
            | "ml-IN"
            | "mr-IN"
            | "od-IN"
            | "pa-IN"
            | "ta-IN"
            | "te-IN"
    ) || extended
        && matches!(
            code,
            "as-IN"
                | "brx-IN"
                | "doi-IN"
                | "kok-IN"
                | "ks-IN"
                | "mai-IN"
                | "mni-IN"
                | "ne-IN"
                | "sa-IN"
                | "sat-IN"
                | "sd-IN"
                | "ur-IN"
        )
}

fn parameters(model: &str, source: &str, target: &str, mixed: bool) -> Result<Value, &'static str> {
    let wide = match model {
        "mayura:v1" => false,
        "sarvam-translate:v1" => true,
        _ => return Err("Choose a translation model."),
    };
    if source == target
        || !supported(target, wide)
        || !(supported(source, wide) || !wide && source == "auto")
        || mixed && (wide || target == "en-IN")
    {
        return Err("Choose compatible languages and a supported translation style.");
    }
    let mut body = json!({"model":model,"source_language_code":source,"target_language_code":target,
        "mode": if mixed { "code-mixed" } else { "formal" }});
    if mixed {
        body["output_script"] = json!("roman");
    }
    Ok(body)
}

#[tauri::command]
pub async fn translate(
    app: tauri::AppHandle,
    model: String,
    source: String,
    target: String,
    mixed: bool,
    text: String,
) -> Result<String, &'static str> {
    let mut body = parameters(&model, &source, &target, mixed)?;
    let limit = if model == "mayura:v1" { 1000 } else { 2000 };
    if text.trim().is_empty() || text.chars().count() > limit {
        return Err("Choose a shorter passage to translate.");
    }
    body["input"] = Value::String(text);
    let key = saved_key(&app).await?;
    let result: Value = client::post("translate", &key, &body)
        .await?
        .json()
        .await
        .map_err(|_| "Could not read the translation.")?;
    result["translated_text"]
        .as_str()
        .filter(|text| !text.trim().is_empty() && !text.contains(key.as_str()))
        .map(str::to_owned)
        .ok_or("Sarvam returned no translation. Check the original language.")
}

#[test]
fn restrict_translation_options() {
    assert!(parameters("mayura:v1", "auto", "hi-IN", true).is_ok());
    assert!(parameters("mayura:v1", "auto", "ur-IN", false).is_err());
    assert!(parameters("sarvam-translate:v1", "auto", "ur-IN", false).is_err());
    assert!(parameters("sarvam-translate:v1", "en-IN", "ur-IN", true).is_err());
    assert!(parameters("sarvam-translate:v1", "en-IN", "ur-IN", false).is_ok());
}
