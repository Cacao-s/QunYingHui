use std::collections::HashMap;

use rusqlite::Connection;
use serde::Serialize;

use crate::engine::board::Position;
use crate::persona;
use crate::store::{self, Res};

pub const ACCOUNT_START: f64 = 3000.0;
pub const FLOOR: f64 = 1000.0;
const SCALE: f64 = 1000.0;
const K: f64 = 100.0;
const MARGIN_UNIT: f64 = 3000.0;
const QUICK_PLIES: usize = 80;
const LONG_PLIES: usize = 160;

#[derive(Debug, Clone, Serialize)]
pub struct ChronicleEntry {
    pub id: String,
    pub name: String,
    pub account: bool,
    pub rating: i32,
    pub wins: i64,
    pub losses: i64,
    pub draws: i64,
}

#[derive(Debug, Clone, Copy)]
pub struct GameFacts {
    pub outcome: f64,
    pub margin: i32,
    pub decisive: bool,
    pub plies: usize,
    pub undo: i64,
}

pub fn account_id(user_id: i64) -> String {
    format!("user:{user_id}")
}

pub fn hero_start(calc: u8, blunder: u8) -> f64 {
    1500.0 + (calc as f64 * 2.0 + (5 - blunder.min(5)) as f64) * 170.0
}

pub fn expected(ours: f64, theirs: f64) -> f64 {
    1.0 / (1.0 + 10f64.powf((theirs - ours) / SCALE))
}

pub fn deltas(ours: f64, theirs: f64, f: &GameFacts) -> (f64, f64) {
    let e = expected(ours, theirs);
    let undo_factor = 0.9f64.powi(f.undo as i32).max(0.5);
    if f.outcome == 0.5 {
        let d = K * (0.5 - e);
        return (d, -d);
    }
    let we_won = f.outcome == 1.0;
    let winner_margin = (if we_won { f.margin } else { -f.margin }).max(0) as f64;
    let margin_bonus = (winner_margin / MARGIN_UNIT).min(0.3);
    let quick_bonus = (QUICK_PLIES.saturating_sub(f.plies) as f64 * 0.005).min(0.2);
    let quality = 1.0 + margin_bonus + if f.decisive { 0.15 } else { 0.0 } + quick_bonus;
    let severity = 1.0 + margin_bonus + if f.decisive { 0.1 } else { 0.0 } - if f.plies >= LONG_PLIES { 0.1 } else { 0.0 };
    let winner_expected = if we_won { e } else { 1.0 - e };
    let base = K * (1.0 - winner_expected);
    if we_won {
        (base * quality * undo_factor, -base * severity)
    } else {
        (-base * severity * (2.0 - undo_factor), base * quality)
    }
}

fn is_decisive(reason: &str) -> bool {
    matches!(reason, "將死" | "困斃")
}

pub struct Chronicle {
    pub entries: Vec<ChronicleEntry>,
    pub game_deltas: HashMap<i64, i32>,
}

pub fn compute(conn: &Connection) -> Res<Chronicle> {
    let mut entries: HashMap<String, (ChronicleEntry, f64)> = HashMap::new();
    for user in store::list_users(conn)? {
        let id = account_id(user.id);
        let entry = ChronicleEntry { id: id.clone(), name: user.name, account: true, rating: 0, wins: 0, losses: 0, draws: 0 };
        entries.insert(id, (entry, ACCOUNT_START));
    }
    let customs = store::list_all_custom(conn)?;
    let heroes = persona::builtins().into_iter().chain(customs.iter().map(persona::from_custom));
    for hero in heroes {
        let start = hero_start(hero.calc, hero.blunder);
        let entry = ChronicleEntry { id: hero.id.clone(), name: hero.name, account: false, rating: 0, wins: 0, losses: 0, draws: 0 };
        entries.insert(hero.id, (entry, start));
    }

    let mut game_deltas = HashMap::new();
    for game in store::finished_all(conn)? {
        let ours = game.seat.clone().unwrap_or_else(|| account_id(game.user_id));
        let theirs = game.opponent_id.clone();
        if ours == theirs || !entries.contains_key(&ours) || !entries.contains_key(&theirs) {
            continue;
        }
        let mut pos = Position::start();
        for &m in &game.moves {
            pos.make(m);
        }
        let outcome = match game.result.as_str() {
            "win" => 1.0,
            "loss" => 0.0,
            _ => 0.5,
        };
        let facts = GameFacts {
            outcome,
            margin: pos.material * game.player_color as i32,
            decisive: is_decisive(&game.reason),
            plies: game.moves.len(),
            undo: if game.seat.is_some() { 0 } else { game.undo_count },
        };
        let (our_rating, their_rating) = (entries[&ours].1, entries[&theirs].1);
        let (d_ours, d_theirs) = deltas(our_rating, their_rating, &facts);
        let new_ours = (our_rating + d_ours).max(FLOOR);
        let new_theirs = (their_rating + d_theirs).max(FLOOR);
        game_deltas.insert(game.id, (new_ours - our_rating).round() as i32);
        for (id, rating, result) in [(&ours, new_ours, outcome), (&theirs, new_theirs, 1.0 - outcome)] {
            let slot = entries.get_mut(id).expect("checked above");
            slot.1 = rating;
            match result {
                r if r == 1.0 => slot.0.wins += 1,
                r if r == 0.0 => slot.0.losses += 1,
                _ => slot.0.draws += 1,
            }
        }
    }

    let mut list: Vec<ChronicleEntry> = entries
        .into_values()
        .map(|(mut entry, rating)| {
            entry.rating = rating.round() as i32;
            entry
        })
        .collect();
    list.sort_by(|a, b| b.rating.cmp(&a.rating).then_with(|| a.name.cmp(&b.name)));
    Ok(Chronicle { entries: list, game_deltas })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn facts(outcome: f64) -> GameFacts {
        GameFacts { outcome, margin: 0, decisive: false, plies: 120, undo: 0 }
    }

    #[test]
    fn beating_a_weak_opponent_earns_little_and_a_strong_one_a_lot() {
        let (weak_gain, _) = deltas(3000.0, 1800.0, &facts(1.0));
        let (strong_gain, _) = deltas(3000.0, 4050.0, &facts(1.0));
        assert!(weak_gain < 10.0, "weak gain {weak_gain}");
        assert!(strong_gain > 80.0, "strong gain {strong_gain}");
        let (lose_to_strong, _) = deltas(3000.0, 4050.0, &facts(0.0));
        let (lose_to_weak, _) = deltas(3000.0, 1800.0, &facts(0.0));
        assert!(lose_to_strong > -10.0 && lose_to_weak < -80.0);
    }

    #[test]
    fn winning_well_earns_more_and_losing_badly_costs_more() {
        let plain = deltas(3000.0, 3000.0, &facts(1.0));
        let crushing = deltas(3000.0, 3000.0, &GameFacts { outcome: 1.0, margin: 900, decisive: true, plies: 50, undo: 0 });
        assert!(crushing.0 > plain.0);
        assert!(crushing.1 < plain.1);
        let resisted = deltas(3000.0, 3000.0, &GameFacts { plies: 200, ..facts(0.0) });
        assert!(resisted.0 > deltas(3000.0, 3000.0, &facts(0.0)).0);
    }

    #[test]
    fn takebacks_cost_points() {
        let clean = deltas(3000.0, 3000.0, &facts(1.0)).0;
        let undone = deltas(3000.0, 3000.0, &GameFacts { undo: 3, ..facts(1.0) }).0;
        assert!(undone < clean && undone >= clean * 0.5);
        let clean_loss = deltas(3000.0, 3000.0, &facts(0.0)).0;
        let undone_loss = deltas(3000.0, 3000.0, &GameFacts { undo: 3, ..facts(0.0) }).0;
        assert!(undone_loss < clean_loss);
    }

    #[test]
    fn draws_move_ratings_toward_each_other() {
        let (d, e) = deltas(2000.0, 4000.0, &facts(0.5));
        assert!(d > 0.0 && e < 0.0);
    }

    #[test]
    fn mirror_games_do_not_count_and_hero_is_one_entity() {
        let conn = db::open_in_memory().unwrap();
        let user = store::create_user(&conn, "甲", None).unwrap();
        let mirror = store::create_game(&conn, user, "cao-cao", 1, Some("cao-cao")).unwrap();
        store::finish_game(&conn, mirror, &[], "win", "認輸").unwrap();
        let human = store::create_game(&conn, user, "cao-cao", 1, None).unwrap();
        store::finish_game(&conn, human, &[], "win", "認輸").unwrap();
        let seated = store::create_game(&conn, user, "liu-shan", 1, Some("cao-cao")).unwrap();
        store::finish_game(&conn, seated, &[], "win", "劉禪投降").unwrap();

        let c = compute(&conn).unwrap();
        let cao = c.entries.iter().find(|e| e.id == "cao-cao").unwrap();
        assert_eq!((cao.wins, cao.losses), (1, 1));
        let me = c.entries.iter().find(|e| e.id == account_id(user)).unwrap();
        assert_eq!((me.wins, me.losses), (1, 0));
        assert!(me.rating > 3000);
        assert!(!c.game_deltas.contains_key(&mirror));
        assert!(c.game_deltas[&human] > 0);
    }

    #[test]
    fn ratings_never_drop_below_the_floor() {
        let conn = db::open_in_memory().unwrap();
        let user = store::create_user(&conn, "甲", None).unwrap();
        for _ in 0..200 {
            let g = store::create_game(&conn, user, "liu-shan", 1, None).unwrap();
            store::finish_game(&conn, g, &[], "loss", "將死").unwrap();
        }
        let c = compute(&conn).unwrap();
        let me = c.entries.iter().find(|e| e.id == account_id(user)).unwrap();
        assert!(me.rating >= FLOOR as i32);
    }
}
