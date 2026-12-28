#[allow(dead_code)]
mod chat;
mod client;
pub mod composition;
mod credentials;
#[cfg(test)]
#[path = "../../../tests/evaluation/live.rs"]
mod evaluation;
#[allow(dead_code)]
pub mod insights;
mod prompt;
pub mod scan;
#[allow(dead_code)]
pub mod translation;
#[allow(dead_code)]
pub mod voice;

use crate::jobs::{BoxFuture, CredentialStore, JobError, JobErrorCode, Secret};
use tauri::{AppHandle, Manager, WebviewWindow};
use tokio::sync::Mutex;
use zeroize::Zeroizing;

static SETTINGS: Mutex<()> = Mutex::const_new(());
const BUSY: &str = "A connection change is in progress. Try again shortly.";

pub struct KeyringCredentialStore {
    service: String,
}

impl KeyringCredentialStore {
    pub fn new(service: String) -> Self {
        Self { service }
    }
}

impl CredentialStore for KeyringCredentialStore {
    fn load<'a>(&'a self) -> BoxFuture<'a, Result<Option<Secret>, JobError>> {
        let service = self.service.clone();
        Box::pin(async move {
            credentials::load(service)
                .await
                .map_err(|message| JobError::new(JobErrorCode::Keyring, message))
        })
    }

    fn save<'a>(&'a self, key: Secret) -> BoxFuture<'a, Result<(), JobError>> {
        let service = self.service.clone();
        Box::pin(async move {
            credentials::save(service, key)
                .await
                .map_err(|message| JobError::new(JobErrorCode::Keyring, message))
        })
    }

    fn delete<'a>(&'a self) -> BoxFuture<'a, Result<(), JobError>> {
        let service = self.service.clone();
        Box::pin(async move {
            credentials::delete(service)
                .await
                .map_err(|message| JobError::new(JobErrorCode::Keyring, message))
        })
    }
}

async fn saved_key(app: &AppHandle) -> Result<credentials::Secret, &'static str> {
    credentials::load(app.config().identifier.clone())
        .await?
        .ok_or("Connect Sarvam AI in Settings first.")
}

fn validate_key_input(input: &str) -> Result<credentials::Secret, &'static str> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Enter a Sarvam API subscription key.");
    }
    client::subscription(trimmed)?;
    Ok(Zeroizing::new(trimmed.to_owned()))
}

fn invalidate_grants(app: &AppHandle) {
    app.state::<crate::jobs::commands::Runtime>()
        .grants
        .invalidate_all();
}

#[tauri::command]
pub async fn sarvam_status(app: AppHandle) -> Result<bool, &'static str> {
    Ok(credentials::load(app.config().identifier.clone())
        .await?
        .is_some())
}

#[tauri::command]
pub async fn sarvam_connect(app: AppHandle, window: WebviewWindow) -> Result<bool, &'static str> {
    let _change = SETTINGS.try_lock().map_err(|_| BUSY)?;
    let Some(input) = prompt::request(window).await? else {
        return Ok(false);
    };
    let key = validate_key_input(input.as_str())?;
    drop(input);
    credentials::save(app.config().identifier.clone(), key).await?;
    invalidate_grants(&app);
    Ok(true)
}

#[tauri::command]
pub async fn sarvam_disconnect(app: AppHandle) -> Result<(), &'static str> {
    let _change = SETTINGS.try_lock().map_err(|_| BUSY)?;
    credentials::delete(app.config().identifier.clone()).await?;
    invalidate_grants(&app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_key_input_is_trimmed_and_validated_without_inference() {
        let key = validate_key_input("  marker-key  ").unwrap();
        assert_eq!(key.as_str(), "marker-key");
        for invalid in ["", "   ", "two words", "line\nbreak", "é"] {
            assert!(validate_key_input(invalid).is_err());
        }
    }
}
