mod chat;
mod client;
mod credentials;
#[cfg(test)]
#[path = "../../../tests/evaluation/live.rs"]
mod evaluation;
pub mod insights;
mod prompt;
pub mod scan;
pub mod translation;
pub mod voice;

use crate::jobs::{BoxFuture, CredentialStore, JobError, JobErrorCode, Secret};
use tauri::{AppHandle, WebviewWindow};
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
    let key = Zeroizing::new(input.trim().to_owned());
    drop(input);
    chat::validate(&key).await?;
    credentials::save(app.config().identifier.clone(), key).await?;
    Ok(true)
}

#[tauri::command]
pub async fn sarvam_test(app: AppHandle) -> Result<(), &'static str> {
    let _check = SETTINGS.try_lock().map_err(|_| BUSY)?;
    chat::validate(&saved_key(&app).await?).await
}

#[tauri::command]
pub async fn sarvam_disconnect(app: AppHandle) -> Result<(), &'static str> {
    let _change = SETTINGS.try_lock().map_err(|_| BUSY)?;
    credentials::delete(app.config().identifier.clone()).await
}

#[tauri::command]
pub async fn sarvam_chat(
    app: AppHandle,
    request: chat::ChatRequest,
) -> Result<String, &'static str> {
    let key = saved_key(&app).await?;
    chat::reply(&key, request).await
}
