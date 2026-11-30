use crate::engine::board::{Move, Position};
use crate::engine::book;
use crate::engine::search::Searcher;
use crate::models::AiInfo;
use crate::persona::Persona;

pub struct Decision {
    pub mv: Move,
    pub resign: bool,
    pub info: AiInfo,
}

pub fn decide(
    pos: &mut Position,
    hero: &Persona,
    searcher: &mut Searcher,
    roll: u64,
) -> Option<Decision> {
    if let Some(m) = book::pick(pos, hero.attack, hero.defense, roll) {
        return Some(Decision {
            mv: m,
            resign: false,
            info: AiInfo {
                book: true,
                depth: 0,
                score: 0,
                nodes: 0,
            },
        });
    }

    let ahead_by = pos.material * pos.turn as i32;
    let tolerance = hero.tolerance(ahead_by);
    let (mv, score, depth, nodes) = if tolerance == 0 {
        let result = searcher.think(pos, hero.style(), hero.think_time(), 64);
        (result.mv?, result.score, result.depth, result.nodes)
    } else {
        let (ranked, depth) = searcher.rank_root(pos, hero.style(), hero.think_time(), 64);
        let best = ranked.first()?.1;
        let floor = best - tolerance;
        let candidates: Vec<&(Move, i32)> = ranked.iter().filter(|(_, s)| *s >= floor).collect();
        let pick = candidates[(roll % candidates.len() as u64) as usize];
        (pick.0, pick.1, depth, searcher.nodes())
    };

    let resign = hero.resign_at.is_some_and(|limit| score < -limit);
    Some(Decision {
        mv,
        resign,
        info: AiInfo {
            book: false,
            depth,
            score,
            nodes,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::board::*;
    use crate::persona::builtin_by_id;

    fn hanging_rook_position() -> Position {
        let mut sq = [0i8; 90];
        sq[4] = -KING;
        sq[13] = -ADVISOR;
        sq[85] = KING;
        sq[81] = ROOK;
        sq[78] = CANNON;
        sq[36] = -ROOK;
        Position::from_board(sq, RED)
    }

    #[test]
    fn careful_hero_always_takes_the_free_rook() {
        let hero = builtin_by_id("sima-yi").unwrap();
        let mut searcher = Searcher::new(16);
        for roll in 0..5 {
            let mut pos = hanging_rook_position();
            let d = decide(
                &mut pos,
                &Persona {
                    calc: 2,
                    ..hero.clone()
                },
                &mut searcher,
                roll,
            )
            .unwrap();
            assert_eq!(d.mv, mv(81, 36));
        }
    }

    #[test]
    fn blundering_hero_sometimes_misses_a_loose_pawn() {
        let hero = builtin_by_id("liu-shan").unwrap();
        let mut searcher = Searcher::new(16);
        let misses = (0..20)
            .filter(|&roll| {
                let mut sq = [0i8; 90];
                sq[4] = -KING;
                sq[3] = -ADVISOR;
                sq[5] = -ADVISOR;
                sq[2] = -BISHOP;
                sq[6] = -BISHOP;
                sq[84] = KING;
                sq[81] = ROOK;
                sq[45] = -PAWN;
                let mut pos = Position::from_board(sq, RED);
                decide(&mut pos, &hero, &mut searcher, roll).unwrap().mv != mv(81, 45)
            })
            .count();
        assert!(misses > 0);
    }

    fn duel(stronger: &Persona, weaker: &Persona, stronger_red: bool, seed: u64) -> f64 {
        let mut pos = Position::start();
        let mut searchers = [Searcher::new(18), Searcher::new(18)];
        let mut roll = seed;
        for _ in 0..240 {
            let red_to_move = pos.turn == RED;
            let hero = if red_to_move == stronger_red {
                stronger
            } else {
                weaker
            };
            let stronger_to_move = red_to_move == stronger_red;
            if pos.legal_moves().is_empty() {
                return if stronger_to_move { 0.0 } else { 1.0 };
            }
            if let Some(since) = pos.repeated_since(2) {
                return match pos.repetition_verdict(since) {
                    RepVerdict::Draw => 0.5,
                    RepVerdict::Loses { side, .. } => {
                        if (side == RED) == stronger_red {
                            0.0
                        } else {
                            1.0
                        }
                    }
                };
            }
            if pos.plies_since_capture() >= 120 {
                return 0.5;
            }
            roll = roll
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let searcher = &mut searchers[side_index(pos.turn)];
            let d = decide(&mut pos, hero, searcher, roll >> 11).expect("legal move exists");
            if d.resign {
                return if stronger_to_move { 0.0 } else { 1.0 };
            }
            pos.make(d.mv);
        }
        let lead = pos.material * if stronger_red { 1 } else { -1 };
        if lead > 300 {
            1.0
        } else if lead < -300 {
            0.0
        } else {
            0.5
        }
    }

    #[test]
    #[ignore]
    fn calibrate_hero_ratings() {
        let games: u64 = std::env::var("QYH_GAMES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(24);
        let scale: u64 = std::env::var("QYH_SCALE")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(10);
        let heroes: Vec<Persona> = crate::persona::builtins()
            .into_iter()
            .map(|p| Persona {
                think_ms: (p.think_ms / scale).max(10),
                ..p
            })
            .collect();
        let mut rating = 0.0;
        println!("{} {:.0}", heroes[0].name, rating);
        for pair in heroes.windows(2) {
            let (weaker, stronger) = (pair[0].clone(), pair[1].clone());
            let threads = 8u64;
            let handles: Vec<_> = (0..threads)
                .map(|t| {
                    let (weaker, stronger) = (weaker.clone(), stronger.clone());
                    std::thread::spawn(move || {
                        let mut sum = 0.0;
                        let mut g = t;
                        while g < games {
                            sum += duel(&stronger, &weaker, g % 2 == 0, g * 7919 + 17);
                            g += threads;
                        }
                        sum
                    })
                })
                .collect();
            let score = handles
                .into_iter()
                .map(|h| h.join().expect("thread"))
                .sum::<f64>()
                / games as f64;
            let clamped = score.clamp(0.04, 0.96);
            let diff = 1000.0 * (clamped / (1.0 - clamped)).log10();
            rating += diff;
            println!(
                "{} vs {}: stronger scores {:.3} -> +{:.0}, {} {:.0}",
                stronger.name, weaker.name, score, diff, stronger.name, rating
            );
        }
    }

    #[test]
    fn liu_shan_resigns_when_far_behind_but_cao_cao_does_not() {
        let mut sq = [0i8; 90];
        sq[4] = -KING;
        sq[84] = KING;
        sq[81] = ROOK;
        sq[72] = ROOK;
        sq[9] = -PAWN;
        let liu = builtin_by_id("liu-shan").unwrap();
        let cao = builtin_by_id("cao-cao").unwrap();
        let mut searcher = Searcher::new(16);
        assert!(
            decide(&mut Position::from_board(sq, BLACK), &liu, &mut searcher, 1)
                .unwrap()
                .resign
        );
        assert!(
            !decide(
                &mut Position::from_board(sq, BLACK),
                &Persona { calc: 2, ..cao },
                &mut searcher,
                1
            )
            .unwrap()
            .resign
        );
    }
}
