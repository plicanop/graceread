mod ambient;
mod annotations;
mod sarvam;

use sarvam::voice;

#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(ambient::Ambient::default())
        .manage(voice::Session::default())
        .on_page_load(|window, _| {
            use tauri::Manager;
            window.state::<ambient::Ambient>().stop();
            window.state::<voice::Session>().cancel();
        })
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            ambient::ambient,
            sarvam::scan::scan_page,
            sarvam::insights::reading_hint,
            sarvam::insights::memory_links,
            greet,
            annotations::export_annotations,
            sarvam::sarvam_status,
            sarvam::sarvam_connect,
            sarvam::sarvam_test,
            sarvam::sarvam_disconnect,
            sarvam::sarvam_chat,
            sarvam::translation::translate,
            voice::start_voice,
            voice::control_voice,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
