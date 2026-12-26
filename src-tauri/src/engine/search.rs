use std::time::{Duration, Instant};

use super::board::*;

pub const MATE: i32 = 30000;
pub const WIN: i32 = MATE - 256;
const INF: i32 = 32000;
const MAX_PLY: usize = 96;
const TEMPO: i32 = 4;

const EXACT: u8 = 1;
const LOWER: u8 = 2;
const UPPER: u8 = 3;

const ORDER_VALUE: [i32; 8] = [0, 10000, 120, 120, 400, 900, 450, 80];

#[derive(Clone, Copy, Debug)]
pub struct Style {
    pub attack: i32,
    pub defense: i32,
    pub contempt: i32,
    pub quiesce: bool,
    pub favorite: i8,
    pub trade: i32,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            attack: 0,
            defense: 0,
            contempt: 0,
            quiesce: true,
            favorite: 0,
            trade: 0,
        }
    }
}

pub const FAVOR_BONUS: i32 = 30;
const FULL_PIECES: i32 = 2
    * 2
    * (VALUE[ROOK as usize]
        + VALUE[CANNON as usize]
        + VALUE[KNIGHT as usize]
        + VALUE[ADVISOR as usize]
        + VALUE[BISHOP as usize]);

pub fn flavor_terms(pos: &Position, style: &Style) -> i32 {
    let mut score = 0;
    if style.favorite != 0 {
        let k = style.favorite as usize;
        score += (pos.counts[0][k] as i32 - pos.counts[1][k] as i32) * FAVOR_BONUS;
    }
    if style.trade != 0 {
        let remaining: i32 = [ROOK, CANNON, KNIGHT, ADVISOR, BISHOP]
            .iter()
            .map(|&t| {
                (pos.counts[0][t as usize] as i32 + pos.counts[1][t as usize] as i32)
                    * VALUE[t as usize]
            })
            .sum();
        let simplified = (FULL_PIECES - remaining).max(0);
        score += pos.material * simplified / FULL_PIECES * style.trade / 10;
    }
    score
}

#[derive(Clone, Copy, Debug)]
pub struct SearchResult {
    pub mv: Option<Move>,
    pub score: i32,
    pub depth: i32,
    pub nodes: u64,
}

#[derive(Clone, Copy, Default)]
struct TtEntry {
    key: u64,
    mv: Move,
    score: i16,
    depth: i8,
    flag: u8,
}

pub struct Searcher {
    tt: Vec<TtEntry>,
    mask: usize,
    killers: [[Move; 2]; MAX_PLY],
    history: Vec<i32>,
    nodes: u64,
    deadline: Instant,
    stopped: bool,
    root_best: Move,
    root_side: i8,
    style: Style,
}

fn score_to_tt(score: i32, ply: usize) -> i32 {
    if score > WIN {
        score + ply as i32
    } else if score < -WIN {
        score - ply as i32
    } else {
        score
    }
}

fn score_from_tt(score: i32, ply: usize) -> i32 {
    if score > WIN {
        score - ply as i32
    } else if score < -WIN {
        score + ply as i32
    } else {
        score
    }
}

impl Searcher {
    pub fn new(tt_bits: u32) -> Self {
        let size = 1usize << tt_bits;
        Self {
            tt: vec![TtEntry::default(); size],
            mask: size - 1,
            killers: [[0; 2]; MAX_PLY],
            history: vec![0; 90 * 90],
            nodes: 0,
            deadline: Instant::now(),
            stopped: false,
            root_best: 0,
            root_side: RED,
            style: Style::default(),
        }
    }

    pub fn for_play() -> Self {
        Self::new(20)
    }

    pub fn think(
        &mut self,
        pos: &mut Position,
        style: Style,
        time: Duration,
        max_depth: i32,
    ) -> SearchResult {
        let start = Instant::now();
        self.style = style;
        self.root_side = pos.turn;
        self.nodes = 0;
        self.stopped = false;
        self.deadline = start + time;
        self.killers = [[0; 2]; MAX_PLY];
        self.history.iter_mut().for_each(|h| *h /= 4);

        let legal = pos.legal_moves();
        match legal.len() {
            0 => {
                return SearchResult {
                    mv: None,
                    score: -MATE,
                    depth: 0,
                    nodes: 0,
                }
            }
            1 => {
                return SearchResult {
                    mv: Some(legal[0]),
                    score: 0,
                    depth: 0,
                    nodes: 0,
                }
            }
            _ => {}
        }

        let mut best = legal[0];
        let mut score = 0;
        let mut depth_done = 0;
        for depth in 1..=max_depth {
            self.root_best = 0;
            let value = self.search(pos, depth, -INF, INF, 0, false);
            if self.root_best != 0 {
                best = self.root_best;
            }
            if self.stopped {
                break;
            }
            score = value;
            depth_done = depth;
            if value.abs() >= WIN || start.elapsed() >= time / 2 {
                break;
            }
        }
        SearchResult {
            mv: Some(best),
            score,
            depth: depth_done,
            nodes: self.nodes,
        }
    }

    pub fn nodes(&self) -> u64 {
        self.nodes
    }

    pub fn rank_root(
        &mut self,
        pos: &mut Position,
        style: Style,
        time: Duration,
        max_depth: i32,
    ) -> (Vec<(Move, i32)>, i32) {
        let start = Instant::now();
        self.style = style;
        self.root_side = pos.turn;
        self.nodes = 0;
        self.stopped = false;
        self.deadline = start + time;
        self.killers = [[0; 2]; MAX_PLY];

        let mut ranked: Vec<(Move, i32)> = pos.legal_moves().into_iter().map(|m| (m, 0)).collect();
        let mut depth_done = 0;
        for depth in 1..=max_depth {
            let mut scored = Vec::with_capacity(ranked.len());
            for &(m, _) in &ranked {
                pos.make(m);
                let s = -self.search(pos, depth - 1, -INF, INF, 1, true);
                pos.unmake();
                if self.stopped {
                    break;
                }
                scored.push((m, s));
            }
            if self.stopped && depth > 1 {
                break;
            }
            if scored.len() == ranked.len() || depth == 1 {
                for &(m, _) in &ranked[scored.len()..] {
                    scored.push((m, -INF));
                }
                scored.sort_by_key(|a| std::cmp::Reverse(a.1));
                ranked = scored;
                depth_done = depth;
            }
            if self.stopped || start.elapsed() >= time / 2 {
                break;
            }
        }
        (ranked, depth_done)
    }

    fn evaluate(&self, pos: &Position) -> i32 {
        let mut score = pos.material;
        score +=
            (pos.style_attack * self.style.attack + pos.style_defense * self.style.defense) / 100;
        score += flavor_terms(pos, &self.style);
        score * pos.turn as i32 + TEMPO
    }

    fn draw_score(&self, pos: &Position) -> i32 {
        if pos.turn == self.root_side {
            -self.style.contempt
        } else {
            self.style.contempt
        }
    }

    fn tick(&mut self) -> bool {
        self.nodes += 1;
        if self.nodes & 2047 == 0 && Instant::now() >= self.deadline {
            self.stopped = true;
        }
        self.stopped
    }

    fn order_score(&self, pos: &Position, m: Move, tt_move: Move, ply: usize) -> i32 {
        if m == tt_move {
            return 1 << 30;
        }
        let victim = pos.sq[to_sq(m)];
        if victim != 0 {
            let attacker = pos.sq[from_sq(m)].unsigned_abs() as usize;
            return (1 << 29) + ORDER_VALUE[victim.unsigned_abs() as usize] * 16
                - ORDER_VALUE[attacker];
        }
        if m == self.killers[ply][0] {
            1 << 28
        } else if m == self.killers[ply][1] {
            (1 << 28) - 1
        } else {
            self.history[from_sq(m) * 90 + to_sq(m)]
        }
    }

    fn search(
        &mut self,
        pos: &mut Position,
        mut depth: i32,
        mut alpha: i32,
        beta: i32,
        ply: usize,
        null_ok: bool,
    ) -> i32 {
        if self.tick() {
            return 0;
        }
        let root = ply == 0;
        if !root {
            if let Some(since) = pos.repeated_since(1) {
                return match pos.repetition_verdict(since) {
                    RepVerdict::Draw => self.draw_score(pos),
                    RepVerdict::Loses { side, .. } if side == pos.turn => -MATE + ply as i32,
                    RepVerdict::Loses { .. } => MATE - ply as i32,
                };
            }
            let mate_alpha = alpha.max(-MATE + ply as i32);
            let mate_beta = beta.min(MATE - ply as i32 - 1);
            if mate_alpha >= mate_beta {
                return mate_alpha;
            }
        }
        if ply >= MAX_PLY - 1 {
            return self.evaluate(pos);
        }
        let in_check = pos.in_check();
        if in_check {
            depth += 1;
        }
        if depth <= 0 {
            return if self.style.quiesce {
                self.quiesce(pos, alpha, beta, ply)
            } else {
                self.evaluate(pos)
            };
        }

        let pv_node = beta - alpha > 1;
        let index = (pos.hash as usize) & self.mask;
        let entry = self.tt[index];
        let mut tt_move = 0;
        if entry.key == pos.hash {
            tt_move = entry.mv;
            if !root && entry.depth as i32 >= depth {
                let s = score_from_tt(entry.score as i32, ply);
                let usable = match entry.flag {
                    EXACT => !pv_node,
                    LOWER => s >= beta,
                    UPPER => s <= alpha,
                    _ => false,
                };
                if usable {
                    return s;
                }
            }
        }

        if null_ok
            && !pv_node
            && !in_check
            && depth >= 3
            && pos.has_attackers(pos.turn)
            && self.evaluate(pos) >= beta
        {
            let reduction = if depth >= 6 { 3 } else { 2 };
            pos.make_null();
            let s = -self.search(pos, depth - 1 - reduction, -beta, -beta + 1, ply + 1, false);
            pos.unmake();
            if self.stopped {
                return 0;
            }
            if s >= beta {
                return if s >= WIN { beta } else { s };
            }
        }

        let mut list = MoveList::new();
        pos.generate(&mut list, false);
        let mut scores = [0i32; MAX_MOVES];
        for i in 0..list.len {
            scores[i] = self.order_score(pos, list.moves[i], tt_move, ply);
        }

        let alpha_orig = alpha;
        let mut best = -INF;
        let mut best_move = 0;
        let mut legal = 0;
        for i in 0..list.len {
            let mut pick = i;
            for j in i + 1..list.len {
                if scores[j] > scores[pick] {
                    pick = j;
                }
            }
            list.moves.swap(i, pick);
            scores.swap(i, pick);
            let m = list.moves[i];
            let is_capture = pos.sq[to_sq(m)] != 0;
            if !pos.make_legal(m) {
                continue;
            }
            legal += 1;
            let gives_check = pos.in_check();

            let mut s;
            if legal == 1 {
                s = -self.search(pos, depth - 1, -beta, -alpha, ply + 1, true);
            } else {
                let quiet = !in_check
                    && !is_capture
                    && !gives_check
                    && m != self.killers[ply][0]
                    && m != self.killers[ply][1];
                let reduction = if depth >= 3 && legal > 3 && quiet {
                    if legal > 8 && !pv_node {
                        2
                    } else {
                        1
                    }
                } else {
                    0
                };
                s = -self.search(
                    pos,
                    depth - 1 - reduction,
                    -alpha - 1,
                    -alpha,
                    ply + 1,
                    true,
                );
                if s > alpha && reduction > 0 {
                    s = -self.search(pos, depth - 1, -alpha - 1, -alpha, ply + 1, true);
                }
                if s > alpha && s < beta {
                    s = -self.search(pos, depth - 1, -beta, -alpha, ply + 1, true);
                }
            }
            pos.unmake();
            if self.stopped {
                return 0;
            }

            if s > best {
                best = s;
                best_move = m;
                if root {
                    self.root_best = m;
                }
            }
            if s > alpha {
                alpha = s;
            }
            if alpha >= beta {
                if !is_capture {
                    if self.killers[ply][0] != m {
                        self.killers[ply][1] = self.killers[ply][0];
                        self.killers[ply][0] = m;
                    }
                    let slot = &mut self.history[from_sq(m) * 90 + to_sq(m)];
                    *slot = (*slot + depth * depth).min(1 << 20);
                }
                break;
            }
        }

        if legal == 0 {
            return -MATE + ply as i32;
        }

        let flag = if best >= beta {
            LOWER
        } else if best > alpha_orig {
            EXACT
        } else {
            UPPER
        };
        self.tt[index] = TtEntry {
            key: pos.hash,
            mv: best_move,
            score: score_to_tt(best, ply) as i16,
            depth: depth.min(127) as i8,
            flag,
        };
        best
    }

    fn quiesce(&mut self, pos: &mut Position, mut alpha: i32, beta: i32, ply: usize) -> i32 {
        if self.tick() {
            return 0;
        }
        if ply >= MAX_PLY - 1 {
            return self.evaluate(pos);
        }
        let in_check = pos.in_check();
        let mut best;
        if in_check {
            best = -MATE + ply as i32;
        } else {
            let stand_pat = self.evaluate(pos);
            if stand_pat >= beta {
                return stand_pat;
            }
            if stand_pat > alpha {
                alpha = stand_pat;
            }
            best = stand_pat;
        }

        let mut list = MoveList::new();
        pos.generate(&mut list, !in_check);
        let mut scores = [0i32; MAX_MOVES];
        for i in 0..list.len {
            scores[i] = self.order_score(pos, list.moves[i], 0, ply);
        }
        for i in 0..list.len {
            let mut pick = i;
            for j in i + 1..list.len {
                if scores[j] > scores[pick] {
                    pick = j;
                }
            }
            list.moves.swap(i, pick);
            scores.swap(i, pick);
            let m = list.moves[i];
            if !pos.make_legal(m) {
                continue;
            }
            let s = -self.quiesce(pos, -beta, -alpha, ply + 1);
            pos.unmake();
            if self.stopped {
                return 0;
            }
            if s > best {
                best = s;
            }
            if s > alpha {
                alpha = s;
            }
            if alpha >= beta {
                break;
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn think(pos: &mut Position, ms: u64) -> SearchResult {
        let mut searcher = Searcher::new(16);
        searcher.think(pos, Style::default(), Duration::from_millis(ms), 64)
    }

    #[test]
    fn finds_mate_in_one() {
        let mut sq = [0i8; 90];
        sq[4] = -KING;
        sq[84] = KING;
        sq[9] = ROOK;
        sq[53] = ROOK;
        let mut pos = Position::from_board(sq, RED);
        let result = think(&mut pos, 500);
        assert!(result.score > WIN, "score {}", result.score);
        pos.make(result.mv.unwrap());
        assert!(pos.legal_moves().is_empty());
    }

    #[test]
    fn favorite_piece_is_valued_higher() {
        let mut sq = START;
        sq[1] = 0;
        let pos = Position::from_board(sq, RED);
        let knight_lover = Style {
            favorite: KNIGHT,
            ..Style::default()
        };
        assert_eq!(flavor_terms(&pos, &knight_lover), FAVOR_BONUS);
        assert_eq!(flavor_terms(&pos, &Style::default()), 0);
    }

    #[test]
    fn simplifier_likes_trades_when_ahead_and_hates_them_when_behind() {
        let simplifier = Style {
            trade: 2,
            ..Style::default()
        };
        let mut full = START;
        full[0] = 0;
        let ahead_full = Position::from_board(full, RED);
        let mut thin = full;
        for s in [82, 1, 70, 19] {
            thin[s] = 0;
        }
        let ahead_thin = Position::from_board(thin, RED);
        assert!(flavor_terms(&ahead_thin, &simplifier) > flavor_terms(&ahead_full, &simplifier));
        assert!(flavor_terms(&ahead_thin, &simplifier) > 0);
        let behind = Position::from_board(thin.map(|p| -p), RED);
        assert!(flavor_terms(&behind, &simplifier) < 0);
    }

    #[test]
    fn ranking_puts_the_free_rook_first() {
        let mut sq = [0i8; 90];
        sq[4] = -KING;
        sq[13] = -ADVISOR;
        sq[85] = KING;
        sq[81] = ROOK;
        sq[36] = -ROOK;
        let mut pos = Position::from_board(sq, RED);
        let mut searcher = Searcher::new(16);
        let (ranked, depth) =
            searcher.rank_root(&mut pos, Style::default(), Duration::from_millis(200), 6);
        assert!(depth >= 1);
        assert_eq!(ranked[0].0, mv(81, 36));
        assert_eq!(ranked.len(), pos.legal_moves().len());
        assert!(ranked.windows(2).all(|w| w[0].1 >= w[1].1));
    }

    #[test]
    fn grabs_a_free_rook() {
        let mut sq = [0i8; 90];
        sq[4] = -KING;
        sq[13] = -ADVISOR;
        sq[85] = KING;
        sq[81] = ROOK;
        sq[36] = -ROOK;
        let mut pos = Position::from_board(sq, RED);
        let result = think(&mut pos, 300);
        assert_eq!(result.mv, Some(mv(81, 36)));
    }

    #[test]
    #[ignore]
    fn report_cao_cao_strength() {
        let hero = crate::persona::builtin_by_id("cao-cao").unwrap();
        let mut pos = Position::start();
        let mut searcher = Searcher::new(20);
        let result = searcher.think(&mut pos, hero.style(), hero.think_time(), 64);
        println!(
            "depth {} nodes {} score {} move {:?}",
            result.depth, result.nodes, result.score, result.mv
        );
    }

    #[test]
    fn opening_search_returns_a_legal_move_within_budget() {
        let mut pos = Position::start();
        let started = Instant::now();
        let result = think(&mut pos, 1000);
        assert!(started.elapsed() < Duration::from_millis(1500));
        assert!(pos.legal_moves().contains(&result.mv.unwrap()));
        assert!(result.depth >= 5, "depth {}", result.depth);
    }
}
