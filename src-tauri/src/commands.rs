use std::sync::{Mutex, MutexGuard};

use rusqlite::Connection;
use tauri::State;

use crate::engine::board::mv;
use crate::engine::search::Searcher;
use crate::game;
use crate::models::{AiInfo, Bootstrap, GameRow, GameView, Session, UserView};
use crate::persona::{self, PERSONAS};
use crate::store::{self, Res};

pub struct AppState {
    pub conn: Mutex<Connection>,
    pub searcher: Mutex<Searcher>,
}

fn conn<'a>(state: &'a State<AppState>) -> Res<MutexGuard<'a, Connection>> {
    state.conn.lock().map_err(|_| "資料庫忙碌中".to_string())
}

fn require_user(conn: &Connection) -> Res<UserView> {
    store::current_user(conn)?.ok_or_else(|| "請先選擇棋手".to_string())
}

fn require_game(conn: &Connection, user_id: i64) -> Res<GameRow> {
    store::ongoing_game(conn, user_id)?.ok_or_else(|| "目前沒有進行中的對局".to_string())
}

fn conclude(conn: &Connection, row: &GameRow, ai: Option<AiInfo>) -> Res<GameView> {
    let mut pos = game::replay(&row.moves)?;
    match game::ending(&mut pos) {
        Some(end) => {
            let result = game::result_for(row.player_color, end.winner);
            store::finish_game(conn, row.id, &row.moves, result, end.reason)?;
            game::view(row, Some((result, end.reason)), ai)
        }
        None => {
            store::save_moves(conn, row.id, &row.moves)?;
            game::view(row, None, ai)
        }
    }
}

#[tauri::command]
pub fn log_front(level: String, message: String) {
    eprintln!("[front:{level}] {message}");
}

#[tauri::command]
pub fn bootstrap(state: State<AppState>) -> Res<Bootstrap> {
    let conn = conn(&state)?;
    Ok(Bootstrap { users: store::list_users(&conn)?, user: store::current_user(&conn)?, personas: PERSONAS })
}

#[tauri::command]
pub fn create_user(state: State<AppState>, name: String, password: Option<String>) -> Res<UserView> {
    let conn = conn(&state)?;
    let id = store::create_user(&conn, &name, password.as_deref())?;
    store::set_current_user(&conn, id)?;
    store::get_user(&conn, id)?.ok_or_else(|| "建立棋手失敗".to_string())
}

#[tauri::command]
pub fn login(state: State<AppState>, user_id: i64, password: Option<String>) -> Res<UserView> {
    let conn = conn(&state)?;
    if !store::verify_password(&conn, user_id, password.as_deref())? {
        return Err("密碼不對".into());
    }
    store::set_current_user(&conn, user_id)?;
    store::get_user(&conn, user_id)?.ok_or_else(|| "找不到這位棋手".to_string())
}

#[tauri::command]
pub fn logout(state: State<AppState>) -> Res<()> {
    store::clear_current_user(&*conn(&state)?)
}

#[tauri::command]
pub fn session(state: State<AppState>) -> Res<Session> {
    let conn = conn(&state)?;
    let user = require_user(&conn)?;
    let game = match store::ongoing_game(&conn, user.id)? {
        Some(row) => Some(game::view(&row, None, None)?),
        None => None,
    };
    Ok(Session {
        tallies: store::tallies(&conn, user.id)?,
        recent: store::recent_games(&conn, user.id, 10)?,
        user,
        game,
    })
}

#[tauri::command]
pub fn start_game(state: State<AppState>, opponent_id: String, color: i8) -> Res<GameView> {
    let conn = conn(&state)?;
    let user = require_user(&conn)?;
    if persona::find(&opponent_id).is_none() {
        return Err("沒有這位對手".into());
    }
    if color != 1 && color != -1 {
        return Err("請選紅方或黑方".into());
    }
    if let Some(row) = store::ongoing_game(&conn, user.id)? {
        if game::player_moves(&row) > 0 {
            return Err("這盤還沒下完，要先認輸才能開新局".into());
        }
        store::delete_game(&conn, row.id)?;
    }
    let id = store::create_game(&conn, user.id, &opponent_id, color)?;
    let row = GameRow { id, opponent_id, player_color: color, moves: Vec::new() };
    game::view(&row, None, None)
}

#[tauri::command]
pub fn play_move(state: State<AppState>, from: usize, to: usize) -> Res<GameView> {
    let conn = conn(&state)?;
    let user = require_user(&conn)?;
    let mut row = require_game(&conn, user.id)?;
    let mut pos = game::replay(&row.moves)?;
    if pos.turn != row.player_color {
        return Err("還沒輪到你".into());
    }
    if from >= 90 || to >= 90 {
        return Err("這步不合規則".into());
    }
    let m = mv(from, to);
    if !pos.legal_moves().contains(&m) {
        return Err("這步不合規則".into());
    }
    row.moves.push(m);
    conclude(&conn, &row, None)
}

#[tauri::command(async)]
pub fn ai_move(state: State<AppState>) -> Res<GameView> {
    let (snapshot, mut pos) = {
        let conn = conn(&state)?;
        let user = require_user(&conn)?;
        let row = require_game(&conn, user.id)?;
        let pos = game::replay(&row.moves)?;
        (row, pos)
    };
    if pos.turn == snapshot.player_color {
        return Err("現在輪到你下".into());
    }
    let hero = persona::find(&snapshot.opponent_id).ok_or_else(|| "沒有這位對手".to_string())?;
    let result = {
        let mut searcher = state.searcher.lock().map_err(|_| "AI 忙碌中".to_string())?;
        searcher.think(&mut pos, hero.style(), hero.think_time(), 64)
    };
    let m = result.mv.ok_or_else(|| "AI 無棋可走".to_string())?;

    let conn = conn(&state)?;
    let user = require_user(&conn)?;
    let mut row = require_game(&conn, user.id)?;
    if row.id != snapshot.id || row.moves != snapshot.moves {
        return Err("對局已經變更".into());
    }
    row.moves.push(m);
    conclude(&conn, &row, Some(AiInfo { depth: result.depth, score: result.score, nodes: result.nodes }))
}

#[tauri::command]
pub fn resign(state: State<AppState>) -> Res<GameView> {
    let conn = conn(&state)?;
    let user = require_user(&conn)?;
    let row = require_game(&conn, user.id)?;
    store::finish_game(&conn, row.id, &row.moves, "loss", "認輸")?;
    game::view(&row, Some(("loss", "認輸")), None)
}
