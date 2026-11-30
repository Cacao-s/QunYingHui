use std::collections::HashMap;
use std::sync::OnceLock;

use super::board::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flavor {
    Attack,
    Solid,
}

const LINES: &[(Flavor, &str, &str)] = &[
    (
        Flavor::Attack,
        "中炮對屏風馬",
        "h2e2 h9g7 h0g2 b9c7 i0h0 i9h9 c3c4 g6g5 b0c2",
    ),
    (
        Flavor::Attack,
        "中炮對順炮",
        "h2e2 h7e7 h0g2 h9g7 i0h0 i9h9",
    ),
    (
        Flavor::Attack,
        "中炮對列炮",
        "h2e2 b7e7 h0g2 b9c7 i0h0 a9b9",
    ),
    (
        Flavor::Attack,
        "中炮對反宮馬",
        "h2e2 b9c7 h0g2 h7f7 i0h0 h9g7",
    ),
    (
        Flavor::Attack,
        "中炮對左三步虎",
        "h2e2 h9g7 h0g2 h7i7 i0h0 i9h9",
    ),
    (Flavor::Solid, "飛相局", "c0e2 c6c5 b0c2 b9c7"),
    (Flavor::Solid, "仙人指路對卒底炮", "c3c4 b7c7 b0c2"),
    (Flavor::Solid, "仙人指路對兵局", "c3c4 c6c5"),
    (Flavor::Solid, "起馬局", "b0c2 g6g5"),
    (Flavor::Solid, "過宮炮", "h2d2 h9g7 h0g2"),
];

pub fn parse_iccs(text: &str) -> Option<Move> {
    let b = text.as_bytes();
    if b.len() != 4 {
        return None;
    }
    let square = |file: u8, rank: u8| -> Option<usize> {
        let c = file.checked_sub(b'a')? as usize;
        let rank = rank.checked_sub(b'0')? as usize;
        (c < 9 && rank < 10).then(|| (9 - rank) * 9 + c)
    };
    Some(mv(square(b[0], b[1])?, square(b[2], b[3])?))
}

fn table() -> &'static HashMap<u64, Vec<(Move, Flavor)>> {
    static TABLE: OnceLock<HashMap<u64, Vec<(Move, Flavor)>>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table: HashMap<u64, Vec<(Move, Flavor)>> = HashMap::new();
        for &(flavor, _, line) in LINES {
            let mut pos = Position::start();
            for token in line.split_whitespace() {
                let Some(m) = parse_iccs(token) else { break };
                if !pos.legal_moves().contains(&m) {
                    break;
                }
                let entries = table.entry(pos.hash).or_default();
                if !entries.contains(&(m, flavor)) {
                    entries.push((m, flavor));
                }
                pos.make(m);
            }
        }
        table
    })
}

pub fn pick(pos: &Position, attack: u8, defense: u8, roll: u64) -> Option<Move> {
    let entries = table().get(&pos.hash)?;
    let weight = |flavor: Flavor| {
        let stars = match flavor {
            Flavor::Attack => attack,
            Flavor::Solid => defense,
        } as u64;
        stars * stars + 1
    };
    let total: u64 = entries.iter().map(|&(_, f)| weight(f)).sum();
    let mut target = roll % total;
    for &(m, flavor) in entries {
        let w = weight(flavor);
        if target < w {
            return Some(m);
        }
        target -= w;
    }
    entries.last().map(|&(m, _)| m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_book_line_is_legal() {
        for &(_, name, line) in LINES {
            let mut pos = Position::start();
            for token in line.split_whitespace() {
                let m = parse_iccs(token).unwrap_or_else(|| panic!("{name}: bad token {token}"));
                assert!(pos.legal_moves().contains(&m), "{name}: {token} is illegal");
                pos.make(m);
            }
        }
    }

    #[test]
    fn parses_iccs_coordinates() {
        assert_eq!(parse_iccs("h2e2"), Some(mv(70, 67)));
        assert_eq!(parse_iccs("h9g7"), Some(mv(7, 24)));
        assert_eq!(parse_iccs("z9a0"), None);
    }

    #[test]
    fn opening_move_comes_from_the_book_and_varies() {
        let pos = Position::start();
        let mut seen = std::collections::HashSet::new();
        for roll in 0..200 {
            let m = pick(&pos, 5, 5, roll).expect("start position is in the book");
            assert!(table()[&pos.hash].iter().any(|&(e, _)| e == m));
            seen.insert(m);
        }
        assert!(seen.len() >= 3);
    }

    #[test]
    fn attacker_prefers_central_cannon() {
        let pos = Position::start();
        let central = parse_iccs("h2e2").unwrap();
        let hits = (0..1000)
            .filter(|&roll| pick(&pos, 5, 1, roll) == Some(central))
            .count();
        assert!(hits > 600, "central cannon picked {hits}/1000");
    }

    #[test]
    fn transposed_position_is_found() {
        let mut pos = Position::start();
        for token in ["h0g2", "h9g7", "h2e2"] {
            pos.make(parse_iccs(token).unwrap());
        }
        assert!(pick(&pos, 3, 3, 0).is_some());
    }

    #[test]
    fn leaves_the_book_after_unknown_move() {
        let mut pos = Position::start();
        pos.make(parse_iccs("a3a4").unwrap());
        assert_eq!(pick(&pos, 5, 5, 0), None);
    }
}
