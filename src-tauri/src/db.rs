use std::path::Path;

use rusqlite::{Connection, Result};

const SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS users (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE,
    password_hash TEXT,
    created_at TEXT NOT NULL,
    last_login_at TEXT
);

CREATE TABLE IF NOT EXISTS games (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    opponent_id TEXT NOT NULL,
    player_color INTEGER NOT NULL,
    moves TEXT NOT NULL DEFAULT '',
    result TEXT,
    reason TEXT,
    started_at TEXT NOT NULL,
    ended_at TEXT
);

CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_games_user_ended ON games(user_id, ended_at);
"#;

pub fn open(path: &Path) -> Result<Connection> {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let conn = Connection::open(path)?;
    prepare(&conn)?;
    Ok(conn)
}

#[cfg(test)]
pub fn open_in_memory() -> Result<Connection> {
    let conn = Connection::open_in_memory()?;
    prepare(&conn)?;
    Ok(conn)
}

fn prepare(conn: &Connection) -> Result<()> {
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.execute_batch(SCHEMA_SQL)?;
    migrate(conn)
}

fn migrate(conn: &Connection) -> Result<()> {
    let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if version < 1 {
        let has_undo: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('games') WHERE name = 'undo_count')",
            [],
            |r| r.get(0),
        )?;
        if !has_undo {
            conn.execute_batch(
                "ALTER TABLE games ADD COLUMN undo_count INTEGER NOT NULL DEFAULT 0;",
            )?;
        }
        conn.pragma_update(None, "user_version", 1)?;
    }
    if version < 2 {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS custom_opponents (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                name TEXT NOT NULL,
                calc INTEGER NOT NULL,
                blunder INTEGER NOT NULL,
                attack INTEGER NOT NULL,
                defense INTEGER NOT NULL,
                draw INTEGER NOT NULL,
                resign INTEGER NOT NULL,
                created_at TEXT NOT NULL
            );
            ALTER TABLE games ADD COLUMN mood INTEGER NOT NULL DEFAULT 0;",
        )?;
        conn.pragma_update(None, "user_version", 2)?;
    }
    if version < 3 {
        conn.execute_batch("ALTER TABLE users ADD COLUMN current_opponent TEXT;")?;
        conn.pragma_update(None, "user_version", 3)?;
    }
    if version < 4 {
        conn.execute_batch("ALTER TABLE users ADD COLUMN current_seat TEXT; ALTER TABLE games ADD COLUMN seat TEXT;")?;
        conn.pragma_update(None, "user_version", 4)?;
    }
    if version < 5 {
        conn.execute_batch("ALTER TABLE games ADD COLUMN handicap TEXT NOT NULL DEFAULT '';")?;
        conn.pragma_update(None, "user_version", 5)?;
    }
    if version < 6 {
        conn.execute_batch("ALTER TABLE games ADD COLUMN ranked INTEGER NOT NULL DEFAULT 1;")?;
        conn.pragma_update(None, "user_version", 6)?;
    }
    if version < 7 {
        conn.execute_batch("CREATE TABLE IF NOT EXISTS rating_resets (id INTEGER PRIMARY KEY AUTOINCREMENT, at TEXT NOT NULL);")?;
        conn.pragma_update(None, "user_version", 7)?;
    }
    if version < 8 {
        conn.execute_batch(
            "ALTER TABLE custom_opponents ADD COLUMN lines TEXT NOT NULL DEFAULT '';",
        )?;
        conn.pragma_update(None, "user_version", 8)?;
    }
    if version < 9 {
        conn.execute_batch("ALTER TABLE users ADD COLUMN current_game INTEGER;")?;
        conn.pragma_update(None, "user_version", 9)?;
    }
    if version < 10 {
        conn.execute_batch("UPDATE custom_opponents SET resign = 3 WHERE resign <> 0;")?;
        conn.pragma_update(None, "user_version", 10)?;
    }
    if version < 11 {
        conn.execute_batch("ALTER TABLE games ADD COLUMN hand_plies TEXT NOT NULL DEFAULT '';")?;
        conn.pragma_update(None, "user_version", 11)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_database_gains_undo_count() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE games (id INTEGER PRIMARY KEY, user_id INTEGER, opponent_id TEXT, player_color INTEGER,
             moves TEXT NOT NULL DEFAULT '', result TEXT, reason TEXT, started_at TEXT, ended_at TEXT);
             INSERT INTO games (user_id, opponent_id, player_color, started_at) VALUES (1, 'cao-cao', 1, 'x');",
        )
        .unwrap();
        prepare(&conn).unwrap();
        let (undo, mood): (i64, i64) = conn
            .query_row("SELECT undo_count, mood FROM games", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!((undo, mood), (0, 0));
        let version: i64 = conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(version, 11);
        prepare(&conn).unwrap();
    }
}
