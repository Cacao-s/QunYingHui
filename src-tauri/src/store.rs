use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use chrono::Local;
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};

use crate::models::{GameListItem, GameRecord, GameRow, Tally, UserView};
use crate::persona::{self, CustomSpec};

pub type Res<T> = Result<T, String>;

const LAST_USER_KEY: &str = "last_user_id";

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub fn begin(conn: &Connection) -> Res<Transaction<'_>> {
    Transaction::new_unchecked(conn, TransactionBehavior::Immediate).map_err(err)
}

pub fn commit(tx: Transaction) -> Res<()> {
    tx.commit().map_err(err)
}

fn now() -> String {
    Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

pub fn encode_moves(moves: &[u16]) -> String {
    moves
        .iter()
        .map(|m| m.to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

fn decode_moves(raw: &str) -> Vec<u16> {
    raw.split_ascii_whitespace()
        .filter_map(|m| m.parse().ok())
        .collect()
}

const USER_SELECT: &str = "SELECT u.id, u.name, u.password_hash IS NOT NULL,
        COALESCE(SUM(g.result = 'win'), 0), COALESCE(SUM(g.result = 'loss'), 0), COALESCE(SUM(g.result = 'draw'), 0)
    FROM users u LEFT JOIN games g ON g.user_id = u.id AND g.seat IS NULL";

fn map_user(row: &rusqlite::Row) -> rusqlite::Result<UserView> {
    Ok(UserView {
        id: row.get(0)?,
        name: row.get(1)?,
        has_password: row.get(2)?,
        wins: row.get(3)?,
        losses: row.get(4)?,
        draws: row.get(5)?,
    })
}

pub fn list_users(conn: &Connection) -> Res<Vec<UserView>> {
    let sql = format!(
        "{USER_SELECT} GROUP BY u.id ORDER BY u.last_login_at IS NULL, u.last_login_at DESC, u.id"
    );
    let mut stmt = conn.prepare(&sql).map_err(err)?;
    let rows = stmt.query_map([], map_user).map_err(err)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(err)
}

pub fn get_user(conn: &Connection, id: i64) -> Res<Option<UserView>> {
    let sql = format!("{USER_SELECT} WHERE u.id = ?1 GROUP BY u.id");
    conn.query_row(&sql, [id], map_user).optional().map_err(err)
}

pub fn create_user(conn: &Connection, name: &str, password: Option<&str>) -> Res<i64> {
    let name = name.trim();
    if name.is_empty() {
        return Err("請輸入名號".into());
    }
    if name.chars().count() > 20 {
        return Err("名號最多 20 個字".into());
    }
    let taken: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM users WHERE name = ?1)",
            [name],
            |r| r.get(0),
        )
        .map_err(err)?;
    if taken {
        return Err("這個名號已經有人用了".into());
    }
    let hash = match password.filter(|p| !p.is_empty()) {
        Some(p) => Some(hash_password(p)?),
        None => None,
    };
    conn.execute(
        "INSERT INTO users (name, password_hash, created_at) VALUES (?1, ?2, ?3)",
        params![name, hash, now()],
    )
    .map_err(err)?;
    Ok(conn.last_insert_rowid())
}

fn hash_password(password: &str) -> Res<String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(err)
}

pub fn verify_password(conn: &Connection, id: i64, password: Option<&str>) -> Res<bool> {
    let stored: Option<Option<String>> = conn
        .query_row("SELECT password_hash FROM users WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .optional()
        .map_err(err)?;
    let Some(stored) = stored else {
        return Err("找不到這位棋手".into());
    };
    let Some(stored) = stored else {
        return Ok(true);
    };
    let Some(password) = password else {
        return Ok(false);
    };
    let parsed = PasswordHash::new(&stored).map_err(err)?;
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok())
}

pub fn set_current_user(conn: &Connection, id: i64) -> Res<()> {
    conn.execute(
        "INSERT INTO app_settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![LAST_USER_KEY, id.to_string()],
    )
    .map_err(err)?;
    conn.execute(
        "UPDATE users SET last_login_at = ?1 WHERE id = ?2",
        params![now(), id],
    )
    .map_err(err)?;
    Ok(())
}

pub fn clear_current_user(conn: &Connection) -> Res<()> {
    conn.execute("DELETE FROM app_settings WHERE key = ?1", [LAST_USER_KEY])
        .map_err(err)?;
    Ok(())
}

pub fn current_user(conn: &Connection) -> Res<Option<UserView>> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT value FROM app_settings WHERE key = ?1",
            [LAST_USER_KEY],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    match raw.and_then(|v| v.parse::<i64>().ok()) {
        Some(id) => get_user(conn, id),
        None => Ok(None),
    }
}

const GAME_SELECT: &str = "SELECT id, opponent_id, player_color, moves, undo_count, mood, seat, handicap, ranked FROM games";

fn map_game(r: &rusqlite::Row) -> rusqlite::Result<GameRow> {
    Ok(GameRow {
        id: r.get(0)?,
        opponent_id: r.get(1)?,
        player_color: r.get(2)?,
        moves: decode_moves(&r.get::<_, String>(3)?),
        undo_count: r.get(4)?,
        mood: r.get(5)?,
        seat: r.get(6)?,
        handicap: decode_squares(&r.get::<_, String>(7)?),
        ranked: r.get(8)?,
    })
}

pub fn ongoing_game(
    conn: &Connection,
    user_id: i64,
    opponent_id: &str,
    seat: Option<&str>,
) -> Res<Option<GameRow>> {
    let sql = format!(
        "{GAME_SELECT} WHERE user_id = ?1 AND opponent_id = ?2 AND seat IS ?3 AND ranked = 1 AND result IS NULL ORDER BY id DESC LIMIT 1"
    );
    conn.query_row(&sql, params![user_id, opponent_id, seat], map_game)
        .optional()
        .map_err(err)
}

pub fn ongoing_by_id(conn: &Connection, user_id: i64, id: i64) -> Res<Option<GameRow>> {
    let sql = format!("{GAME_SELECT} WHERE user_id = ?1 AND id = ?2 AND result IS NULL");
    conn.query_row(&sql, params![user_id, id], map_game)
        .optional()
        .map_err(err)
}

pub fn ongoing_opponents(conn: &Connection, user_id: i64, seat: Option<&str>) -> Res<Vec<String>> {
    let mut stmt = conn
        .prepare("SELECT DISTINCT opponent_id FROM games WHERE user_id = ?1 AND seat IS ?2 AND ranked = 1 AND result IS NULL AND moves <> ''")
        .map_err(err)?;
    let rows = stmt
        .query_map(params![user_id, seat], |r| r.get(0))
        .map_err(err)?;
    rows.collect::<rusqlite::Result<Vec<String>>>().map_err(err)
}

pub fn finished_game(
    conn: &Connection,
    user_id: i64,
    id: i64,
) -> Res<Option<(GameRow, String, String, String)>> {
    let sql = "SELECT id, opponent_id, player_color, moves, undo_count, mood, seat, handicap, ranked, result, COALESCE(reason, ''), COALESCE(ended_at, '')
               FROM games WHERE user_id = ?1 AND id = ?2 AND result IS NOT NULL";
    conn.query_row(sql, params![user_id, id], |r| {
        Ok((map_game(r)?, r.get(9)?, r.get(10)?, r.get(11)?))
    })
    .optional()
    .map_err(err)
}

pub fn latest_ongoing_opponent(
    conn: &Connection,
    user_id: i64,
    seat: Option<&str>,
) -> Res<Option<String>> {
    conn.query_row(
        "SELECT opponent_id FROM games WHERE user_id = ?1 AND seat IS ?2 AND ranked = 1 AND result IS NULL ORDER BY id DESC LIMIT 1",
        params![user_id, seat],
        |r| r.get(0),
    )
    .optional()
    .map_err(err)
}

pub fn current_opponent(conn: &Connection, user_id: i64) -> Res<Option<String>> {
    conn.query_row(
        "SELECT current_opponent FROM users WHERE id = ?1",
        [user_id],
        |r| r.get(0),
    )
    .optional()
    .map(Option::flatten)
    .map_err(err)
}

pub fn set_current_opponent(conn: &Connection, user_id: i64, opponent_id: Option<&str>) -> Res<()> {
    conn.execute(
        "UPDATE users SET current_opponent = ?1 WHERE id = ?2",
        params![opponent_id, user_id],
    )
    .map_err(err)?;
    Ok(())
}

pub fn current_game(conn: &Connection, user_id: i64) -> Res<Option<i64>> {
    conn.query_row(
        "SELECT current_game FROM users WHERE id = ?1",
        [user_id],
        |r| r.get(0),
    )
    .optional()
    .map(Option::flatten)
    .map_err(err)
}

pub fn set_current_game(conn: &Connection, user_id: i64, game_id: Option<i64>) -> Res<()> {
    conn.execute(
        "UPDATE users SET current_game = ?1 WHERE id = ?2",
        params![game_id, user_id],
    )
    .map_err(err)?;
    Ok(())
}

pub fn current_seat(conn: &Connection, user_id: i64) -> Res<Option<String>> {
    conn.query_row(
        "SELECT current_seat FROM users WHERE id = ?1",
        [user_id],
        |r| r.get(0),
    )
    .optional()
    .map(Option::flatten)
    .map_err(err)
}

pub fn set_current_seat(conn: &Connection, user_id: i64, seat: Option<&str>) -> Res<()> {
    conn.execute(
        "UPDATE users SET current_seat = ?1 WHERE id = ?2",
        params![seat, user_id],
    )
    .map_err(err)?;
    Ok(())
}

pub fn delete_unfinished(conn: &Connection, user_id: i64, opponent_id: &str) -> Res<()> {
    conn.execute(
        "DELETE FROM games WHERE user_id = ?1 AND (opponent_id = ?2 OR seat = ?2) AND result IS NULL",
        params![user_id, opponent_id],
    )
    .map_err(err)?;
    Ok(())
}

pub fn encode_squares(squares: &[usize]) -> String {
    squares
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

fn decode_squares(raw: &str) -> Vec<usize> {
    raw.split_whitespace()
        .filter_map(|s| s.parse().ok())
        .collect()
}

pub fn add_rating_reset(conn: &Connection) -> Res<()> {
    conn.execute("INSERT INTO rating_resets (at) VALUES (?1)", [now()])
        .map_err(err)?;
    Ok(())
}

pub fn rating_resets(conn: &Connection) -> Res<Vec<String>> {
    let mut stmt = conn
        .prepare("SELECT at FROM rating_resets ORDER BY at, id")
        .map_err(err)?;
    let rows = stmt.query_map([], |r| r.get(0)).map_err(err)?;
    rows.collect::<rusqlite::Result<Vec<String>>>().map_err(err)
}

pub fn user_games(conn: &Connection, user_id: i64) -> Res<Vec<GameListItem>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, opponent_id, seat, player_color, result, COALESCE(reason, ''), moves, undo_count, handicap, started_at, ended_at, ranked
             FROM games WHERE user_id = ?1 ORDER BY result IS NOT NULL, COALESCE(ended_at, started_at) DESC, id DESC",
        )
        .map_err(err)?;
    let rows = stmt
        .query_map([user_id], |r| {
            Ok(GameListItem {
                id: r.get(0)?,
                opponent_id: r.get(1)?,
                seat: r.get(2)?,
                player_color: r.get(3)?,
                result: r.get(4)?,
                reason: r.get(5)?,
                plies: decode_moves(&r.get::<_, String>(6)?).len(),
                undo_count: r.get(7)?,
                handicap: decode_squares(&r.get::<_, String>(8)?),
                ranked: r.get(11)?,
                started_at: r.get(9)?,
                ended_at: r.get(10)?,
                delta: None,
                unranked: None,
            })
        })
        .map_err(err)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(err)
}

pub fn set_unranked(conn: &Connection, id: i64) -> Res<()> {
    conn.execute("UPDATE games SET ranked = 0 WHERE id = ?1", [id])
        .map_err(err)?;
    Ok(())
}

pub fn set_handicap(conn: &Connection, id: i64, squares: &[usize]) -> Res<()> {
    conn.execute(
        "UPDATE games SET handicap = ?1 WHERE id = ?2",
        params![encode_squares(squares), id],
    )
    .map_err(err)?;
    Ok(())
}

pub fn create_game(
    conn: &Connection,
    user_id: i64,
    opponent_id: &str,
    player_color: i8,
    seat: Option<&str>,
) -> Res<i64> {
    conn.execute(
        "INSERT INTO games (user_id, opponent_id, player_color, seat, started_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![user_id, opponent_id, player_color, seat, now()],
    )
    .map_err(err)?;
    Ok(conn.last_insert_rowid())
}

pub fn delete_game(conn: &Connection, id: i64) -> Res<()> {
    conn.execute("DELETE FROM games WHERE id = ?1", [id])
        .map_err(err)?;
    Ok(())
}

pub fn save_moves(conn: &Connection, id: i64, moves: &[u16]) -> Res<()> {
    conn.execute(
        "UPDATE games SET moves = ?1 WHERE id = ?2",
        params![encode_moves(moves), id],
    )
    .map_err(err)?;
    Ok(())
}

pub fn set_mood(conn: &Connection, id: i64, mood: i64) -> Res<()> {
    conn.execute(
        "UPDATE games SET mood = ?1 WHERE id = ?2",
        params![mood, id],
    )
    .map_err(err)?;
    Ok(())
}

pub fn list_custom(conn: &Connection, user_id: i64) -> Res<Vec<CustomSpec>> {
    let mut stmt = conn
        .prepare("SELECT id, name, calc, blunder, attack, defense, draw, resign, lines FROM custom_opponents WHERE user_id = ?1 ORDER BY id")
        .map_err(err)?;
    let rows = stmt
        .query_map([user_id], |r| {
            Ok(CustomSpec {
                id: r.get(0)?,
                name: r.get(1)?,
                calc: r.get(2)?,
                blunder: r.get(3)?,
                attack: r.get(4)?,
                defense: r.get(5)?,
                draw: r.get(6)?,
                resign: r.get(7)?,
                lines: decode_lines(&r.get::<_, String>(8)?),
            })
        })
        .map_err(err)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(err)
}

pub fn list_all_custom(conn: &Connection) -> Res<Vec<CustomSpec>> {
    let mut stmt = conn
        .prepare("SELECT id, name, calc, blunder, attack, defense, draw, resign, lines FROM custom_opponents ORDER BY id")
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(CustomSpec {
                id: r.get(0)?,
                name: r.get(1)?,
                calc: r.get(2)?,
                blunder: r.get(3)?,
                attack: r.get(4)?,
                defense: r.get(5)?,
                draw: r.get(6)?,
                resign: r.get(7)?,
                lines: decode_lines(&r.get::<_, String>(8)?),
            })
        })
        .map_err(err)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(err)
}

pub struct FinishedGame {
    pub id: i64,
    pub user_id: i64,
    pub opponent_id: String,
    pub seat: Option<String>,
    pub player_color: i8,
    pub result: String,
    pub reason: String,
    pub moves: Vec<u16>,
    pub undo_count: i64,
    pub handicap: Vec<usize>,
    pub ranked: bool,
    pub ended_at: String,
    pub hand_plies: Vec<usize>,
}

pub fn finished_all(conn: &Connection) -> Res<Vec<FinishedGame>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, user_id, opponent_id, seat, player_color, result, COALESCE(reason, ''), moves, undo_count, handicap, ranked, COALESCE(ended_at, ''), hand_plies
             FROM games WHERE result IS NOT NULL ORDER BY ended_at, id",
        )
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(FinishedGame {
                id: r.get(0)?,
                user_id: r.get(1)?,
                opponent_id: r.get(2)?,
                seat: r.get(3)?,
                player_color: r.get(4)?,
                result: r.get(5)?,
                reason: r.get(6)?,
                moves: decode_moves(&r.get::<_, String>(7)?),
                undo_count: r.get(8)?,
                handicap: decode_squares(&r.get::<_, String>(9)?),
                ranked: r.get(10)?,
                ended_at: r.get(11)?,
                hand_plies: decode_plies(&r.get::<_, String>(12)?),
            })
        })
        .map_err(err)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(err)
}

fn decode_lines(raw: &str) -> Vec<Option<String>> {
    serde_json::from_str(raw).unwrap_or_default()
}

fn encode_lines(lines: &[Option<String>]) -> Res<String> {
    if lines.len() > persona::EVENTS.len() {
        return Err("台詞格式不正確".into());
    }
    let cleaned: Vec<Option<String>> = lines
        .iter()
        .map(|l| {
            l.as_deref()
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(str::to_string)
        })
        .collect();
    if cleaned
        .iter()
        .flatten()
        .any(|t| t.chars().count() > persona::LINE_MAX_CHARS)
    {
        return Err(format!("每句台詞最多 {} 個字", persona::LINE_MAX_CHARS));
    }
    serde_json::to_string(&cleaned).map_err(err)
}

pub fn create_custom(conn: &Connection, user_id: i64, spec: &CustomSpec) -> Res<i64> {
    let name = spec.name.trim();
    if name.is_empty() {
        return Err("請輸入對手名號".into());
    }
    if name.chars().count() > 12 {
        return Err("對手名號最多 12 個字".into());
    }
    let in_range = |v: u8| (1..=5).contains(&v);
    if !in_range(spec.calc)
        || !in_range(spec.attack)
        || !in_range(spec.defense)
        || spec.blunder > 4
        || !(-2..=2).contains(&spec.draw)
    {
        return Err("指標超出範圍".into());
    }
    conn.execute(
        "INSERT INTO custom_opponents (user_id, name, calc, blunder, attack, defense, draw, resign, lines, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![user_id, name, spec.calc, spec.blunder, spec.attack, spec.defense, spec.draw, spec.resign, encode_lines(&spec.lines)?, now()],
    )
    .map_err(err)?;
    Ok(conn.last_insert_rowid())
}

pub fn delete_custom(conn: &Connection, user_id: i64, id: i64) -> Res<()> {
    let removed = conn
        .execute(
            "DELETE FROM custom_opponents WHERE id = ?1 AND user_id = ?2",
            params![id, user_id],
        )
        .map_err(err)?;
    if removed == 0 {
        return Err("找不到這位自創對手".into());
    }
    Ok(())
}

pub fn undo_moves(conn: &Connection, id: i64, moves: &[u16]) -> Res<()> {
    conn.execute(
        "UPDATE games SET moves = ?1, undo_count = undo_count + 1 WHERE id = ?2",
        params![encode_moves(moves), id],
    )
    .map_err(err)?;
    let kept: Vec<usize> = hand_plies(conn, id)?
        .into_iter()
        .filter(|&p| p < moves.len())
        .collect();
    set_hand_plies(conn, id, &kept)
}

fn encode_plies(plies: &[usize]) -> String {
    plies
        .iter()
        .map(|p| p.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

fn decode_plies(raw: &str) -> Vec<usize> {
    raw.split(',').filter_map(|t| t.parse().ok()).collect()
}

pub fn hand_plies(conn: &Connection, id: i64) -> Res<Vec<usize>> {
    conn.query_row("SELECT hand_plies FROM games WHERE id = ?1", [id], |r| {
        r.get::<_, String>(0)
    })
    .map(|raw| decode_plies(&raw))
    .map_err(err)
}

pub fn set_hand_plies(conn: &Connection, id: i64, plies: &[usize]) -> Res<()> {
    conn.execute(
        "UPDATE games SET hand_plies = ?1 WHERE id = ?2",
        params![encode_plies(plies), id],
    )
    .map_err(err)?;
    Ok(())
}

pub fn add_hand_ply(conn: &Connection, id: i64, ply: usize) -> Res<()> {
    let mut plies = hand_plies(conn, id)?;
    if !plies.contains(&ply) {
        plies.push(ply);
    }
    set_hand_plies(conn, id, &plies)
}

pub fn finish_game(
    conn: &Connection,
    id: i64,
    moves: &[u16],
    result: &str,
    reason: &str,
) -> Res<()> {
    conn.execute(
        "UPDATE games SET moves = ?1, result = ?2, reason = ?3, ended_at = ?4 WHERE id = ?5",
        params![encode_moves(moves), result, reason, now(), id],
    )
    .map_err(err)?;
    Ok(())
}

pub fn tallies(conn: &Connection, user_id: i64) -> Res<Vec<Tally>> {
    let mut stmt = conn
        .prepare(
            "SELECT opponent_id, SUM(result = 'win'), SUM(result = 'loss'), SUM(result = 'draw')
             FROM games WHERE user_id = ?1 AND seat IS NULL AND result IS NOT NULL GROUP BY opponent_id",
        )
        .map_err(err)?;
    let rows = stmt
        .query_map([user_id], |r| {
            Ok(Tally {
                opponent_id: r.get(0)?,
                wins: r.get(1)?,
                losses: r.get(2)?,
                draws: r.get(3)?,
            })
        })
        .map_err(err)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(err)
}

pub fn recent_games(conn: &Connection, user_id: i64, limit: i64) -> Res<Vec<GameRecord>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, opponent_id, player_color, result, COALESCE(reason, ''), moves, ended_at, undo_count, seat
             FROM games WHERE user_id = ?1 AND result IS NOT NULL ORDER BY ended_at DESC, id DESC LIMIT ?2",
        )
        .map_err(err)?;
    let rows = stmt
        .query_map(params![user_id, limit], |r| {
            Ok(GameRecord {
                id: r.get(0)?,
                opponent_id: r.get(1)?,
                player_color: r.get(2)?,
                result: r.get(3)?,
                reason: r.get(4)?,
                plies: decode_moves(&r.get::<_, String>(5)?).len(),
                undo_count: r.get(7)?,
                seat: r.get(8)?,
                ended_at: r.get(6)?,
                delta: None,
                unranked: None,
            })
        })
        .map_err(err)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    #[test]
    fn user_without_password_logs_in_freely() {
        let conn = db::open_in_memory().unwrap();
        let id = create_user(&conn, "阿斗", None).unwrap();
        assert!(verify_password(&conn, id, None).unwrap());
        assert!(!get_user(&conn, id).unwrap().unwrap().has_password);
    }

    #[test]
    fn password_is_checked_and_not_stored_in_plain_text() {
        let conn = db::open_in_memory().unwrap();
        let id = create_user(&conn, "孟德", Some("secret")).unwrap();
        assert!(verify_password(&conn, id, Some("secret")).unwrap());
        assert!(!verify_password(&conn, id, Some("wrong")).unwrap());
        assert!(!verify_password(&conn, id, None).unwrap());
        let stored: String = conn
            .query_row("SELECT password_hash FROM users WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(!stored.contains("secret"));
    }

    fn spec(name: &str) -> CustomSpec {
        CustomSpec {
            id: 0,
            name: name.into(),
            calc: 3,
            blunder: 1,
            attack: 4,
            defense: 2,
            draw: 0,
            resign: 3,
            lines: Vec::new(),
        }
    }

    #[test]
    fn custom_opponents_belong_to_their_creator() {
        let conn = db::open_in_memory().unwrap();
        let a = create_user(&conn, "甲", None).unwrap();
        let b = create_user(&conn, "乙", None).unwrap();
        let id = create_custom(&conn, a, &spec("小喬")).unwrap();
        assert_eq!(list_custom(&conn, a).unwrap()[0].name, "小喬");
        assert!(list_custom(&conn, b).unwrap().is_empty());
        assert!(delete_custom(&conn, b, id).is_err());
        delete_custom(&conn, a, id).unwrap();
        assert!(list_custom(&conn, a).unwrap().is_empty());
    }

    #[test]
    fn custom_lines_are_optional_and_trimmed() {
        let conn = db::open_in_memory().unwrap();
        let a = create_user(&conn, "甲", None).unwrap();
        let mut lines = vec![None; 7];
        lines[5] = Some("  輸得心服口服  ".to_string());
        lines[0] = Some("".to_string());
        create_custom(
            &conn,
            a,
            &CustomSpec {
                lines,
                ..spec("小喬")
            },
        )
        .unwrap();
        create_custom(&conn, a, &spec("大喬")).unwrap();
        let list = list_custom(&conn, a).unwrap();
        assert_eq!(list[0].lines[5].as_deref(), Some("輸得心服口服"));
        assert_eq!(list[0].lines[0], None);
        assert!(list[1].lines.iter().all(Option::is_none));
        let long = vec![Some("字".repeat(41))];
        assert!(create_custom(
            &conn,
            a,
            &CustomSpec {
                lines: long,
                ..spec("周泰")
            }
        )
        .is_err());
    }

    #[test]
    fn user_games_lists_ongoing_first_including_ai_seats() {
        let conn = db::open_in_memory().unwrap();
        let a = create_user(&conn, "甲", None).unwrap();
        let b = create_user(&conn, "乙", None).unwrap();
        let done = create_game(&conn, a, "liu-shan", 1, None).unwrap();
        finish_game(&conn, done, &[1, 2, 3], "win", "將死").unwrap();
        let mine = create_game(&conn, a, "cao-cao", -1, None).unwrap();
        save_moves(&conn, mine, &[4]).unwrap();
        let seated = create_game(&conn, a, "cao-cao", 1, Some("sima-yi")).unwrap();
        create_game(&conn, b, "cao-cao", 1, None).unwrap();

        let list = user_games(&conn, a).unwrap();
        assert_eq!(list.len(), 3);
        assert!(list[..2].iter().all(|g| g.result.is_none()));
        assert!(list
            .iter()
            .any(|g| g.id == seated && g.seat.as_deref() == Some("sima-yi")));
        let finished = list.iter().find(|g| g.id == done).unwrap();
        assert_eq!(
            (finished.result.as_deref(), finished.plies),
            (Some("win"), 3)
        );
        assert!(list.iter().any(|g| g.id == mine && g.plies == 1));
    }

    #[test]
    fn custom_opponent_values_are_validated() {
        let conn = db::open_in_memory().unwrap();
        let a = create_user(&conn, "甲", None).unwrap();
        assert!(create_custom(&conn, a, &spec("")).is_err());
        assert!(create_custom(
            &conn,
            a,
            &CustomSpec {
                calc: 6,
                ..spec("x")
            }
        )
        .is_err());
        assert!(create_custom(
            &conn,
            a,
            &CustomSpec {
                blunder: 5,
                ..spec("x")
            }
        )
        .is_err());
        assert!(create_custom(
            &conn,
            a,
            &CustomSpec {
                draw: 3,
                ..spec("x")
            }
        )
        .is_err());
    }

    #[test]
    fn duplicate_and_empty_names_are_rejected() {
        let conn = db::open_in_memory().unwrap();
        create_user(&conn, "Ada", None).unwrap();
        assert!(create_user(&conn, "ada", None).is_err());
        assert!(create_user(&conn, "   ", None).is_err());
    }

    #[test]
    fn current_user_survives_reopen_and_can_be_switched() {
        let conn = db::open_in_memory().unwrap();
        let a = create_user(&conn, "甲", None).unwrap();
        let b = create_user(&conn, "乙", None).unwrap();
        set_current_user(&conn, a).unwrap();
        assert_eq!(current_user(&conn).unwrap().unwrap().id, a);
        set_current_user(&conn, b).unwrap();
        assert_eq!(current_user(&conn).unwrap().unwrap().id, b);
        clear_current_user(&conn).unwrap();
        assert!(current_user(&conn).unwrap().is_none());
    }

    #[test]
    fn finished_games_feed_the_record() {
        let conn = db::open_in_memory().unwrap();
        let user = create_user(&conn, "甲", None).unwrap();
        let g1 = create_game(&conn, user, "cao-cao", 1, None).unwrap();
        finish_game(&conn, g1, &[1, 2], "loss", "將死").unwrap();
        let g2 = create_game(&conn, user, "cao-cao", -1, None).unwrap();
        finish_game(&conn, g2, &[3], "win", "認輸").unwrap();
        let ongoing = create_game(&conn, user, "cao-cao", 1, None).unwrap();
        save_moves(&conn, ongoing, &[5, 6, 7]).unwrap();

        let t = &tallies(&conn, user).unwrap()[0];
        assert_eq!((t.wins, t.losses, t.draws), (1, 1, 0));
        assert_eq!(recent_games(&conn, user, 10).unwrap().len(), 2);
        let resumed = ongoing_game(&conn, user, "cao-cao", None).unwrap().unwrap();
        assert_eq!((resumed.id, resumed.moves), (ongoing, vec![5, 6, 7]));
        undo_moves(&conn, ongoing, &[5]).unwrap();
        let undone = ongoing_game(&conn, user, "cao-cao", None).unwrap().unwrap();
        assert_eq!((undone.moves, undone.undo_count), (vec![5], 1));
        finish_game(&conn, ongoing, &[5], "draw", "test").unwrap();
        assert_eq!(recent_games(&conn, user, 1).unwrap()[0].undo_count, 1);
        let u = get_user(&conn, user).unwrap().unwrap();
        assert_eq!((u.wins, u.losses), (1, 1));
    }

    #[test]
    fn each_opponent_keeps_its_own_unfinished_game() {
        let conn = db::open_in_memory().unwrap();
        let user = create_user(&conn, "甲", None).unwrap();
        let vs_cao = create_game(&conn, user, "cao-cao", 1, None).unwrap();
        save_moves(&conn, vs_cao, &[1, 2]).unwrap();
        let vs_liu = create_game(&conn, user, "liu-shan", -1, None).unwrap();
        save_moves(&conn, vs_liu, &[3]).unwrap();

        assert_eq!(
            ongoing_game(&conn, user, "cao-cao", None)
                .unwrap()
                .unwrap()
                .id,
            vs_cao
        );
        assert_eq!(
            ongoing_game(&conn, user, "liu-shan", None)
                .unwrap()
                .unwrap()
                .id,
            vs_liu
        );
        let mut list = ongoing_opponents(&conn, user, None).unwrap();
        list.sort();
        assert_eq!(list, vec!["cao-cao".to_string(), "liu-shan".to_string()]);
        assert!(tallies(&conn, user).unwrap().is_empty());

        assert_eq!(current_opponent(&conn, user).unwrap(), None);
        set_current_opponent(&conn, user, Some("liu-shan")).unwrap();
        assert_eq!(
            current_opponent(&conn, user).unwrap().as_deref(),
            Some("liu-shan")
        );

        delete_unfinished(&conn, user, "liu-shan").unwrap();
        assert!(ongoing_game(&conn, user, "liu-shan", None)
            .unwrap()
            .is_none());
        assert!(ongoing_game(&conn, user, "cao-cao", None)
            .unwrap()
            .is_some());
        assert!(ongoing_by_id(&conn, user, vs_cao).unwrap().is_some());
    }

    #[test]
    fn branch_games_do_not_take_the_opponent_slot() {
        let conn = db::open_in_memory().unwrap();
        let user = create_user(&conn, "甲", None).unwrap();
        let normal = create_game(&conn, user, "liu-shan", 1, None).unwrap();
        save_moves(&conn, normal, &[1]).unwrap();
        let branch = create_game(&conn, user, "liu-shan", 1, None).unwrap();
        set_unranked(&conn, branch).unwrap();
        save_moves(&conn, branch, &[2, 3]).unwrap();
        assert_eq!(
            ongoing_game(&conn, user, "liu-shan", None)
                .unwrap()
                .unwrap()
                .id,
            normal
        );
        assert_eq!(
            ongoing_by_id(&conn, user, branch).unwrap().unwrap().moves,
            vec![2, 3]
        );
        assert_eq!(current_game(&conn, user).unwrap(), None);
        set_current_game(&conn, user, Some(branch)).unwrap();
        assert_eq!(current_game(&conn, user).unwrap(), Some(branch));
    }

    #[test]
    fn ai_seat_games_are_kept_apart_and_do_not_count() {
        let conn = db::open_in_memory().unwrap();
        let user = create_user(&conn, "甲", None).unwrap();
        let mine = create_game(&conn, user, "cao-cao", 1, None).unwrap();
        save_moves(&conn, mine, &[1]).unwrap();
        let seated = create_game(&conn, user, "cao-cao", 1, Some("cao-cao")).unwrap();
        save_moves(&conn, seated, &[2]).unwrap();
        assert_eq!(
            ongoing_game(&conn, user, "cao-cao", None)
                .unwrap()
                .unwrap()
                .id,
            mine
        );
        let s = ongoing_game(&conn, user, "cao-cao", Some("cao-cao"))
            .unwrap()
            .unwrap();
        assert_eq!((s.id, s.seat.as_deref()), (seated, Some("cao-cao")));
        assert_eq!(
            ongoing_opponents(&conn, user, Some("cao-cao")).unwrap(),
            vec!["cao-cao".to_string()]
        );

        finish_game(&conn, seated, &[2], "win", "將死").unwrap();
        assert!(tallies(&conn, user).unwrap().is_empty());
        assert_eq!(get_user(&conn, user).unwrap().unwrap().wins, 0);
        let rec = &recent_games(&conn, user, 5).unwrap()[0];
        assert_eq!(rec.seat.as_deref(), Some("cao-cao"));

        assert_eq!(current_seat(&conn, user).unwrap(), None);
        set_current_seat(&conn, user, Some("sima-yi")).unwrap();
        assert_eq!(
            current_seat(&conn, user).unwrap().as_deref(),
            Some("sima-yi")
        );
    }
}
