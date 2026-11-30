use std::collections::HashMap;

use rusqlite::Connection;
use serde::Serialize;

use crate::engine::board::Position;
use crate::game;
use crate::persona;
use crate::store::{self, Res};

pub const FLOOR: f64 = 0.0;
pub const UNDO_PENALTY: f64 = 10.0;
const UNDO_GAIN_SHARE: [f64; 5] = [1.0, 0.75, 0.5, 0.25, 0.0];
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

pub const HERO_START: &[(&str, f64)] = &[
    ("liu-shan", 1500.0),
    ("zhang-fei", 2880.0),
    ("lu-bu", 3820.0),
    ("guan-yu", 3850.0),
    ("zhao-yun", 4490.0),
    ("zhou-yu", 5020.0),
    ("sima-yi", 6400.0),
    ("zhuge-liang", 6740.0),
    ("cao-cao", 7040.0),
];

pub fn account_start() -> f64 {
    HERO_START[0].1
}

pub fn custom_start(think_ms: u64, blunder: u8) -> f64 {
    (-2236.0 + 1080.0 * (think_ms.max(10) as f64).ln() - 268.0 * blunder as f64)
        .max(FLOOR)
        .round()
}

pub fn hero_start(hero: &persona::Persona) -> f64 {
    HERO_START
        .iter()
        .find(|(id, _)| *id == hero.id)
        .map(|&(_, r)| r)
        .unwrap_or_else(|| custom_start(hero.think_ms, hero.blunder))
}

pub fn handicap_rating(squares: &[usize]) -> f64 {
    squares
        .iter()
        .map(|&s| HANDICAP_RATING[crate::engine::board::START[s].unsigned_abs() as usize])
        .sum()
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
    let severity = 1.0 + margin_bonus + if f.decisive { 0.1 } else { 0.0 }
        - if f.plies >= LONG_PLIES { 0.1 } else { 0.0 };
    let winner_expected = if we_won { e } else { 1.0 - e };
    let base = K * (1.0 - winner_expected);
    if we_won {
        (base * quality, -base * severity)
    } else {
        (-base * severity, base * quality)
    }
}

pub fn apply_takebacks(delta: f64, undo: i64) -> f64 {
    if undo <= 0 {
        return delta;
    }
    let share = UNDO_GAIN_SHARE[(undo as usize).min(UNDO_GAIN_SHARE.len() - 1)];
    let kept = if delta > 0.0 { delta * share } else { delta };
    kept - UNDO_PENALTY * undo as f64
}

fn is_decisive(reason: &str) -> bool {
    matches!(reason, "將死" | "困斃")
}

pub fn unranked_reason(game: &store::FinishedGame) -> Option<&'static str> {
    if game.seat.is_some() {
        Some("點將出陣")
    } else if !game.ranked {
        Some("王粲覆局")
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
        let entry = ChronicleEntry {
            id: id.clone(),
            name: user.name,
            account: true,
            rating: 0,
            wins: 0,
            losses: 0,
            draws: 0,
        };
        entries.insert(id, (entry, account_start()));
    }
    let customs = store::list_all_custom(conn)?;
    let heroes = persona::builtins()
        .into_iter()
        .chain(customs.iter().map(persona::from_custom));
    let mut hero_starts = Vec::new();
    for hero in heroes {
        let start = hero_start(&hero);
        hero_starts.push((hero.id.clone(), start));
        let entry = ChronicleEntry {
            id: hero.id.clone(),
            name: hero.name,
            account: false,
            rating: 0,
            wins: 0,
            losses: 0,
            draws: 0,
        };
        entries.insert(hero.id, (entry, start));
    }

    let resets = store::rating_resets(conn)?;
    let mut next_reset = 0;
    let reset_heroes = |entries: &mut HashMap<String, (ChronicleEntry, f64)>| {
        for (id, start) in &hero_starts {
            if let Some(slot) = entries.get_mut(id) {
                slot.1 = *start;
            }
        }
    };
    let mut game_deltas = HashMap::new();
    let mut unranked = HashMap::new();
    for game in store::finished_all(conn)? {
        while next_reset < resets.len() && resets[next_reset] <= game.ended_at {
            reset_heroes(&mut entries);
            next_reset += 1;
        }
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
        let d_ours = apply_takebacks(d_ours, game.undo_count);
        let new_ours = (our_rating + d_ours).max(FLOOR);
        let new_theirs = (their_rating + d_theirs).max(FLOOR);
        game_deltas.insert(game.id, (new_ours - our_rating).round() as i32);
        for (id, rating, result) in [
            (&ours, new_ours, outcome),
            (&theirs, new_theirs, 1.0 - outcome),
        ] {
            let slot = entries.get_mut(id).expect("checked above");
            slot.1 = rating;
            match result {
                1.0 => slot.0.wins += 1,
                0.0 => slot.0.losses += 1,
                _ => slot.0.draws += 1,
            }
        }
    }

    if next_reset < resets.len() {
        reset_heroes(&mut entries);
    }

    let mut list: Vec<ChronicleEntry> = entries
        .into_values()
        .map(|(mut entry, rating)| {
            entry.rating = rating.round() as i32;
            entry
        })
        .collect();
    list.sort_by(|a, b| b.rating.cmp(&a.rating).then_with(|| a.name.cmp(&b.name)));
    Ok(Chronicle {
        entries: list,
        game_deltas,
        unranked,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn facts(outcome: f64) -> GameFacts {
        GameFacts {
            outcome,
            margin: 0,
            decisive: false,
            plies: 120,
        }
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
        let crushing = deltas(
            3000.0,
            3000.0,
            &GameFacts {
                outcome: 1.0,
                margin: 900,
                decisive: true,
                plies: 50,
            },
        );
        assert!(crushing.0 > plain.0);
        assert!(crushing.1 < plain.1);
        let resisted = deltas(
            3000.0,
            3000.0,
            &GameFacts {
                plies: 200,
                ..facts(0.0)
            },
        );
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
    fn takebacks_shrink_the_win_and_cost_ten_each() {
        assert_eq!(apply_takebacks(80.0, 0), 80.0);
        assert_eq!(apply_takebacks(80.0, 1), 50.0);
        assert_eq!(apply_takebacks(80.0, 2), 20.0);
        assert_eq!(apply_takebacks(80.0, 4), -40.0);
        assert_eq!(apply_takebacks(-30.0, 2), -50.0);
        let conn = db::open_in_memory().unwrap();
        let user = store::create_user(&conn, "甲", None).unwrap();
        let clean = store::create_game(&conn, user, "cao-cao", 1, None).unwrap();
        store::finish_game(&conn, clean, &[], "win", "認輸").unwrap();
        let clean_gain = compute(&conn).unwrap().game_deltas[&clean];
        let conn = db::open_in_memory().unwrap();
        let user = store::create_user(&conn, "甲", None).unwrap();
        let undone = store::create_game(&conn, user, "cao-cao", 1, None).unwrap();
        store::undo_moves(&conn, undone, &[]).unwrap();
        store::finish_game(&conn, undone, &[], "win", "認輸").unwrap();
        let c = compute(&conn).unwrap();
        assert!(!c.unranked.contains_key(&undone));
        assert_eq!(
            c.game_deltas[&undone],
            (clean_gain as f64 * 0.75 - 10.0).round() as i32
        );
    }

    #[test]
    fn branches_and_ai_seats_are_unranked() {
        let conn = db::open_in_memory().unwrap();
        let user = store::create_user(&conn, "甲", None).unwrap();
        let branched = store::create_game(&conn, user, "cao-cao", 1, None).unwrap();
        store::set_unranked(&conn, branched).unwrap();
        store::finish_game(&conn, branched, &[], "win", "認輸").unwrap();
        let seated = store::create_game(&conn, user, "liu-shan", 1, Some("cao-cao")).unwrap();
        store::finish_game(&conn, seated, &[], "win", "劉禪投降").unwrap();

        let c = compute(&conn).unwrap();
        assert_eq!(c.unranked[&branched], "王粲覆局");
        assert_eq!(c.unranked[&seated], "點將出陣");
        assert!(c.game_deltas.is_empty());
        let cao = c.entries.iter().find(|e| e.id == "cao-cao").unwrap();
        assert_eq!((cao.wins, cao.losses), (0, 0));
        assert_eq!(
            cao.rating,
            hero_start(&persona::builtin_by_id("cao-cao").unwrap()) as i32
        );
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
    fn hero_reset_restores_characters_but_not_accounts() {
        let conn = db::open_in_memory().unwrap();
        let user = store::create_user(&conn, "甲", None).unwrap();
        finished(&conn, user, "cao-cao", "win");
        let before = compute(&conn).unwrap();
        let me_before = before
            .entries
            .iter()
            .find(|e| e.id == account_id(user))
            .unwrap()
            .rating;
        let cao_before = before
            .entries
            .iter()
            .find(|e| e.id == "cao-cao")
            .unwrap()
            .rating;
        let cao_start = hero_start(&persona::builtin_by_id("cao-cao").unwrap()) as i32;
        assert!(cao_before < cao_start);

        conn.execute("UPDATE games SET ended_at = '2000-01-01 00:00:00'", [])
            .unwrap();
        store::add_rating_reset(&conn).unwrap();
        let after = compute(&conn).unwrap();
        assert_eq!(
            after
                .entries
                .iter()
                .find(|e| e.id == account_id(user))
                .unwrap()
                .rating,
            me_before
        );
        let cao = after.entries.iter().find(|e| e.id == "cao-cao").unwrap();
        assert_eq!((cao.rating, cao.losses), (cao_start, 1));
    }

    #[test]
    fn cao_cao_starts_on_top_and_accounts_start_with_liu_shan() {
        let top = HERO_START
            .iter()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        assert_eq!(top.0, "cao-cao");
        assert!(HERO_START.windows(2).all(|w| w[0].1 < w[1].1));
        assert_eq!(
            account_start(),
            HERO_START
                .iter()
                .find(|(id, _)| *id == "liu-shan")
                .unwrap()
                .1
        );
        let ids: Vec<String> = persona::builtins().into_iter().map(|p| p.id).collect();
        assert!(ids.iter().all(|id| HERO_START.iter().any(|(h, _)| h == id)));
    }

    #[test]
    fn custom_start_tracks_strength_and_the_measured_heroes() {
        assert!(custom_start(100, 4) < custom_start(3000, 0));
        assert!(custom_start(600, 1) > custom_start(600, 3));
        for (id, measured) in HERO_START.iter().filter(|(id, _)| *id != "guan-yu") {
            let hero = persona::builtin_by_id(id).unwrap();
            let fitted = custom_start(hero.think_ms, hero.blunder);
            assert!(
                (fitted - measured).abs() <= 120.0,
                "{id}: fitted {fitted} vs measured {measured}"
            );
        }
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
