pub const KING: i8 = 1;
pub const ADVISOR: i8 = 2;
pub const BISHOP: i8 = 3;
pub const KNIGHT: i8 = 4;
pub const ROOK: i8 = 5;
pub const CANNON: i8 = 6;
pub const PAWN: i8 = 7;

pub const RED: i8 = 1;
pub const BLACK: i8 = -1;

pub type Move = u16;
pub const NULL_MOVE: Move = 0;
pub const MAX_MOVES: usize = 192;

#[inline]
pub fn mv(from: usize, to: usize) -> Move {
    (from | (to << 7)) as Move
}

#[inline]
pub fn from_sq(m: Move) -> usize {
    (m & 127) as usize
}

#[inline]
pub fn to_sq(m: Move) -> usize {
    (m >> 7) as usize
}

#[inline]
pub fn row(s: usize) -> i32 {
    (s / 9) as i32
}

#[inline]
pub fn col(s: usize) -> i32 {
    (s % 9) as i32
}

#[inline]
fn at(r: i32, c: i32) -> usize {
    (r * 9 + c) as usize
}

#[inline]
fn on_board(r: i32, c: i32) -> bool {
    (0..10).contains(&r) && (0..9).contains(&c)
}

#[inline]
pub fn side_index(side: i8) -> usize {
    if side == RED {
        0
    } else {
        1
    }
}

#[inline]
fn in_palace(r: i32, c: i32, side: i8) -> bool {
    (3..=5).contains(&c) && if side == RED { (7..=9).contains(&r) } else { (0..=2).contains(&r) }
}

#[inline]
fn own_half(r: i32, side: i8) -> bool {
    if side == RED {
        r >= 5
    } else {
        r <= 4
    }
}

#[inline]
pub fn crossed_river(r: i32, side: i8) -> bool {
    if side == RED {
        r <= 4
    } else {
        r >= 5
    }
}

const ORTHO: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
const DIAG: [(i32, i32); 4] = [(-1, -1), (-1, 1), (1, -1), (1, 1)];
const KNIGHT_MOVES: [(i32, i32, i32, i32); 8] = [
    (-2, -1, -1, 0),
    (-2, 1, -1, 0),
    (2, -1, 1, 0),
    (2, 1, 1, 0),
    (-1, -2, 0, -1),
    (1, -2, 0, -1),
    (-1, 2, 0, 1),
    (1, 2, 0, 1),
];
const KNIGHT_ATTACKS: [(i32, i32); 8] = [(-2, -1), (-2, 1), (2, -1), (2, 1), (-1, -2), (1, -2), (-1, 2), (1, 2)];

#[rustfmt::skip]
pub const START: [i8; 90] = [
    -5, -4, -3, -2, -1, -2, -3, -4, -5,
     0,  0,  0,  0,  0,  0,  0,  0,  0,
     0, -6,  0,  0,  0,  0,  0, -6,  0,
    -7,  0, -7,  0, -7,  0, -7,  0, -7,
     0,  0,  0,  0,  0,  0,  0,  0,  0,
     0,  0,  0,  0,  0,  0,  0,  0,  0,
     7,  0,  7,  0,  7,  0,  7,  0,  7,
     0,  6,  0,  0,  0,  0,  0,  6,  0,
     0,  0,  0,  0,  0,  0,  0,  0,  0,
     5,  4,  3,  2,  1,  2,  3,  4,  5,
];

pub const VALUE: [i32; 8] = [0, 0, 120, 120, 400, 900, 450, 80];

#[rustfmt::skip]
const PST: [[i32; 90]; 8] = [
    [0; 90],
    [
        0, 0, 0,   0,   0,   0, 0, 0, 0,
        0, 0, 0,   0,   0,   0, 0, 0, 0,
        0, 0, 0,   0,   0,   0, 0, 0, 0,
        0, 0, 0,   0,   0,   0, 0, 0, 0,
        0, 0, 0,   0,   0,   0, 0, 0, 0,
        0, 0, 0,   0,   0,   0, 0, 0, 0,
        0, 0, 0,   0,   0,   0, 0, 0, 0,
        0, 0, 0, -12, -12, -12, 0, 0, 0,
        0, 0, 0,  -6,  -6,  -6, 0, 0, 0,
        0, 0, 0,   0,   4,   0, 0, 0, 0,
    ],
    [
        0, 0, 0,  0, 0,  0, 0, 0, 0,
        0, 0, 0,  0, 0,  0, 0, 0, 0,
        0, 0, 0,  0, 0,  0, 0, 0, 0,
        0, 0, 0,  0, 0,  0, 0, 0, 0,
        0, 0, 0,  0, 0,  0, 0, 0, 0,
        0, 0, 0,  0, 0,  0, 0, 0, 0,
        0, 0, 0,  0, 0,  0, 0, 0, 0,
        0, 0, 0, -1, 0, -1, 0, 0, 0,
        0, 0, 0,  0, 3,  0, 0, 0, 0,
        0, 0, 0,  0, 0,  0, 0, 0, 0,
    ],
    [
         0, 0,  0, 0, 0, 0,  0, 0,  0,
         0, 0,  0, 0, 0, 0,  0, 0,  0,
         0, 0,  0, 0, 0, 0,  0, 0,  0,
         0, 0,  0, 0, 0, 0,  0, 0,  0,
         0, 0,  0, 0, 0, 0,  0, 0,  0,
         0, 0, -1, 0, 0, 0, -1, 0,  0,
         0, 0,  0, 0, 0, 0,  0, 0,  0,
        -2, 0,  0, 0, 3, 0,  0, 0, -2,
         0, 0,  0, 0, 0, 0,  0, 0,  0,
         0, 0,  0, 0, 0, 0,  0, 0,  0,
    ],
    [
         4,  8, 16, 12,  4, 12, 16,  8,  4,
         4, 10, 28, 16,  8, 16, 28, 10,  4,
        12, 14, 16, 20, 18, 20, 16, 14, 12,
         8, 24, 18, 24, 20, 24, 18, 24,  8,
         6, 16, 14, 18, 16, 18, 14, 16,  6,
         4, 12, 16, 14, 12, 14, 16, 12,  4,
         2,  6,  8,  6, 10,  6,  8,  6,  2,
         4,  2,  8,  8,  4,  8,  8,  2,  4,
         0,  2,  4,  4, -2,  4,  4,  2,  0,
         0, -4,  0,  0,  0,  0,  0, -4,  0,
    ],
    [
         6,  8,  7, 13, 14, 13,  7,  8,  6,
         6, 12,  9, 16, 33, 16,  9, 12,  6,
         6,  8,  7, 14, 16, 14,  7,  8,  6,
         6, 13, 13, 16, 16, 16, 13, 13,  6,
         8, 11, 11, 14, 15, 14, 11, 11,  8,
         8, 12, 12, 14, 15, 14, 12, 12,  8,
         4,  9,  4, 12, 14, 12,  4,  9,  4,
        -2,  8,  4, 12, 12, 12,  4,  8, -2,
         5,  8,  6, 12,  0, 12,  6,  8,  5,
        -6,  6,  4, 12,  0, 12,  4,  6, -6,
    ],
    [
         4, 4, 0, -5, -6, -5, 0, 4,  4,
         2, 2, 0, -4, -7, -4, 0, 2,  2,
         1, 1, 0, -5, -4, -5, 0, 1,  1,
         0, 3, 3,  2,  4,  2, 3, 3,  0,
         0, 0, 0,  0,  4,  0, 0, 0,  0,
        -1, 0, 3,  0,  4,  0, 3, 0, -1,
         0, 0, 0,  0,  0,  0, 0, 0,  0,
         1, 0, 4,  3,  5,  3, 4, 0,  1,
         0, 1, 2,  2,  2,  2, 2, 1,  0,
         0, 0, 1,  3,  3,  3, 1, 0,  0,
    ],
    [
         9,  9,  9, 11, 13, 11,  9,  9,  9,
        39, 49, 69, 84, 89, 84, 69, 49, 39,
        39, 49, 64, 74, 74, 74, 64, 49, 39,
        39, 46, 54, 59, 61, 59, 54, 46, 39,
        29, 37, 41, 54, 59, 54, 41, 37, 29,
         7,  0, 13,  0, 16,  0, 13,  0,  7,
         7,  0,  7,  0, 15,  0,  7,  0,  7,
         0,  0,  0,  0,  0,  0,  0,  0,  0,
         0,  0,  0,  0,  0,  0,  0,  0,  0,
         0,  0,  0,  0,  0,  0,  0,  0,  0,
    ],
];

#[inline]
pub fn piece_value(p: i8, s: usize) -> i32 {
    if p > 0 {
        let t = p as usize;
        VALUE[t] + PST[t][s]
    } else {
        let t = (-p) as usize;
        let mirrored = ((9 - row(s)) * 9 + col(s)) as usize;
        -(VALUE[t] + PST[t][mirrored])
    }
}

const fn build_zobrist() -> [[u64; 90]; 15] {
    let mut table = [[0u64; 90]; 15];
    let mut state: u64 = 0x5155_4e59_494e_4748;
    let mut p = 0;
    while p < 15 {
        let mut s = 0;
        while s < 90 {
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            table[p][s] = z ^ (z >> 31);
            s += 1;
        }
        p += 1;
    }
    table
}

const ZOBRIST: [[u64; 90]; 15] = build_zobrist();
const ZOBRIST_SIDE: u64 = 0xD1B5_4A32_D192_ED03;

#[inline]
fn zobrist(p: i8, s: usize) -> u64 {
    ZOBRIST[(p + 7) as usize][s]
}

pub struct MoveList {
    pub moves: [Move; MAX_MOVES],
    pub len: usize,
}

impl MoveList {
    pub fn new() -> Self {
        Self { moves: [0; MAX_MOVES], len: 0 }
    }

    #[inline]
    fn push(&mut self, m: Move) {
        self.moves[self.len] = m;
        self.len += 1;
    }

    pub fn as_slice(&self) -> &[Move] {
        &self.moves[..self.len]
    }
}

#[derive(Clone, Copy)]
struct Undo {
    mv: Move,
    captured: i8,
    hash: u64,
    material: i32,
}

#[derive(Clone)]
pub struct Position {
    pub sq: [i8; 90],
    pub turn: i8,
    pub kings: [usize; 2],
    pub hash: u64,
    pub material: i32,
    hist: Vec<Undo>,
}

impl Position {
    pub fn start() -> Self {
        Self::from_board(START, RED)
    }

    pub fn from_board(sq: [i8; 90], turn: i8) -> Self {
        let mut pos = Self { sq, turn, kings: [0, 0], hash: 0, material: 0, hist: Vec::with_capacity(256) };
        for (s, &p) in sq.iter().enumerate() {
            if p == 0 {
                continue;
            }
            pos.hash ^= zobrist(p, s);
            pos.material += piece_value(p, s);
            if p == KING {
                pos.kings[0] = s;
            } else if p == -KING {
                pos.kings[1] = s;
            }
        }
        if turn == BLACK {
            pos.hash ^= ZOBRIST_SIDE;
        }
        pos
    }

    pub fn make(&mut self, m: Move) {
        let (f, t) = (from_sq(m), to_sq(m));
        let p = self.sq[f];
        let cap = self.sq[t];
        self.hist.push(Undo { mv: m, captured: cap, hash: self.hash, material: self.material });
        self.sq[t] = p;
        self.sq[f] = 0;
        self.hash ^= zobrist(p, f) ^ zobrist(p, t) ^ ZOBRIST_SIDE;
        self.material += piece_value(p, t) - piece_value(p, f);
        if cap != 0 {
            self.hash ^= zobrist(cap, t);
            self.material -= piece_value(cap, t);
        }
        if p == KING {
            self.kings[0] = t;
        } else if p == -KING {
            self.kings[1] = t;
        }
        self.turn = -self.turn;
    }

    pub fn unmake(&mut self) {
        let u = self.hist.pop().expect("unmake without move");
        self.turn = -self.turn;
        self.hash = u.hash;
        self.material = u.material;
        if u.mv == NULL_MOVE {
            return;
        }
        let (f, t) = (from_sq(u.mv), to_sq(u.mv));
        let p = self.sq[t];
        self.sq[f] = p;
        self.sq[t] = u.captured;
        if p == KING {
            self.kings[0] = f;
        } else if p == -KING {
            self.kings[1] = f;
        }
    }

    pub fn make_null(&mut self) {
        self.hist.push(Undo { mv: NULL_MOVE, captured: 0, hash: self.hash, material: self.material });
        self.hash ^= ZOBRIST_SIDE;
        self.turn = -self.turn;
    }

    pub fn is_attacked(&self, s: usize, by: i8) -> bool {
        let (r, c) = (row(s), col(s));
        for &(dr, dc) in &ORTHO {
            let (mut nr, mut nc) = (r + dr, c + dc);
            let mut screened = false;
            while on_board(nr, nc) {
                let q = self.sq[at(nr, nc)];
                if q != 0 {
                    if !screened {
                        if q == by * ROOK || (q == by * KING && dc == 0) {
                            return true;
                        }
                        screened = true;
                    } else {
                        if q == by * CANNON {
                            return true;
                        }
                        break;
                    }
                }
                nr += dr;
                nc += dc;
            }
        }
        for &(dr, dc) in &KNIGHT_ATTACKS {
            let (hr, hc) = (r + dr, c + dc);
            if on_board(hr, hc) && self.sq[at(hr, hc)] == by * KNIGHT && self.sq[at(r + dr.signum(), c + dc.signum())] == 0 {
                return true;
            }
        }
        let behind = if by == RED { r + 1 } else { r - 1 };
        if on_board(behind, c) && self.sq[at(behind, c)] == by * PAWN {
            return true;
        }
        if crossed_river(r, by) {
            for dc in [-1, 1] {
                if on_board(r, c + dc) && self.sq[at(r, c + dc)] == by * PAWN {
                    return true;
                }
            }
        }
        false
    }

    pub fn in_check(&self) -> bool {
        self.is_attacked(self.kings[side_index(self.turn)], -self.turn)
    }

    #[inline]
    fn add(&self, list: &mut MoveList, f: usize, t: usize, side: i8, captures_only: bool) {
        let q = self.sq[t];
        if q == 0 {
            if !captures_only {
                list.push(mv(f, t));
            }
        } else if (q > 0) != (side > 0) {
            list.push(mv(f, t));
        }
    }

    pub fn generate(&self, list: &mut MoveList, captures_only: bool) {
        let side = self.turn;
        for s in 0..90 {
            let p = self.sq[s];
            if p == 0 || (p > 0) != (side > 0) {
                continue;
            }
            let (r, c) = (row(s), col(s));
            match p.abs() {
                KING => {
                    for &(dr, dc) in &ORTHO {
                        if in_palace(r + dr, c + dc, side) {
                            self.add(list, s, at(r + dr, c + dc), side, captures_only);
                        }
                    }
                }
                ADVISOR => {
                    for &(dr, dc) in &DIAG {
                        if in_palace(r + dr, c + dc, side) {
                            self.add(list, s, at(r + dr, c + dc), side, captures_only);
                        }
                    }
                }
                BISHOP => {
                    for &(dr, dc) in &DIAG {
                        let (nr, nc) = (r + 2 * dr, c + 2 * dc);
                        if on_board(nr, nc) && own_half(nr, side) && self.sq[at(r + dr, c + dc)] == 0 {
                            self.add(list, s, at(nr, nc), side, captures_only);
                        }
                    }
                }
                KNIGHT => {
                    for &(dr, dc, lr, lc) in &KNIGHT_MOVES {
                        let (nr, nc) = (r + dr, c + dc);
                        if on_board(nr, nc) && self.sq[at(r + lr, c + lc)] == 0 {
                            self.add(list, s, at(nr, nc), side, captures_only);
                        }
                    }
                }
                ROOK => {
                    for &(dr, dc) in &ORTHO {
                        let (mut nr, mut nc) = (r + dr, c + dc);
                        while on_board(nr, nc) {
                            let t = at(nr, nc);
                            let q = self.sq[t];
                            if q == 0 {
                                if !captures_only {
                                    list.push(mv(s, t));
                                }
                            } else {
                                if (q > 0) != (side > 0) {
                                    list.push(mv(s, t));
                                }
                                break;
                            }
                            nr += dr;
                            nc += dc;
                        }
                    }
                }
                CANNON => {
                    for &(dr, dc) in &ORTHO {
                        let (mut nr, mut nc) = (r + dr, c + dc);
                        let mut screened = false;
                        while on_board(nr, nc) {
                            let t = at(nr, nc);
                            let q = self.sq[t];
                            if !screened {
                                if q == 0 {
                                    if !captures_only {
                                        list.push(mv(s, t));
                                    }
                                } else {
                                    screened = true;
                                }
                            } else if q != 0 {
                                if (q > 0) != (side > 0) {
                                    list.push(mv(s, t));
                                }
                                break;
                            }
                            nr += dr;
                            nc += dc;
                        }
                    }
                }
                PAWN => {
                    let forward = if side == RED { r - 1 } else { r + 1 };
                    if on_board(forward, c) {
                        self.add(list, s, at(forward, c), side, captures_only);
                    }
                    if crossed_river(r, side) {
                        for dc in [-1, 1] {
                            if on_board(r, c + dc) {
                                self.add(list, s, at(r, c + dc), side, captures_only);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    pub fn make_legal(&mut self, m: Move) -> bool {
        let mover = self.turn;
        self.make(m);
        if self.is_attacked(self.kings[side_index(mover)], -mover) {
            self.unmake();
            false
        } else {
            true
        }
    }

    pub fn legal_moves(&mut self) -> Vec<Move> {
        let mut list = MoveList::new();
        self.generate(&mut list, false);
        let mut out = Vec::with_capacity(list.len);
        for &m in list.as_slice() {
            if self.make_legal(m) {
                self.unmake();
                out.push(m);
            }
        }
        out
    }

    pub fn is_repetition(&self) -> bool {
        let n = self.hist.len();
        let mut i = n;
        while i > 0 {
            i -= 1;
            let u = &self.hist[i];
            if u.captured != 0 || u.mv == NULL_MOVE {
                return false;
            }
            if (n - i) % 2 == 0 && u.hash == self.hash {
                return true;
            }
        }
        false
    }

    pub fn repetition_count(&self) -> usize {
        let n = self.hist.len();
        let mut count = 1;
        let mut i = n;
        while i > 0 {
            i -= 1;
            let u = &self.hist[i];
            if u.captured != 0 {
                break;
            }
            if (n - i) % 2 == 0 && u.hash == self.hash {
                count += 1;
            }
        }
        count
    }

    pub fn plies_since_capture(&self) -> usize {
        self.hist.iter().rev().take_while(|u| u.captured == 0).count()
    }

    pub fn has_attackers(&self, side: i8) -> bool {
        self.sq.iter().any(|&p| p != 0 && (p > 0) == (side > 0) && matches!(p.abs(), ROOK | KNIGHT | CANNON))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn perft(pos: &mut Position, depth: u32) -> u64 {
        if depth == 0 {
            return 1;
        }
        let mut list = MoveList::new();
        pos.generate(&mut list, false);
        let mut nodes = 0;
        for &m in list.as_slice() {
            if pos.make_legal(m) {
                nodes += perft(pos, depth - 1);
                pos.unmake();
            }
        }
        nodes
    }

    #[test]
    fn perft_from_start_matches_known_counts() {
        let mut pos = Position::start();
        assert_eq!(perft(&mut pos, 1), 44);
        assert_eq!(perft(&mut pos, 2), 1920);
        assert_eq!(perft(&mut pos, 3), 79666);
        assert_eq!(perft(&mut pos, 4), 3290240);
    }

    #[test]
    fn make_unmake_restores_hash_and_material() {
        let mut pos = Position::start();
        let (hash, material) = (pos.hash, pos.material);
        for m in pos.legal_moves() {
            pos.make(m);
            pos.unmake();
            assert_eq!((pos.hash, pos.material), (hash, material));
        }
    }

    #[test]
    fn flying_general_is_illegal() {
        let mut sq = [0i8; 90];
        sq[4] = -KING;
        sq[85] = KING;
        sq[49] = ROOK;
        let mut pos = Position::from_board(sq, RED);
        let moves = pos.legal_moves();
        assert!(moves.iter().all(|&m| !(from_sq(m) == 49 && col(to_sq(m)) != 4)));
    }

    #[test]
    fn repetition_is_counted() {
        let mut pos = Position::start();
        let shuffle = [mv(81, 72), mv(0, 9), mv(72, 81), mv(9, 0)];
        for _ in 0..2 {
            for &m in &shuffle {
                pos.make(m);
            }
        }
        assert_eq!(pos.repetition_count(), 3);
        assert!(pos.is_repetition());
    }
}
