mod ambient;
mod annotations;
pub mod composition;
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
            window
                .state::<jobs::commands::Runtime>()
                .grants
                .invalidate_window(window.label());
        })
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::Destroyed) {
                use tauri::Manager;
                window
                    .state::<jobs::commands::Runtime>()
                    .grants
                    .invalidate_window(window.label());
            }
        })
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            ambient::ambient,
            library::list_documents,
            library::editions::list_editions,
            library::editions::get_edition,
            library::editions::get_edition_state,
            library::editions::save_edition_state,
            library::editions::get_composition_progress,
            library::import_pdf,
            library::read_page,
            library::render_page,
            library::render_plate_thumbnail,
            library::save_position,
            library::search_document,
            library::list_notes,
            library::save_note,
            library::delete_note,
            annotations::export_annotations,
            sarvam::sarvam_status,
            sarvam::sarvam_connect,
            sarvam::sarvam_disconnect,
            jobs::commands::preview_action,
            jobs::commands::start_job,
            jobs::commands::list_jobs,
            jobs::commands::cancel_job,
            jobs::commands::resume_job,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
