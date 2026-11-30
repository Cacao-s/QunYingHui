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

pub fn decide(pos: &mut Position, hero: &Persona, searcher: &mut Searcher, roll: u64) -> Option<Decision> {
    if let Some(m) = book::pick(pos, hero.attack, hero.defense, roll) {
        return Some(Decision { mv: m, resign: false, info: AiInfo { book: true, depth: 0, score: 0, nodes: 0 } });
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
    Some(Decision { mv, resign, info: AiInfo { book: false, depth, score, nodes } })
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
            let d = decide(&mut pos, &Persona { calc: 2, ..hero.clone() }, &mut searcher, roll).unwrap();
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
        assert!(decide(&mut Position::from_board(sq, BLACK), &liu, &mut searcher, 1).unwrap().resign);
        assert!(!decide(&mut Position::from_board(sq, BLACK), &Persona { calc: 2, ..cao }, &mut searcher, 1).unwrap().resign);
    }
}

