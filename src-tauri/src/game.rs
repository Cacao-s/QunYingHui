use crate::engine::board::*;
use crate::engine::notation;
use crate::models::{AiInfo, GameRow, GameView, MoveView};
use crate::store::Res;

pub struct Ending {
    pub winner: i8,
    pub reason: &'static str,
}

pub fn replay(moves: &[u16]) -> Res<Position> {
    let mut pos = Position::start();
    for &m in moves {
        if !pos.legal_moves().contains(&m) {
            return Err("棋譜資料毀損，無法還原這盤棋".into());
        }
        pos.make(m);
    }
    Ok(pos)
}

pub fn ending(pos: &mut Position) -> Option<Ending> {
    if pos.legal_moves().is_empty() {
        let reason = if pos.in_check() { "將死" } else { "困斃" };
        return Some(Ending { winner: -pos.turn, reason });
    }
    if pos.repetition_count() >= 3 {
        return Some(Ending { winner: 0, reason: "同一局面重複三次" });
    }
    if pos.plies_since_capture() >= 120 {
        return Some(Ending { winner: 0, reason: "六十回合未吃子" });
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

pub fn view(row: &GameRow, finished: Option<(&str, &str)>, ai: Option<AiInfo>) -> Res<GameView> {
    let mut pos = Position::start();
    let mut moves = Vec::with_capacity(row.moves.len());
    for &m in &row.moves {
        moves.push(MoveView { from: from_sq(m), to: to_sq(m), text: notation::chinese(&pos, m) });
        pos.make(m);
    }
    let check_square = pos.in_check().then(|| pos.kings[side_index(pos.turn)]);
    let legal = if finished.is_some() || pos.turn != row.player_color {
        Vec::new()
    } else {
        pos.legal_moves().into_iter().map(|m| [from_sq(m), to_sq(m)]).collect()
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
        ai,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_moves_made_by_player() {
        let row = |color, n| GameRow { id: 1, opponent_id: "x".into(), player_color: color, moves: vec![0; n] };
        assert_eq!(player_moves(&row(RED, 0)), 0);
        assert_eq!(player_moves(&row(RED, 1)), 1);
        assert_eq!(player_moves(&row(BLACK, 1)), 0);
        assert_eq!(player_moves(&row(BLACK, 2)), 1);
    }

    #[test]
    fn replay_rejects_illegal_history() {
        assert!(replay(&[mv(0, 1)]).is_err());
        assert!(replay(&[mv(70, 67)]).is_ok());
    }
}
