mod ambient;
mod annotations;
mod jobs;
mod library;
mod sarvam;

use sarvam::voice;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(ambient::Ambient::default())
        .manage(voice::Session::default())
        .manage(jobs::commands::Runtime::default())
        .on_page_load(|window, _| {
            use tauri::Manager;
            window.state::<ambient::Ambient>().stop();
            window.state::<voice::Session>().cancel();
        })
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            ambient::ambient,
            library::list_documents,
            library::import_pdf,
            library::read_page,
            library::render_page,
            library::save_position,
            library::search_document,
            library::list_notes,
            library::save_note,
            library::delete_note,
            library::extract_page,
            sarvam::insights::memory_links,
            annotations::export_annotations,
            sarvam::sarvam_status,
            sarvam::sarvam_connect,
            sarvam::sarvam_test,
            sarvam::sarvam_disconnect,
            sarvam::sarvam_chat,
            sarvam::translation::translate,
            voice::start_voice,
            voice::control_voice,
            jobs::commands::preview_action,
            jobs::commands::start_job,
            jobs::commands::list_jobs,
            jobs::commands::cancel_job,
            jobs::commands::resume_job,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
