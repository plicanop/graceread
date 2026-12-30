mod ambient;
mod annotations;
pub mod composition;
pub mod critique;
mod critique_commands;
mod ipc;
mod jobs;
pub mod kept;
mod kept_commands;
mod library;
mod sarvam;
mod update_check;
pub mod voice;
mod voice_commands;

use sarvam::voice as sarvam_voice;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(ambient::Ambient::default())
        .manage(sarvam_voice::Session::default())
        .manage(voice_commands::VoiceRuntime::default())
        .manage(jobs::commands::Runtime::default())
        .on_page_load(|window, _| {
            use tauri::Manager;
            window.state::<ambient::Ambient>().stop();
            window.state::<sarvam_voice::Session>().cancel();
            window.state::<voice_commands::VoiceRuntime>().cancel();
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
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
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
            kept_commands::kept_list_items,
            kept_commands::kept_preview_diff,
            kept_commands::kept_commit_card,
            kept_commands::kept_load_scene,
            kept_commands::kept_save_scene,
            voice_commands::voice_get_state,
            voice_commands::voice_start_narration,
            voice_commands::voice_barge_in,
            voice_commands::voice_set_amplitude,
            voice_commands::voice_stop,
            voice_commands::voice_synthesize_beat,
            update_check::check_for_updates,
            critique_commands::critique_compare_sketch,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
