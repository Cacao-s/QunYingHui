use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use chrono::Local;
use rusqlite::{params, Connection, OptionalExtension};

use crate::models::{GameRecord, GameRow, Tally, UserView};

pub type Res<T> = Result<T, String>;

const LAST_USER_KEY: &str = "last_user_id";

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn now() -> String {
    Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

pub fn encode_moves(moves: &[u16]) -> String {
    moves.iter().map(|m| m.to_string()).collect::<Vec<_>>().join(" ")
}

fn decode_moves(raw: &str) -> Vec<u16> {
    raw.split_whitespace().filter_map(|m| m.parse().ok()).collect()
}

const USER_SELECT: &str = "SELECT u.id, u.name, u.password_hash IS NOT NULL,
        COALESCE(SUM(g.result = 'win'), 0), COALESCE(SUM(g.result = 'loss'), 0), COALESCE(SUM(g.result = 'draw'), 0)
    FROM users u LEFT JOIN games g ON g.user_id = u.id";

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
    let sql = format!("{USER_SELECT} GROUP BY u.id ORDER BY u.last_login_at IS NULL, u.last_login_at DESC, u.id");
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
        .query_row("SELECT EXISTS(SELECT 1 FROM users WHERE name = ?1)", [name], |r| r.get(0))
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
    Argon2::default().hash_password(password.as_bytes(), &salt).map(|h| h.to_string()).map_err(err)
}

pub fn verify_password(conn: &Connection, id: i64, password: Option<&str>) -> Res<bool> {
    let stored: Option<Option<String>> = conn
        .query_row("SELECT password_hash FROM users WHERE id = ?1", [id], |r| r.get(0))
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
    Ok(Argon2::default().verify_password(password.as_bytes(), &parsed).is_ok())
}

pub fn set_current_user(conn: &Connection, id: i64) -> Res<()> {
    conn.execute(
        "INSERT INTO app_settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![LAST_USER_KEY, id.to_string()],
    )
    .map_err(err)?;
    conn.execute("UPDATE users SET last_login_at = ?1 WHERE id = ?2", params![now(), id]).map_err(err)?;
    Ok(())
}

pub fn clear_current_user(conn: &Connection) -> Res<()> {
    conn.execute("DELETE FROM app_settings WHERE key = ?1", [LAST_USER_KEY]).map_err(err)?;
    Ok(())
}

pub fn current_user(conn: &Connection) -> Res<Option<UserView>> {
    let raw: Option<String> = conn
        .query_row("SELECT value FROM app_settings WHERE key = ?1", [LAST_USER_KEY], |r| r.get(0))
        .optional()
        .map_err(err)?;
    match raw.and_then(|v| v.parse::<i64>().ok()) {
        Some(id) => get_user(conn, id),
        None => Ok(None),
    }
}

pub fn ongoing_game(conn: &Connection, user_id: i64) -> Res<Option<GameRow>> {
    conn.query_row(
        "SELECT id, opponent_id, player_color, moves FROM games WHERE user_id = ?1 AND result IS NULL ORDER BY id DESC LIMIT 1",
        [user_id],
        |r| {
            Ok(GameRow {
                id: r.get(0)?,
                opponent_id: r.get(1)?,
                player_color: r.get(2)?,
                moves: decode_moves(&r.get::<_, String>(3)?),
            })
        },
    )
    .optional()
    .map_err(err)
}

pub fn create_game(conn: &Connection, user_id: i64, opponent_id: &str, player_color: i8) -> Res<i64> {
    conn.execute(
        "INSERT INTO games (user_id, opponent_id, player_color, started_at) VALUES (?1, ?2, ?3, ?4)",
        params![user_id, opponent_id, player_color, now()],
    )
    .map_err(err)?;
    Ok(conn.last_insert_rowid())
}

pub fn delete_game(conn: &Connection, id: i64) -> Res<()> {
    conn.execute("DELETE FROM games WHERE id = ?1", [id]).map_err(err)?;
    Ok(())
}

pub fn save_moves(conn: &Connection, id: i64, moves: &[u16]) -> Res<()> {
    conn.execute("UPDATE games SET moves = ?1 WHERE id = ?2", params![encode_moves(moves), id]).map_err(err)?;
    Ok(())
}

pub fn finish_game(conn: &Connection, id: i64, moves: &[u16], result: &str, reason: &str) -> Res<()> {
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
             FROM games WHERE user_id = ?1 AND result IS NOT NULL GROUP BY opponent_id",
        )
        .map_err(err)?;
    let rows = stmt
        .query_map([user_id], |r| {
            Ok(Tally { opponent_id: r.get(0)?, wins: r.get(1)?, losses: r.get(2)?, draws: r.get(3)? })
        })
        .map_err(err)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(err)
}

pub fn recent_games(conn: &Connection, user_id: i64, limit: i64) -> Res<Vec<GameRecord>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, opponent_id, player_color, result, COALESCE(reason, ''), moves, ended_at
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
                ended_at: r.get(6)?,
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
        let stored: String = conn.query_row("SELECT password_hash FROM users WHERE id = ?1", [id], |r| r.get(0)).unwrap();
        assert!(!stored.contains("secret"));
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
        let g1 = create_game(&conn, user, "cao-cao", 1).unwrap();
        finish_game(&conn, g1, &[1, 2], "loss", "將死").unwrap();
        let g2 = create_game(&conn, user, "cao-cao", -1).unwrap();
        finish_game(&conn, g2, &[3], "win", "認輸").unwrap();
        let ongoing = create_game(&conn, user, "cao-cao", 1).unwrap();
        save_moves(&conn, ongoing, &[5, 6, 7]).unwrap();

        let t = &tallies(&conn, user).unwrap()[0];
        assert_eq!((t.wins, t.losses, t.draws), (1, 1, 0));
        assert_eq!(recent_games(&conn, user, 10).unwrap().len(), 2);
        let resumed = ongoing_game(&conn, user).unwrap().unwrap();
        assert_eq!((resumed.id, resumed.moves), (ongoing, vec![5, 6, 7]));
        let u = get_user(&conn, user).unwrap().unwrap();
        assert_eq!((u.wins, u.losses), (1, 1));
    }
}
