mod ai;
mod commands;
mod db;
mod engine;
mod game;
mod models;
mod persona;
mod ranking;
mod store;
#[cfg(all(test, not(windows)))]
mod stress;

use std::path::PathBuf;
use std::sync::Mutex;

use commands::AppState;
use engine::search::Searcher;
#[cfg(any(mobile, target_os = "macos"))]
use tauri::Manager;

#[cfg(all(desktop, not(target_os = "macos")))]
fn db_path(_app: &tauri::App) -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("qunyinghui.db")))
        .unwrap_or_else(|| PathBuf::from("qunyinghui.db"))
}

#[cfg(any(mobile, target_os = "macos"))]
fn db_path(app: &tauri::App) -> PathBuf {
    app.path()
        .app_data_dir()
        .map(|dir| dir.join("qunyinghui.db"))
        .unwrap_or_else(|_| PathBuf::from("qunyinghui.db"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let conn = db::open(&db_path(app))?;
            tauri::Manager::manage(
                app,
                AppState {
                    conn: Mutex::new(conn),
                    searcher: Mutex::new(Some(Searcher::for_play())),
                },
            );
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::log_front,
            commands::bootstrap,
            commands::create_user,
            commands::login,
            commands::logout,
            commands::session,
            commands::chronicle,
            commands::game_scores,
            commands::line_templates,
            commands::custom_quote,
            commands::reset_hero_ratings,
            commands::handicap_quote,
            commands::select_opponent,
            commands::select_seat,
            commands::game_list,
            commands::resume_game,
            commands::game_replay,
            commands::branch_from,
            commands::create_opponent,
            commands::delete_opponent,
            commands::start_game,
            commands::play_move,
            commands::ai_move,
            commands::seat_move,
            commands::undo_move,
            commands::resign,
        ])
        .run(tauri::generate_context!())
        .expect("群英會啟動失敗");
}
