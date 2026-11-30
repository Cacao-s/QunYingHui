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
    pub ended_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct MoveView {
    pub from: usize,
    pub to: usize,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AiInfo {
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
    pub ai: Option<AiInfo>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Bootstrap {
    pub users: Vec<UserView>,
    pub user: Option<UserView>,
    pub personas: &'static [Persona],
}

#[derive(Debug, Clone, Serialize)]
pub struct Session {
    pub user: UserView,
    pub game: Option<GameView>,
    pub tallies: Vec<Tally>,
    pub recent: Vec<GameRecord>,
}
