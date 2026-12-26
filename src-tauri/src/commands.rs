use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rusqlite::Connection;
use tauri::State;

use crate::ai;
use crate::engine::board::{from_sq, mv, side_index, to_sq, Position, CANNON, KNIGHT, ROOK};
use crate::engine::notation;
use crate::engine::search::Searcher;
use crate::game;
use crate::models::{
    AiInfo, Bootstrap, GameList, GameRow, GameView, MoveView, ReplayView, Session, UserView,
};
use crate::persona::{self, CustomSpec, Event, Persona};
use crate::ranking::{self, ChronicleEntry, GameScore};
use crate::store::{self, Res};

const LOSING_AT: i32 = 300;

pub struct AppState {
    pub conn: Mutex<Connection>,
    pub searcher: Mutex<Option<Searcher>>,
}

fn conn<'a>(state: &'a State<AppState>) -> Res<MutexGuard<'a, Connection>> {
    state.conn.lock().map_err(|_| "資料庫忙碌中".to_string())
}

fn require_user(conn: &Connection) -> Res<UserView> {
    store::current_user(conn)?.ok_or_else(|| "請先選擇棋手".to_string())
}

fn current_seat(conn: &Connection, user_id: i64) -> Res<Option<String>> {
    Ok(store::current_seat(conn, user_id)?.filter(|id| opponent(conn, user_id, id).is_ok()))
}

fn current_opponent(conn: &Connection, user_id: i64, seat: Option<&str>) -> Res<String> {
    if let Some(id) = store::current_opponent(conn, user_id)? {
        if opponent(conn, user_id, &id).is_ok() {
            return Ok(id);
        }
    }
    if let Some(id) = store::latest_ongoing_opponent(conn, user_id, seat)? {
        if opponent(conn, user_id, &id).is_ok() {
            return Ok(id);
        }
    }
    Ok(persona::builtins()[0].id.clone())
}

fn current_row(conn: &Connection, user_id: i64) -> Res<Option<GameRow>> {
    if let Some(id) = store::current_game(conn, user_id)? {
        if let Some(row) = store::ongoing_by_id(conn, user_id, id)? {
            return Ok(Some(row));
        }
    }
    let seat = current_seat(conn, user_id)?;
    let current = current_opponent(conn, user_id, seat.as_deref())?;
    store::ongoing_game(conn, user_id, &current, seat.as_deref())
}

fn require_game(conn: &Connection, user_id: i64) -> Res<GameRow> {
    current_row(conn, user_id)?.ok_or_else(|| "目前沒有進行中的對局".to_string())
}

fn build_session(conn: &Connection, user: UserView) -> Res<Session> {
    let seat = current_seat(conn, user.id)?;
    let opponent_id = current_opponent(conn, user.id, seat.as_deref())?;
    let game = match current_row(conn, user.id)? {
        Some(row) => Some(game::view(&row, None, None)?),
        None => None,
    };
    let chronicle = ranking::compute(conn)?;
    let scores = chronicle.by_game();
    let mut recent = store::recent_games(conn, user.id, 30)?;
    for game in &mut recent {
        game.delta = scores.get(&game.id).copied();
        game.unranked = chronicle.unranked.get(&game.id).map(|r| r.to_string());
    }
    Ok(Session {
        opponents: opponents(conn, user.id)?,
        ongoing: store::ongoing_opponents(conn, user.id, seat.as_deref())?,
        seat,
        tallies: store::tallies(conn, user.id)?,
        recent,
        opponent_id,
        user,
        game,
    })
}

fn opponents(conn: &Connection, user_id: i64) -> Res<Vec<Persona>> {
    let mut list = persona::builtins();
    list.extend(
        store::list_custom(conn, user_id)?
            .iter()
            .map(persona::from_custom),
    );
    Ok(list)
}

fn opponent(conn: &Connection, user_id: i64, id: &str) -> Res<Persona> {
    if let Some(p) = persona::builtin_by_id(id) {
        return Ok(p);
    }
    let custom = persona::parse_custom_id(id).ok_or_else(|| "沒有這位對手".to_string())?;
    store::list_custom(conn, user_id)?
        .iter()
        .find(|s| s.id == custom)
        .map(persona::from_custom)
        .ok_or_else(|| "這位對手已被刪除".to_string())
}

fn roll() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let mut z = nanos.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn say(hero: &Persona, event: Event) -> Option<String> {
    hero.line(event, roll())
}

fn ending_line(hero: &Persona, view: &GameView) -> Option<String> {
    match view.result.as_deref() {
        Some("win") => say(hero, Event::Lose),
        Some("loss") => say(hero, Event::Win),
        _ => None,
    }
}

fn conclude(conn: &Connection, row: &GameRow, ai: Option<AiInfo>) -> Res<GameView> {
    let mut pos = game::replay(&row.handicap, &row.moves)?;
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
    Ok(Bootstrap {
        users: store::list_users(&conn)?,
        user: store::current_user(&conn)?,
    })
}

#[tauri::command]
pub fn create_user(
    state: State<AppState>,
    name: String,
    password: Option<String>,
) -> Res<UserView> {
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
    build_session(&conn, user)
}

#[derive(serde::Serialize)]
pub struct HandicapQuote {
    side: Option<i8>,
    rating: i32,
}

#[tauri::command]
pub fn handicap_quote(squares: Vec<usize>) -> Res<HandicapQuote> {
    let side = game::validate_handicap(&squares)?;
    Ok(HandicapQuote {
        side,
        rating: ranking::handicap_rating(&squares).round() as i32,
    })
}

#[tauri::command]
pub fn custom_quote(calc: u8, steady: u8) -> Res<i32> {
    if !(1..=5).contains(&calc) || !(1..=5).contains(&steady) {
        return Err("指標超出範圍".into());
    }
    let spec = CustomSpec {
        id: 0,
        name: String::new(),
        calc,
        blunder: 5 - steady,
        attack: 3,
        defense: 3,
        draw: 0,
        resign: 0,
        lines: Vec::new(),
    };
    Ok(ranking::hero_start(&persona::from_custom(&spec)) as i32)
}

#[tauri::command]
pub fn line_templates() -> Vec<Vec<&'static str>> {
    persona::LINE_TEMPLATES.iter().map(|t| t.to_vec()).collect()
}

#[tauri::command]
pub fn reset_hero_ratings(state: State<AppState>) -> Res<Vec<ChronicleEntry>> {
    let conn = conn(&state)?;
    store::add_rating_reset(&conn)?;
    Ok(ranking::compute(&conn)?.entries)
}

#[tauri::command]
pub fn chronicle(state: State<AppState>) -> Res<Vec<ChronicleEntry>> {
    Ok(ranking::compute(&*conn(&state)?)?.entries)
}

#[tauri::command]
pub fn game_scores(state: State<AppState>) -> Res<Vec<GameScore>> {
    Ok(ranking::compute(&*conn(&state)?)?.scores)
}

#[tauri::command]
pub fn select_opponent(state: State<AppState>, opponent_id: String) -> Res<Session> {
    let conn = conn(&state)?;
    let conn = store::begin(&conn)?;
    let user = require_user(&conn)?;
    opponent(&conn, user.id, &opponent_id)?;
    store::set_current_opponent(&conn, user.id, Some(&opponent_id))?;
    store::set_current_game(&conn, user.id, None)?;
    let session = build_session(&conn, user)?;
    store::commit(conn)?;
    Ok(session)
}

#[tauri::command]
pub fn select_seat(state: State<AppState>, seat: Option<String>) -> Res<Session> {
    let conn = conn(&state)?;
    let conn = store::begin(&conn)?;
    let user = require_user(&conn)?;
    if let Some(id) = seat.as_deref() {
        opponent(&conn, user.id, id)?;
    }
    store::set_current_seat(&conn, user.id, seat.as_deref())?;
    store::set_current_game(&conn, user.id, None)?;
    let session = build_session(&conn, user)?;
    store::commit(conn)?;
    Ok(session)
}

#[tauri::command]
pub fn game_list(state: State<AppState>) -> Res<GameList> {
    let conn = conn(&state)?;
    let user = require_user(&conn)?;
    let chronicle = ranking::compute(&conn)?;
    let scores = chronicle.by_game();
    let (mut ongoing, mut finished) = (Vec::new(), Vec::new());
    for mut game in store::user_games(&conn, user.id)? {
        if game.result.is_some() {
            game.delta = scores.get(&game.id).copied();
            game.unranked = chronicle.unranked.get(&game.id).map(|r| r.to_string());
            finished.push(game);
        } else {
            ongoing.push(game);
        }
    }
    Ok(GameList { ongoing, finished })
}

#[tauri::command]
pub fn resume_game(state: State<AppState>, game_id: i64) -> Res<Session> {
    let conn = conn(&state)?;
    let conn = store::begin(&conn)?;
    let user = require_user(&conn)?;
    let row = store::ongoing_by_id(&conn, user.id, game_id)?
        .ok_or_else(|| "這盤已經下完或不存在".to_string())?;
    opponent(&conn, user.id, &row.opponent_id)?;
    store::set_current_opponent(&conn, user.id, Some(&row.opponent_id))?;
    store::set_current_seat(&conn, user.id, row.seat.as_deref())?;
    store::set_current_game(&conn, user.id, Some(row.id))?;
    let session = build_session(&conn, user)?;
    store::commit(conn)?;
    Ok(session)
}

#[tauri::command]
pub fn game_replay(state: State<AppState>, game_id: i64) -> Res<ReplayView> {
    let conn = conn(&state)?;
    let user = require_user(&conn)?;
    let (row, result, reason, ended_at) =
        store::finished_game(&conn, user.id, game_id)?.ok_or_else(|| "找不到這盤棋".to_string())?;
    let mut pos = Position::start_without(&row.handicap);
    let mut moves = Vec::with_capacity(row.moves.len());
    let mut boards = vec![pos.sq.to_vec()];
    for &m in &row.moves {
        let text = notation::chinese(&pos, m);
        pos.make(m);
        moves.push(MoveView {
            from: from_sq(m),
            to: to_sq(m),
            text,
            check: pos.in_check(),
        });
        boards.push(pos.sq.to_vec());
    }
    Ok(ReplayView {
        id: row.id,
        opponent_id: row.opponent_id,
        seat: row.seat,
        handicap: row.handicap,
        player_color: row.player_color,
        result,
        reason,
        ended_at,
        moves,
        boards,
    })
}

#[tauri::command]
pub fn branch_from(state: State<AppState>, game_id: i64, ply: usize) -> Res<Session> {
    let conn = conn(&state)?;
    let conn = store::begin(&conn)?;
    let user = require_user(&conn)?;
    let (source, _, _, _) =
        store::finished_game(&conn, user.id, game_id)?.ok_or_else(|| "找不到這盤棋".to_string())?;
    opponent(&conn, user.id, &source.opponent_id)?;
    if ply > source.moves.len() {
        return Err("沒有這一步".into());
    }
    if let Some(id) = source.seat.as_deref() {
        opponent(&conn, user.id, id)?;
    }
    let seat = source.seat.as_deref();
    let moves = source.moves[..ply].to_vec();
    let id = store::create_game(
        &conn,
        user.id,
        &source.opponent_id,
        source.player_color,
        seat,
    )?;
    store::set_handicap(&conn, id, &source.handicap)?;
    store::save_moves(&conn, id, &moves)?;
    let hand: Vec<usize> = store::hand_plies(&conn, source.id)?
        .into_iter()
        .filter(|&p| p < ply)
        .collect();
    store::set_hand_plies(&conn, id, &hand)?;
    store::set_unranked(&conn, id)?;
    store::set_current_opponent(&conn, user.id, Some(&source.opponent_id))?;
    store::set_current_seat(&conn, user.id, seat)?;
    store::set_current_game(&conn, user.id, Some(id))?;
    let session = build_session(&conn, user)?;
    store::commit(conn)?;
    Ok(session)
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub fn create_opponent(
    state: State<AppState>,
    name: String,
    calc: u8,
    steady: u8,
    attack: u8,
    defense: u8,
    draw: i8,
    resign: u8,
    lines: Option<Vec<Option<String>>>,
) -> Res<Vec<Persona>> {
    let conn = conn(&state)?;
    let user = require_user(&conn)?;
    if !(1..=5).contains(&steady) || resign > persona::MAX_RESIGN_WITHIN {
        return Err("指標超出範圍".into());
    }
    let spec = CustomSpec {
        id: 0,
        name,
        calc,
        blunder: 5 - steady,
        attack,
        defense,
        draw,
        resign,
        lines: lines.unwrap_or_default(),
    };
    store::create_custom(&conn, user.id, &spec)?;
    opponents(&conn, user.id)
}

#[tauri::command]
pub fn delete_opponent(state: State<AppState>, opponent_id: String) -> Res<Vec<Persona>> {
    let conn = conn(&state)?;
    let conn = store::begin(&conn)?;
    let user = require_user(&conn)?;
    let id =
        persona::parse_custom_id(&opponent_id).ok_or_else(|| "內建人物不能刪除".to_string())?;
    store::delete_custom(&conn, user.id, id)?;
    store::delete_unfinished(&conn, user.id, &opponent_id)?;
    if store::current_opponent(&conn, user.id)?.as_deref() == Some(opponent_id.as_str()) {
        store::set_current_opponent(&conn, user.id, None)?;
    }
    if store::current_seat(&conn, user.id)?.as_deref() == Some(opponent_id.as_str()) {
        store::set_current_seat(&conn, user.id, None)?;
    }
    let left = opponents(&conn, user.id)?;
    store::commit(conn)?;
    Ok(left)
}

#[tauri::command]
pub fn start_game(
    state: State<AppState>,
    opponent_id: String,
    color: i8,
    handicap: Option<Vec<usize>>,
) -> Res<GameView> {
    let conn = conn(&state)?;
    let conn = store::begin(&conn)?;
    let user = require_user(&conn)?;
    let hero = opponent(&conn, user.id, &opponent_id)?;
    let handicap = handicap.unwrap_or_default();
    game::validate_handicap(&handicap)?;
    if color != 1 && color != -1 {
        return Err("請選紅方或黑方".into());
    }
    let seat = current_seat(&conn, user.id)?;
    if let Some(row) = store::ongoing_game(&conn, user.id, &opponent_id, seat.as_deref())? {
        if game::player_moves(&row) > 0 {
            return Err(format!(
                "征途未竟裡還有一盤跟{}下到一半，先回到那盤下完或認輸",
                hero.name
            ));
        }
        store::delete_game(&conn, row.id)?;
    }
    store::set_current_opponent(&conn, user.id, Some(&opponent_id))?;
    let id = store::create_game(&conn, user.id, &opponent_id, color, seat.as_deref())?;
    store::set_handicap(&conn, id, &handicap)?;
    store::set_current_game(&conn, user.id, Some(id))?;
    store::commit(conn)?;
    let row = GameRow {
        id,
        opponent_id,
        player_color: color,
        moves: Vec::new(),
        undo_count: 0,
        mood: 0,
        seat,
        handicap,
        ranked: true,
    };
    let mut view = game::view(&row, None, None)?;
    view.line = say(&hero, Event::Start);
    Ok(view)
}

#[tauri::command]
pub fn play_move(state: State<AppState>, from: usize, to: usize) -> Res<GameView> {
    let conn = conn(&state)?;
    let conn = store::begin(&conn)?;
    let user = require_user(&conn)?;
    let mut row = require_game(&conn, user.id)?;
    let mut pos = game::replay(&row.handicap, &row.moves)?;
    if pos.turn != row.player_color {
        return Err("還沒輪到我方".into());
    }
    if from >= 90 || to >= 90 {
        return Err("這步不合規則".into());
    }
    let m = mv(from, to);
    if !pos.legal_moves().contains(&m) {
        return Err("這步不合規則".into());
    }
    row.moves.push(m);
    if row.seat.is_some() {
        store::add_hand_ply(&conn, row.id, row.moves.len() - 1)?;
    }
    let mut view = conclude(&conn, &row, None)?;
    if view.finished {
        if let Ok(hero) = opponent(&conn, user.id, &row.opponent_id) {
            view.line = ending_line(&hero, &view);
        }
    }
    store::commit(conn)?;
    Ok(view)
}

#[tauri::command(async)]
pub fn ai_move(state: State<AppState>) -> Res<GameView> {
    ai_step(&state, false)
}

#[tauri::command(async)]
pub fn seat_move(state: State<AppState>) -> Res<GameView> {
    ai_step(&state, true)
}

fn ai_step(state: &State<AppState>, for_seat: bool) -> Res<GameView> {
    let started = Instant::now();
    let (snapshot, mut pos, hero, rival) = {
        let conn = conn(state)?;
        let user = require_user(&conn)?;
        let row = require_game(&conn, user.id)?;
        let pos = game::replay(&row.handicap, &row.moves)?;
        let rival = opponent(&conn, user.id, &row.opponent_id)?;
        let hero = if for_seat {
            let seat = row
                .seat
                .as_deref()
                .ok_or_else(|| "目前不是點將出陣".to_string())?;
            opponent(&conn, user.id, seat)?
        } else {
            rival.clone()
        };
        (row, pos, hero, rival)
    };
    let seat_turn = pos.turn == snapshot.player_color;
    if for_seat != seat_turn {
        return Err(if for_seat {
            "現在輪到對手"
        } else {
            "現在輪到我方"
        }
        .into());
    }
    let scared = hero.surrender_checks > 0
        && game::check_tally(&snapshot.handicap, &snapshot.moves)?.scared[side_index(pos.turn)]
            >= hero.surrender_checks as u32;
    let decision = if scared {
        ai::Decision {
            mv: 0,
            resign: true,
            info: AiInfo {
                book: false,
                depth: 0,
                score: 0,
                nodes: 0,
            },
        }
    } else {
        let idle = || state.searcher.lock().map_err(|_| "AI 忙碌中".to_string());
        let mut searcher = idle()?.take().unwrap_or_else(Searcher::for_play);
        let decision = ai::decide(&mut pos, &hero, &mut searcher, roll());
        *idle()? = Some(searcher);
        decision.ok_or_else(|| "AI 無棋可走".to_string())?
    };
    std::thread::sleep(Duration::from_millis(hero.pace_ms).saturating_sub(started.elapsed()));

    let conn = conn(state)?;
    let user = require_user(&conn)?;
    let mut row = store::ongoing_by_id(&conn, user.id, snapshot.id)?
        .ok_or_else(|| "對局已經變更".to_string())?;
    if row.moves != snapshot.moves {
        return Err("對局已經變更".into());
    }

    if decision.resign {
        let reason = format!("{}投降", hero.name);
        let result = if for_seat { "loss" } else { "win" };
        store::finish_game(&conn, row.id, &row.moves, result, &reason)?;
        let mut view = game::view(
            &row,
            Some((result, &reason)),
            (!scared).then_some(decision.info),
        )?;
        view.line = if for_seat {
            say(&rival, Event::Win)
        } else {
            say(&hero, Event::Resign)
        };
        return Ok(view);
    }

    let captured = pos.sq[to_sq(decision.mv)].abs();
    let info = decision.info.clone();
    row.moves.push(decision.mv);
    let mut view = conclude(&conn, &row, Some(decision.info))?;
    if for_seat {
        view.line = if view.finished {
            ending_line(&rival, &view)
        } else {
            None
        };
        return Ok(view);
    }
    if !view.finished {
        if let Some(given_up) = seat_gives_up(&conn, user.id, &row, &hero)? {
            return Ok(given_up);
        }
    }
    view.line = if view.finished {
        ending_line(&hero, &view)
    } else if view.check_square.is_some() {
        say(&hero, Event::Check)
    } else if matches!(captured, ROOK | KNIGHT | CANNON) {
        say(&hero, Event::Capture)
    } else if !info.book && info.score < -LOSING_AT && row.mood == 0 {
        store::set_mood(&conn, row.id, 1)?;
        say(&hero, Event::Losing)
    } else {
        None
    };
    Ok(view)
}

fn seat_gives_up(
    conn: &Connection,
    user_id: i64,
    row: &GameRow,
    rival: &Persona,
) -> Res<Option<GameView>> {
    let Some(seat) = row.seat.as_deref() else {
        return Ok(None);
    };
    let hero = opponent(conn, user_id, seat)?;
    if hero.surrender_checks == 0 {
        return Ok(None);
    }
    let scared = game::check_tally(&row.handicap, &row.moves)?.scared[side_index(row.player_color)];
    if scared < hero.surrender_checks as u32 {
        return Ok(None);
    }
    let reason = format!("{}投降", hero.name);
    store::finish_game(conn, row.id, &row.moves, "loss", &reason)?;
    let mut view = game::view(row, Some(("loss", &reason)), None)?;
    view.line = say(rival, Event::Win);
    Ok(Some(view))
}

#[tauri::command]
pub fn undo_move(state: State<AppState>) -> Res<GameView> {
    let conn = conn(&state)?;
    let conn = store::begin(&conn)?;
    let user = require_user(&conn)?;
    let mut row = require_game(&conn, user.id)?;
    if !game::can_undo(&row) {
        return Err("現在不能悔棋".into());
    }
    row.moves.truncate(row.moves.len() - 2);
    store::undo_moves(&conn, row.id, &row.moves)?;
    store::commit(conn)?;
    row.undo_count += 1;
    game::view(&row, None, None)
}

#[tauri::command]
pub fn resign(state: State<AppState>) -> Res<GameView> {
    let conn = conn(&state)?;
    let user = require_user(&conn)?;
    let row = require_game(&conn, user.id)?;
    store::finish_game(&conn, row.id, &row.moves, "loss", "認輸")?;
    let mut view = game::view(&row, Some(("loss", "認輸")), None)?;
    if let Ok(hero) = opponent(&conn, user.id, &row.opponent_id) {
        view.line = say(&hero, Event::Win);
    }
    Ok(view)
}
