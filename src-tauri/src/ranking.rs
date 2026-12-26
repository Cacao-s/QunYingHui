use std::collections::HashMap;

use rusqlite::Connection;
use serde::Serialize;

use crate::engine::board::material_after;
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
pub const SURRENDER_BURDEN: f64 = 1.15;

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

#[derive(Debug, Clone, Serialize)]
pub struct GameScore {
    pub game_id: i64,
    pub user_id: i64,
    pub user_name: String,
    pub opponent_name: String,
    pub seat_name: Option<String>,
    pub kind: &'static str,
    pub player_color: i8,
    pub result: String,
    pub reason: String,
    pub score: i32,
    pub hand_share: Option<f64>,
    pub ended_at: String,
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

pub fn burden(hero: &persona::Persona) -> f64 {
    if hero.surrender_checks > 0 {
        SURRENDER_BURDEN
    } else {
        1.0
    }
}

pub fn seat_score(base: f64, burden: f64, hand_share: f64) -> f64 {
    let scaled = if base > 0.0 {
        base * burden
    } else {
        base / burden
    };
    scaled * hand_share
}

pub fn hand_share(game: &store::FinishedGame) -> f64 {
    let first = if game.player_color == crate::engine::board::RED {
        0
    } else {
        1
    };
    let ours = (game.moves.len() + 1 - first) / 2;
    if ours == 0 {
        return 0.0;
    }
    let hand = game
        .hand_plies
        .iter()
        .filter(|&&p| p < game.moves.len() && p % 2 == first)
        .count();
    hand.min(ours) as f64 / ours as f64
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
    pub unranked: HashMap<i64, &'static str>,
    pub scores: Vec<GameScore>,
}

impl Chronicle {
    pub fn by_game(&self) -> HashMap<i64, i32> {
        self.scores.iter().map(|s| (s.game_id, s.score)).collect()
    }

    #[cfg(test)]
    fn score_of(&self, game_id: i64) -> Option<i32> {
        self.by_game().get(&game_id).copied()
    }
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
    let mut people: HashMap<String, persona::Persona> = HashMap::new();
    for hero in heroes {
        people.insert(hero.id.clone(), hero.clone());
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
    let mut unranked = HashMap::new();
    let mut scores = Vec::new();
    for game in store::finished_all(conn)? {
        while next_reset < resets.len() && resets[next_reset] <= game.ended_at {
            reset_heroes(&mut entries);
            next_reset += 1;
        }
        let skip = unranked_reason(&game);
        if let Some(reason) = skip {
            unranked.insert(game.id, reason);
        }
        let ours = account_id(game.user_id);
        let theirs = game.opponent_id.clone();
        if !entries.contains_key(&ours) || !entries.contains_key(&theirs) {
            continue;
        }
        let seat = match game.seat.as_deref() {
            Some(id) => match people.get(id) {
                Some(hero) => Some(hero),
                None => continue,
            },
            None => None,
        };
        let outcome = match game.result.as_str() {
            "win" => 1.0,
            "loss" => 0.0,
            _ => 0.5,
        };
        let facts = GameFacts {
            outcome,
            margin: material_after(&game.handicap, &game.moves) * game.player_color as i32,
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
        let mut entry = GameScore {
            game_id: game.id,
            user_id: game.user_id,
            user_name: entries[&ours].0.name.clone(),
            opponent_name: entries[&theirs].0.name.clone(),
            seat_name: seat.map(|h| h.name.clone()),
            kind: skip.unwrap_or("一般"),
            player_color: game.player_color,
            result: game.result.clone(),
            reason: game.reason.clone(),
            score: 0,
            hand_share: None,
            ended_at: game.ended_at.clone(),
        };
        if skip.is_some() {
            let single = match seat {
                Some(hero) => {
                    let share = hand_share(&game);
                    entry.hand_share = Some(share);
                    seat_score(d_ours, burden(hero), share)
                }
                None => d_ours,
            };
            entry.score = single.round() as i32;
            scores.push(entry);
            continue;
        }
        let new_ours = (our_rating + d_ours).max(FLOOR);
        let new_theirs = (their_rating + d_theirs).max(FLOOR);
        let gained = (new_ours - our_rating).round() as i32;
        entry.score = gained;
        scores.push(entry);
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
    scores.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| b.ended_at.cmp(&a.ended_at))
    });
    Ok(Chronicle {
        entries: list,
        unranked,
        scores,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::engine::board::Position;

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
        let clean_gain = compute(&conn).unwrap().score_of(clean).unwrap();
        let conn = db::open_in_memory().unwrap();
        let user = store::create_user(&conn, "甲", None).unwrap();
        let undone = store::create_game(&conn, user, "cao-cao", 1, None).unwrap();
        store::undo_moves(&conn, undone, &[]).unwrap();
        store::finish_game(&conn, undone, &[], "win", "認輸").unwrap();
        let c = compute(&conn).unwrap();
        assert!(!c.unranked.contains_key(&undone));
        assert_eq!(
            c.score_of(undone).unwrap(),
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
        assert_eq!(c.scores.len(), 2);
        assert!(c.scores.iter().all(|g| g.kind != "一般"));
        assert!(c.score_of(branched).unwrap() > 0);
        let cao = c.entries.iter().find(|e| e.id == "cao-cao").unwrap();
        assert_eq!((cao.wins, cao.losses), (0, 0));
        assert_eq!(
            cao.rating,
            hero_start(&persona::builtin_by_id("cao-cao").unwrap()) as i32
        );
    }

    fn opening(plies: usize) -> Vec<u16> {
        let mut pos = Position::start_without(&[]);
        let mut moves = Vec::new();
        for _ in 0..plies {
            let m = pos.legal_moves()[0];
            pos.make(m);
            moves.push(m);
        }
        moves
    }

    #[test]
    fn material_after_a_game_is_what_the_moves_leave() {
        for removed in [vec![], vec![81], vec![1, 7]] {
            let mut pos = Position::start_without(&removed);
            let mut moves = Vec::new();
            for i in 0..200 {
                let legal = pos.legal_moves();
                if legal.is_empty() {
                    break;
                }
                let m = legal[i * 7 % legal.len()];
                pos.make(m);
                moves.push(m);
                assert_eq!(material_after(&removed, &moves), pos.material);
            }
            assert!(moves.len() > 40 && pos.counts != Position::start().counts);
        }
    }

    fn seat_game(conn: &Connection, user: i64, result: &str, hand: &[usize]) -> i64 {
        let g = store::create_game(conn, user, "cao-cao", 1, Some("liu-shan")).unwrap();
        store::set_hand_plies(conn, g, hand).unwrap();
        store::finish_game(conn, g, &opening(4), result, "認輸").unwrap();
        g
    }

    #[test]
    fn commanding_liu_shan_to_beat_cao_cao_outscores_beating_him_alone() {
        let conn = db::open_in_memory().unwrap();
        let user = store::create_user(&conn, "甲", None).unwrap();
        let alone = store::create_game(&conn, user, "cao-cao", 1, None).unwrap();
        store::finish_game(&conn, alone, &opening(4), "win", "認輸").unwrap();
        let alone_gain = compute(&conn).unwrap().score_of(alone).unwrap();

        let conn = db::open_in_memory().unwrap();
        let user = store::create_user(&conn, "甲", None).unwrap();
        let led = seat_game(&conn, user, "win", &[0, 2]);
        let half = seat_game(&conn, user, "win", &[0]);
        let watched = seat_game(&conn, user, "win", &[]);
        let lost = seat_game(&conn, user, "loss", &[0, 2]);
        let c = compute(&conn).unwrap();
        let me = c.entries.iter().find(|e| e.id == account_id(user)).unwrap();
        assert_eq!(me.rating, account_start() as i32);
        let led_gain = c.score_of(led).unwrap();
        assert!(led_gain > alone_gain, "{led_gain} vs {alone_gain}");
        assert_eq!(
            led_gain,
            (alone_gain as f64 * SURRENDER_BURDEN).round() as i32
        );
        assert_eq!(
            c.score_of(half).unwrap(),
            (led_gain as f64 / 2.0).round() as i32
        );
        assert_eq!(c.score_of(watched), Some(0));
        assert!(c.score_of(lost).unwrap() <= 0);
    }

    #[test]
    fn seat_losses_cost_less_and_plain_seats_carry_no_burden() {
        assert!((seat_score(100.0, SURRENDER_BURDEN, 1.0) - 115.0).abs() < 1e-9);
        assert!((seat_score(-23.0, SURRENDER_BURDEN, 1.0) + 20.0).abs() < 1e-9);
        assert_eq!(seat_score(-20.0, 1.0, 0.5), -10.0);
        assert_eq!(
            burden(&persona::builtin_by_id("liu-shan").unwrap()),
            SURRENDER_BURDEN
        );
        assert_eq!(burden(&persona::builtin_by_id("zhuge-liang").unwrap()), 1.0);
    }

    #[test]
    fn undo_drops_hand_marks_past_the_new_end() {
        let conn = db::open_in_memory().unwrap();
        let user = store::create_user(&conn, "甲", None).unwrap();
        let g = store::create_game(&conn, user, "cao-cao", 1, Some("liu-shan")).unwrap();
        store::set_hand_plies(&conn, g, &[0, 2]).unwrap();
        store::undo_moves(&conn, g, &opening(2)).unwrap();
        assert_eq!(store::hand_plies(&conn, g).unwrap(), vec![0]);
    }

    #[test]
    fn handicap_game_changes_the_gain() {
        let conn = db::open_in_memory().unwrap();
        let user = store::create_user(&conn, "甲", None).unwrap();
        let plain = finished(&conn, user, "guan-yu", "win");
        let plain_gain = compute(&conn).unwrap().score_of(plain).unwrap();

        let conn = db::open_in_memory().unwrap();
        let user = store::create_user(&conn, "甲", None).unwrap();
        let given = store::create_game(&conn, user, "guan-yu", 1, None).unwrap();
        store::set_handicap(&conn, given, &[81]).unwrap();
        store::finish_game(&conn, given, &[], "win", "認輸").unwrap();
        let given_gain = compute(&conn).unwrap().score_of(given).unwrap();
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
