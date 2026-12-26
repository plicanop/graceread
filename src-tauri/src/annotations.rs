use std::fs::OpenOptions;
use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::Manager;

#[tauri::command]
pub fn export_annotations(
    app: tauri::AppHandle,
    data: serde_json::Value,
) -> Result<String, String> {
    let folder = app
        .path()
        .download_dir()
        .map_err(|_| "Downloads folder unavailable.")?;
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "Check your system clock.")?
        .as_millis();
    let name = format!("GraceRead-annotations-{timestamp}.json");
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(folder.join(&name))
        .map_err(|_| "Could not create a file in Downloads.")?;
    serde_json::to_writer_pretty(&mut file, &data)
        .and_then(|_| file.flush().map_err(serde_json::Error::io))
        .map_err(|_| "Could not finish writing the annotation file.")?;
    Ok(name)
}
