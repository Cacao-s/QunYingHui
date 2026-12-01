use serde::Serialize;

use crate::persona::Persona;

#[derive(Debug, Clone, Serialize)]
pub struct UserView {
    pub id: i64,
    pub name: String,
    pub has_password: bool,
    pub wins: i64,
    pub losses: i64,
    pub draws: i64,
}

#[derive(Debug, Clone)]
pub struct GameRow {
    pub id: i64,
    pub opponent_id: String,
    pub player_color: i8,
    pub moves: Vec<u16>,
    pub undo_count: i64,
    pub mood: i64,
    pub seat: Option<String>,
    pub handicap: Vec<usize>,
    pub ranked: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Tally {
    pub opponent_id: String,
    pub wins: i64,
    pub losses: i64,
    pub draws: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct GameRecord {
    pub id: i64,
    pub opponent_id: String,
    pub player_color: i8,
    pub result: String,
    pub reason: String,
    pub plies: usize,
    pub undo_count: i64,
    pub seat: Option<String>,
    pub ended_at: String,
    pub delta: Option<i32>,
    pub unranked: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MoveView {
    pub from: usize,
    pub to: usize,
    pub text: String,
    pub check: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AiInfo {
    pub book: bool,
    pub depth: i32,
    pub score: i32,
    pub nodes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct GameView {
    pub id: i64,
    pub opponent_id: String,
    pub player_color: i8,
    pub board: Vec<i8>,
    pub turn: i8,
    pub moves: Vec<MoveView>,
    pub legal: Vec<[usize; 2]>,
    pub check_square: Option<usize>,
    pub finished: bool,
    pub result: Option<String>,
    pub reason: Option<String>,
    pub ai_turn: bool,
    pub seat: Option<String>,
    pub handicap: Vec<usize>,
    pub ranked: bool,
    pub can_undo: bool,
    pub undo_count: i64,
    pub ai: Option<AiInfo>,
    pub line: Option<String>,
    pub checks: [u32; 2],
    pub scared: [u32; 2],
}

#[derive(Debug, Clone, Serialize)]
pub struct GameListItem {
    pub id: i64,
    pub opponent_id: String,
    pub seat: Option<String>,
    pub player_color: i8,
    pub result: Option<String>,
    pub reason: String,
    pub plies: usize,
    pub undo_count: i64,
    pub handicap: Vec<usize>,
    pub ranked: bool,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub delta: Option<i32>,
    pub unranked: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GameList {
    pub ongoing: Vec<GameListItem>,
    pub finished: Vec<GameListItem>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReplayView {
    pub id: i64,
    pub opponent_id: String,
    pub seat: Option<String>,
    pub handicap: Vec<usize>,
    pub player_color: i8,
    pub result: String,
    pub reason: String,
    pub ended_at: String,
    pub moves: Vec<MoveView>,
    pub boards: Vec<Vec<i8>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Bootstrap {
    pub users: Vec<UserView>,
    pub user: Option<UserView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Session {
    pub user: UserView,
    pub opponent_id: String,
    pub seat: Option<String>,
    pub opponents: Vec<Persona>,
    pub ongoing: Vec<String>,
    pub game: Option<GameView>,
    pub tallies: Vec<Tally>,
    pub recent: Vec<GameRecord>,
}
