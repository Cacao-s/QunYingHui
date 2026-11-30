use std::time::Duration;

use super::board::*;
use super::book;
use super::search::{Searcher, Style, MATE, WIN};

pub struct MatchResult {
    pub wins: u32,
    pub draws: u32,
    pub losses: u32,
    pub early_cannon_raids: [u32; 2],
}

fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn is_cannon_raid(pos: &Position, m: Move) -> bool {
    let p = pos.sq[from_sq(m)];
    p.abs() == CANNON
        && crossed_river(row(to_sq(m)), p.signum())
        && !crossed_river(row(from_sq(m)), p.signum())
}

pub fn play_game(styles: [Style; 2], ms: u64, seed: u64) -> (i8, [u32; 2]) {
    let mut pos = Position::start();
    let mut searchers = [Searcher::new(18), Searcher::new(18)];
    let mut raids = [0u32; 2];
    for ply in 0..240u64 {
        let side = side_index(pos.turn);
        if pos.legal_moves().is_empty() {
            return (-pos.turn, raids);
        }
        if let Some(since) = pos.repeated_since(2) {
            return match pos.repetition_verdict(since) {
                RepVerdict::Draw => (0, raids),
                RepVerdict::Loses { side, .. } => (-side, raids),
            };
        }
        if pos.plies_since_capture() >= 120 {
            return (0, raids);
        }
        let m = match book::pick(&pos, 3, 3, mix(seed ^ ply)) {
            Some(m) => m,
            None => {
                let r =
                    searchers[side].think(&mut pos, styles[side], Duration::from_millis(ms), 64);
                if r.score.abs() >= WIN && r.score.abs() <= MATE && ply > 200 {
                    return (if r.score > 0 { pos.turn } else { -pos.turn }, raids);
                }
                r.mv.expect("legal move exists")
            }
        };
        if ply < 20 && is_cannon_raid(&pos, m) {
            raids[side] += 1;
        }
        pos.make(m);
    }
    let lead = pos.material;
    (
        if lead > 300 {
            RED
        } else if lead < -300 {
            BLACK
        } else {
            0
        },
        raids,
    )
}

pub fn run_match(a: Style, b: Style, games: u32, ms: u64, threads: u32) -> MatchResult {
    let handles: Vec<_> = (0..threads)
        .map(|t| {
            std::thread::spawn(move || {
                let mut out = (0u32, 0u32, 0u32, [0u32; 2]);
                let mut g = t;
                while g < games {
                    let a_is_red = g % 2 == 0;
                    let styles = if a_is_red { [a, b] } else { [b, a] };
                    let (winner, raids) = play_game(styles, ms, mix(g as u64 + 7));
                    let a_side = if a_is_red { RED } else { BLACK };
                    match winner {
                        0 => out.1 += 1,
                        w if w == a_side => out.0 += 1,
                        _ => out.2 += 1,
                    }
                    let (ai, bi) = if a_is_red { (0, 1) } else { (1, 0) };
                    out.3[0] += raids[ai];
                    out.3[1] += raids[bi];
                    g += threads;
                }
                out
            })
        })
        .collect();
    let mut result = MatchResult {
        wins: 0,
        draws: 0,
        losses: 0,
        early_cannon_raids: [0; 2],
    };
    for h in handles {
        let (w, d, l, r) = h.join().expect("match thread");
        result.wins += w;
        result.draws += d;
        result.losses += l;
        result.early_cannon_raids[0] += r[0];
        result.early_cannon_raids[1] += r[1];
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(label: &str, a: Style, b: Style) {
        let games = std::env::var("QYH_GAMES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(40);
        let ms = std::env::var("QYH_MS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(150);
        let r = run_match(a, b, games, ms, 8);
        println!(
            "{label}: A {}W {}D {}L  (games {games}, {ms}ms)  early cannon raids A {} B {}",
            r.wins, r.draws, r.losses, r.early_cannon_raids[0], r.early_cannon_raids[1]
        );
    }

    #[test]
    #[ignore]
    fn cao_style_vs_neutral() {
        let cao = Style {
            attack: 70,
            defense: 70,
            contempt: 20,
            quiesce: true,
            ..Style::default()
        };
        report("cao(70/70) vs neutral", cao, Style::default());
    }

    #[test]
    #[ignore]
    fn sima_style_vs_neutral() {
        let sima = Style {
            attack: 28,
            defense: 70,
            contempt: -20,
            quiesce: true,
            ..Style::default()
        };
        report("sima(28/70) vs neutral", sima, Style::default());
    }

    #[test]
    #[ignore]
    fn attack_only_vs_neutral() {
        let att = Style {
            attack: 70,
            defense: 0,
            contempt: 0,
            quiesce: true,
            ..Style::default()
        };
        report("attack70 vs neutral", att, Style::default());
    }

    #[test]
    #[ignore]
    fn style_search_speed() {
        for (label, style) in [
            ("neutral", Style::default()),
            (
                "styled",
                Style {
                    attack: 10,
                    defense: 10,
                    contempt: 0,
                    quiesce: true,
                    ..Style::default()
                },
            ),
        ] {
            let mut pos = Position::start();
            pos.make(book::parse_iccs("h2e2").unwrap());
            pos.make(book::parse_iccs("h9g7").unwrap());
            let mut s = Searcher::new(20);
            let started = std::time::Instant::now();
            let r = s.think(&mut pos, style, Duration::from_secs(120), 11);
            let ms = started.elapsed().as_millis().max(1);
            println!(
                "{label}: depth {} nodes {} time {}ms nps {}k",
                r.depth,
                r.nodes,
                ms,
                r.nodes as u128 / ms
            );
        }
    }

    #[test]
    #[ignore]
    fn custom_style_vs_neutral() {
        let get = |k: &str, d: i32| {
            std::env::var(k)
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(d)
        };
        let style = Style {
            attack: get("QYH_ATK", 25),
            defense: get("QYH_DEF", 25),
            contempt: get("QYH_CON", 0),
            quiesce: true,
            trade: get("QYH_TRADE", 0),
            favorite: get("QYH_FAV", 0) as i8,
        };
        report(
            &format!(
                "custom({}/{}/{}) vs neutral",
                style.attack, style.defense, style.contempt
            ),
            style,
            Style::default(),
        );
    }

    fn handicap_game(removed: &[usize], ms: u64, seed: u64) -> i8 {
        let mut pos = Position::start_without(removed);
        let mut searchers = [Searcher::new(18), Searcher::new(18)];
        let mut rng = mix(seed);
        for ply in 0..240u64 {
            let side = side_index(pos.turn);
            let legal = pos.legal_moves();
            if legal.is_empty() {
                return -pos.turn;
            }
            if let Some(since) = pos.repeated_since(2) {
                return match pos.repetition_verdict(since) {
                    RepVerdict::Draw => 0,
                    RepVerdict::Loses { side, .. } => -side,
                };
            }
            if pos.plies_since_capture() >= 120 {
                return 0;
            }
            let m = if ply < 2 {
                rng = mix(rng);
                legal[(rng % legal.len() as u64) as usize]
            } else {
                searchers[side]
                    .think(&mut pos, Style::default(), Duration::from_millis(ms), 64)
                    .mv
                    .expect("legal")
            };
            pos.make(m);
        }
        let lead = pos.material;
        if lead > 300 {
            RED
        } else if lead < -300 {
            BLACK
        } else {
            0
        }
    }

    fn receiver_score(removed: &[usize], games: u32, ms: u64) -> f64 {
        let giver = START[removed[0]].signum();
        let removed = removed.to_vec();
        let threads = 8;
        let handles: Vec<_> = (0..threads)
            .map(|t| {
                let removed = removed.clone();
                std::thread::spawn(move || {
                    let mut score = 0.0;
                    let mut g = t;
                    while g < games {
                        let winner = handicap_game(&removed, ms, g as u64 * 7919 + 13);
                        score += if winner == 0 {
                            0.5
                        } else if winner == giver {
                            0.0
                        } else {
                            1.0
                        };
                        g += threads;
                    }
                    score
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("thread"))
            .sum::<f64>()
            / games as f64
    }

    #[test]
    #[ignore]
    fn measure_handicap_value() {
        let games = std::env::var("QYH_GAMES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(32);
        let ms = std::env::var("QYH_MS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(100);
        let which = std::env::var("QYH_SET").unwrap_or_default();
        let sets: Vec<(&str, Vec<usize>)> = if which == "2" {
            vec![
                ("單炮", vec![70]),
                ("雙士", vec![84, 86]),
                ("單象", vec![83]),
                ("雙兵", vec![54, 56]),
                ("單兵", vec![58]),
            ]
        } else {
            vec![
                ("單車", vec![81usize]),
                ("單馬", vec![82]),
                ("雙兵", vec![54, 56]),
            ]
        };
        for (label, removed) in sets {
            let s = receiver_score(&removed, games, ms);
            let clamped = s.clamp(0.025, 0.975);
            let diff = 1000.0 * (clamped / (1.0 - clamped)).log10();
            println!("{label}: receiver score {:.3} over {games} games ({ms}ms) -> about {diff:.0} rating points", s);
        }
    }

    #[test]
    fn a_short_game_finishes() {
        let (winner, _) = play_game([Style::default(), Style::default()], 5, 1);
        assert!((-1..=1).contains(&winner));
    }
}
