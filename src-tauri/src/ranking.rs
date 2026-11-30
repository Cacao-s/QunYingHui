use std::collections::HashMap;

use rusqlite::Connection;
use serde::Serialize;

use crate::engine::board::Position;
use crate::game;
use crate::persona;
use crate::store::{self, Res};

pub const ACCOUNT_START: f64 = 3000.0;
pub const FLOOR: f64 = 1000.0;
const SCALE: f64 = 1000.0;
const K: f64 = 100.0;
const MARGIN_UNIT: f64 = 3000.0;
const QUICK_PLIES: usize = 80;
const LONG_PLIES: usize = 160;
pub const HANDICAP_RATING: [f64; 8] = [0.0, 0.0, 190.0, 40.0, 640.0, 1600.0, 730.0, 60.0];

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
}

pub fn account_id(user_id: i64) -> String {
    format!("user:{user_id}")
}

pub fn hero_start(calc: u8, blunder: u8) -> f64 {
    1500.0 + (calc as f64 * 2.0 + (5 - blunder.min(5)) as f64) * 170.0
}

pub fn handicap_rating(squares: &[usize]) -> f64 {
    squares.iter().map(|&s| HANDICAP_RATING[crate::engine::board::START[s].unsigned_abs() as usize]).sum()
}

pub fn expected(ours: f64, theirs: f64) -> f64 {
    1.0 / (1.0 + 10f64.powf((theirs - ours) / SCALE))
}

pub fn deltas(ours: f64, theirs: f64, f: &GameFacts) -> (f64, f64) {
    let e = expected(ours, theirs);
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
        (base * quality, -base * severity)
    } else {
        (-base * severity, base * quality)
    }
}

fn is_decisive(reason: &str) -> bool {
    matches!(reason, "將死" | "困斃")
}

pub fn unranked_reason(game: &store::FinishedGame) -> Option<&'static str> {
    if game.seat.is_some() {
        Some("AI 代下")
    } else if game.undo_count > 0 {
        Some("悔棋")
    } else if !game.ranked {
        Some("中途重下")
    } else {
        None
    }
}

pub struct Chronicle {
    pub entries: Vec<ChronicleEntry>,
    pub game_deltas: HashMap<i64, i32>,
    pub unranked: HashMap<i64, &'static str>,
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
    let mut unranked = HashMap::new();
    for game in store::finished_all(conn)? {
        if let Some(reason) = unranked_reason(&game) {
            unranked.insert(game.id, reason);
            continue;
        }
        let ours = account_id(game.user_id);
        let theirs = game.opponent_id.clone();
        if !entries.contains_key(&ours) || !entries.contains_key(&theirs) {
            continue;
        }
        let mut pos = Position::start_without(&game.handicap);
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
        };
        let (our_rating, their_rating) = (entries[&ours].1, entries[&theirs].1);
        let offset = handicap_rating(&game.handicap);
        let (our_eff, their_eff) = match game::handicap_side(&game.handicap) {
            Some(giver) if giver == game.player_color => (our_rating - offset, their_rating),
            Some(_) => (our_rating, their_rating - offset),
            None => (our_rating, their_rating),
        };
        let (d_ours, d_theirs) = deltas(our_eff, their_eff, &facts);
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
    Ok(Chronicle { entries: list, game_deltas, unranked })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn facts(outcome: f64) -> GameFacts {
        GameFacts { outcome, margin: 0, decisive: false, plies: 120 }
    }

    fn finished(conn: &Connection, user: i64, opponent: &str, result: &str) -> i64 {
        let g = store::create_game(conn, user, opponent, 1, None).unwrap();
        store::finish_game(conn, g, &[], result, "認輸").unwrap();
        g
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
        let crushing = deltas(3000.0, 3000.0, &GameFacts { outcome: 1.0, margin: 900, decisive: true, plies: 50 });
        assert!(crushing.0 > plain.0);
        assert!(crushing.1 < plain.1);
        let resisted = deltas(3000.0, 3000.0, &GameFacts { plies: 200, ..facts(0.0) });
        assert!(resisted.0 > deltas(3000.0, 3000.0, &facts(0.0)).0);
    }

    #[test]
    fn giving_a_handicap_raises_the_win_and_softens_the_loss() {
        let rook = handicap_rating(&[81]);
        let plain_win = deltas(3000.0, 1832.0, &facts(1.0)).0;
        let plain_loss = deltas(3000.0, 1832.0, &facts(0.0)).0;
        let odds_win = deltas(3000.0 - rook, 1832.0, &facts(1.0)).0;
        let odds_loss = deltas(3000.0 - rook, 1832.0, &facts(0.0)).0;
        assert!(odds_win > plain_win && odds_loss > plain_loss);
        let receiver_win = deltas(1832.0, 3000.0 - rook, &facts(1.0)).0;
        assert!(receiver_win < deltas(1832.0, 3000.0, &facts(1.0)).0);
    }

    #[test]
    fn handicap_cannot_be_farmed_when_the_odds_are_right() {
        let rook = handicap_rating(&[81]);
        let (mine, theirs) = (3000.0, 1832.0);
        let p = expected(mine - rook, theirs);
        let win = deltas(mine - rook, theirs, &facts(1.0)).0;
        let loss = deltas(mine - rook, theirs, &facts(0.0)).0;
        let average = p * win + (1.0 - p) * loss;
        assert!(average.abs() < 1.0, "average per game {average}");
    }

    #[test]
    fn takebacks_branches_and_ai_seats_are_unranked() {
        let conn = db::open_in_memory().unwrap();
        let user = store::create_user(&conn, "甲", None).unwrap();
        let undone = store::create_game(&conn, user, "cao-cao", 1, None).unwrap();
        store::undo_moves(&conn, undone, &[]).unwrap();
        store::finish_game(&conn, undone, &[], "win", "認輸").unwrap();
        let branched = store::create_game(&conn, user, "cao-cao", 1, None).unwrap();
        store::set_unranked(&conn, branched).unwrap();
        store::finish_game(&conn, branched, &[], "win", "認輸").unwrap();
        let seated = store::create_game(&conn, user, "liu-shan", 1, Some("cao-cao")).unwrap();
        store::finish_game(&conn, seated, &[], "win", "劉禪投降").unwrap();

        let c = compute(&conn).unwrap();
        assert_eq!(c.unranked[&undone], "悔棋");
        assert_eq!(c.unranked[&branched], "中途重下");
        assert_eq!(c.unranked[&seated], "AI 代下");
        assert!(c.game_deltas.is_empty());
        let cao = c.entries.iter().find(|e| e.id == "cao-cao").unwrap();
        assert_eq!((cao.wins, cao.losses, cao.rating), (0, 0, hero_start(5, 0) as i32));
    }

    #[test]
    fn handicap_game_changes_the_gain() {
        let conn = db::open_in_memory().unwrap();
        let user = store::create_user(&conn, "甲", None).unwrap();
        let plain = finished(&conn, user, "guan-yu", "win");
        let plain_gain = compute(&conn).unwrap().game_deltas[&plain];

        let conn = db::open_in_memory().unwrap();
        let user = store::create_user(&conn, "甲", None).unwrap();
        let given = store::create_game(&conn, user, "guan-yu", 1, None).unwrap();
        store::set_handicap(&conn, given, &[81]).unwrap();
        store::finish_game(&conn, given, &[], "win", "認輸").unwrap();
        let given_gain = compute(&conn).unwrap().game_deltas[&given];
        assert!(given_gain > plain_gain, "{given_gain} vs {plain_gain}");
    }

    #[test]
    fn draws_move_ratings_toward_each_other() {
        let (d, e) = deltas(2000.0, 4000.0, &facts(0.5));
        assert!(d > 0.0 && e < 0.0);
    }

    #[test]
    fn hero_is_one_entity_across_accounts() {
        let conn = db::open_in_memory().unwrap();
        let a = store::create_user(&conn, "甲", None).unwrap();
        let b = store::create_user(&conn, "乙", None).unwrap();
        finished(&conn, a, "cao-cao", "win");
        finished(&conn, b, "cao-cao", "loss");
        let c = compute(&conn).unwrap();
        let cao = c.entries.iter().find(|e| e.id == "cao-cao").unwrap();
        assert_eq!((cao.wins, cao.losses), (1, 1));
    }

    #[test]
    fn ratings_never_drop_below_the_floor() {
        let conn = db::open_in_memory().unwrap();
        let user = store::create_user(&conn, "甲", None).unwrap();
        for _ in 0..200 {
            finished(&conn, user, "liu-shan", "loss");
        }
        let c = compute(&conn).unwrap();
        let me = c.entries.iter().find(|e| e.id == account_id(user)).unwrap();
        assert!(me.rating >= FLOOR as i32);
    }
}
