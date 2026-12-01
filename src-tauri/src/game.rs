use crate::engine::board::*;
use crate::engine::notation;
use crate::models::{AiInfo, GameRow, GameView, MoveView};
use crate::store::Res;

pub struct Ending {
    pub winner: i8,
    pub reason: &'static str,
}

pub fn validate_handicap(squares: &[usize]) -> Res<Option<i8>> {
    let mut side = None;
    for (i, &s) in squares.iter().enumerate() {
        if s >= 90 || squares[..i].contains(&s) {
            return Err("讓子設定不正確".into());
        }
        let p = START[s];
        if p == 0 || p.abs() == KING {
            return Err("帥（將）不能讓".into());
        }
        if *side.get_or_insert(p.signum()) != p.signum() {
            return Err("只能由一方讓子".into());
        }
    }
    Ok(side)
}

pub fn handicap_side(squares: &[usize]) -> Option<i8> {
    squares
        .first()
        .map(|&s| START[s].signum())
        .filter(|&side| side != 0)
}

pub fn replay(handicap: &[usize], moves: &[u16]) -> Res<Position> {
    let mut pos = Position::start_without(handicap);
    for &m in moves {
        if !pos.legal_moves().contains(&m) {
            return Err("棋譜資料毀損，無法還原這盤棋".into());
        }
        pos.make(m);
    }
    Ok(pos)
}

pub struct CheckTally {
    pub checks: [u32; 2],
    pub scared: [u32; 2],
}

impl CheckTally {
    fn new() -> Self {
        CheckTally {
            checks: [0; 2],
            scared: [0; 2],
        }
    }

    fn record(&mut self, pos: &Position) {
        if pos.in_check() {
            let side = side_index(pos.turn);
            self.checks[side] += 1;
            if pos.material * pos.turn as i32 <= 0 {
                self.scared[side] += 1;
            }
        }
    }
}

pub fn check_tally(handicap: &[usize], moves: &[u16]) -> Res<CheckTally> {
    let mut pos = Position::start_without(handicap);
    let mut tally = CheckTally::new();
    for &m in moves {
        if !pos.legal_moves().contains(&m) {
            return Err("棋譜資料毀損，無法還原這盤棋".into());
        }
        pos.make(m);
        tally.record(&pos);
    }
    Ok(tally)
}

pub fn ending(pos: &mut Position) -> Option<Ending> {
    if pos.legal_moves().is_empty() {
        let reason = if pos.in_check() { "將死" } else { "困斃" };
        return Some(Ending {
            winner: -pos.turn,
            reason,
        });
    }
    if let Some(since) = pos.repeated_since(2) {
        return Some(match pos.repetition_verdict(since) {
            RepVerdict::Draw => Ending {
                winner: 0,
                reason: "同一局面重複三次",
            },
            RepVerdict::Loses { side, kind } => Ending {
                winner: -side,
                reason: match kind {
                    Violation::Check => "長將判負",
                    Violation::Chase => "長捉判負",
                    Violation::Mixed => "一將一捉判負",
                },
            },
        });
    }
    if pos.plies_since_capture() >= 120 {
        return Some(Ending {
            winner: 0,
            reason: "六十回合未吃子",
        });
    }
    None
}

pub fn result_for(player_color: i8, winner: i8) -> &'static str {
    if winner == 0 {
        "draw"
    } else if winner == player_color {
        "win"
    } else {
        "loss"
    }
}

pub fn player_moves(row: &GameRow) -> usize {
    let first = if row.player_color == RED { 0 } else { 1 };
    (row.moves.len() + 1 - first) / 2
}

pub fn can_undo(row: &GameRow) -> bool {
    let players_turn = (row.moves.len() % 2 == 0) == (row.player_color == RED);
    players_turn && player_moves(row) > 0
}

pub fn view(row: &GameRow, finished: Option<(&str, &str)>, ai: Option<AiInfo>) -> Res<GameView> {
    let mut pos = Position::start_without(&row.handicap);
    let mut moves = Vec::with_capacity(row.moves.len());
    let mut tally = CheckTally::new();
    for &m in &row.moves {
        let text = notation::chinese(&pos, m);
        pos.make(m);
        tally.record(&pos);
        moves.push(MoveView {
            from: from_sq(m),
            to: to_sq(m),
            text,
            check: pos.in_check(),
        });
    }
    let check_square = pos.in_check().then(|| pos.kings[side_index(pos.turn)]);
    let legal = if finished.is_some() || pos.turn != row.player_color {
        Vec::new()
    } else {
        pos.legal_moves()
            .into_iter()
            .map(|m| [from_sq(m), to_sq(m)])
            .collect()
    };
    Ok(GameView {
        id: row.id,
        opponent_id: row.opponent_id.clone(),
        player_color: row.player_color,
        board: pos.sq.to_vec(),
        turn: pos.turn,
        moves,
        legal,
        check_square,
        finished: finished.is_some(),
        result: finished.map(|(r, _)| r.to_string()),
        reason: finished.map(|(_, r)| r.to_string()),
        ai_turn: finished.is_none() && pos.turn != row.player_color,
        seat: row.seat.clone(),
        handicap: row.handicap.clone(),
        ranked: row.ranked,
        can_undo: finished.is_none() && can_undo(row),
        undo_count: row.undo_count,
        ai,
        line: None,
        checks: tally.checks,
        scared: tally.scared,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scared_checks_only_count_when_not_ahead() {
        let mut sq = [0i8; 90];
        sq[4] = -KING;
        sq[84] = KING;
        sq[40] = ROOK;
        let mut tally = CheckTally::new();
        tally.record(&Position::from_board(sq, BLACK));
        assert_eq!((tally.checks, tally.scared), ([0, 1], [0, 1]));
        sq[0] = -ROOK;
        sq[8] = -ROOK;
        tally.record(&Position::from_board(sq, BLACK));
        assert_eq!((tally.checks, tally.scared), ([0, 2], [0, 1]));
        tally.record(&Position::from_board(sq, RED));
        assert_eq!(tally.checks, [0, 2]);
    }

    #[test]
    fn counts_moves_made_by_player() {
        let row = |color, n| GameRow {
            id: 1,
            opponent_id: "x".into(),
            player_color: color,
            moves: vec![0; n],
            undo_count: 0,
            mood: 0,
            seat: None,
            handicap: Vec::new(),
            ranked: true,
        };
        assert_eq!(player_moves(&row(RED, 0)), 0);
        assert_eq!(player_moves(&row(RED, 1)), 1);
        assert_eq!(player_moves(&row(BLACK, 1)), 0);
        assert_eq!(player_moves(&row(BLACK, 2)), 1);
    }

    #[test]
    fn undo_only_on_players_turn_after_a_player_move() {
        let row = |color, n| GameRow {
            id: 1,
            opponent_id: "x".into(),
            player_color: color,
            moves: vec![0; n],
            undo_count: 0,
            mood: 0,
            seat: None,
            handicap: Vec::new(),
            ranked: true,
        };
        assert!(!can_undo(&row(RED, 0)));
        assert!(!can_undo(&row(RED, 1)));
        assert!(can_undo(&row(RED, 2)));
        assert!(!can_undo(&row(BLACK, 1)));
        assert!(!can_undo(&row(BLACK, 2)));
        assert!(can_undo(&row(BLACK, 3)));
    }

    #[test]
    fn replay_rejects_illegal_history() {
        assert!(replay(&[], &[mv(0, 1)]).is_err());
        assert!(replay(&[], &[mv(70, 67)]).is_ok());
    }

    #[test]
    fn handicap_rules() {
        assert_eq!(validate_handicap(&[81]).unwrap(), Some(RED));
        assert_eq!(validate_handicap(&[]).unwrap(), None);
        assert!(validate_handicap(&[85]).is_err());
        assert!(validate_handicap(&[81, 0]).is_err());
        assert!(validate_handicap(&[81, 81]).is_err());
        assert!(validate_handicap(&[40]).is_err());
        assert_eq!(handicap_side(&[1]), Some(BLACK));
        let pos = replay(&[81], &[mv(70, 67)]).unwrap();
        assert_eq!(pos.sq[81], 0);
    }
}
