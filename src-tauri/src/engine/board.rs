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
    (3..=5).contains(&c)
        && if side == RED {
            (7..=9).contains(&r)
        } else {
            (0..=2).contains(&r)
        }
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
const KNIGHT_ATTACKS: [(i32, i32); 8] = [
    (-2, -1),
    (-2, 1),
    (2, -1),
    (2, 1),
    (-1, -2),
    (1, -2),
    (-1, 2),
    (1, 2),
];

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
        Self {
            moves: [0; MAX_MOVES],
            len: 0,
        }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    Check,
    Chase,
    Mixed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepVerdict {
    Draw,
    Loses { side: i8, kind: Violation },
}

fn chase_rank(kind: i8) -> i32 {
    match kind {
        ROOK => 3,
        KNIGHT | CANNON => 2,
        _ => 1,
    }
}

#[derive(Clone, Copy)]
struct Undo {
    mv: Move,
    captured: i8,
    hash: u64,
    material: i32,
    style: (i32, i32),
}

fn piece_style(p: i8, s: usize, kings: [usize; 2]) -> (i32, i32) {
    let side = p.signum();
    let (r, c) = (row(s), col(s));
    let enemy_king = kings[side_index(-side)];
    let (er, ec) = (row(enemy_king), col(enemy_king));
    let (mut attack, mut defense) = (0, 0);
    match p.abs() {
        ADVISOR => defense += 14,
        BISHOP => defense += 10,
        kind @ (ROOK | KNIGHT | CANNON | PAWN) => {
            if crossed_river(r, side) {
                let distance = (r - er).abs() + (c - ec).abs();
                let weight = match kind {
                    KNIGHT => 4,
                    ROOK | CANNON => 3,
                    _ => 2,
                };
                attack += (9 - distance).max(0) * weight;
            }
            if (r - er).abs() <= 2 && (c - ec).abs() <= 2 {
                defense += 12;
            }
        }
        _ => {}
    }
    let sign = side as i32;
    (attack * sign, defense * sign)
}

#[derive(Clone)]
pub struct Position {
    pub sq: [i8; 90],
    pub turn: i8,
    pub kings: [usize; 2],
    pub hash: u64,
    pub material: i32,
    pub style_attack: i32,
    pub style_defense: i32,
    pub counts: [[u8; 8]; 2],
    hist: Vec<Undo>,
}

pub fn material_after(removed: &[usize], moves: &[Move]) -> i32 {
    let mut sq = Position::start_without(removed).sq;
    for &m in moves {
        sq[to_sq(m)] = sq[from_sq(m)];
        sq[from_sq(m)] = 0;
    }
    sq.iter()
        .enumerate()
        .filter(|&(_, &p)| p != 0)
        .map(|(s, &p)| piece_value(p, s))
        .sum()
}

impl Position {
    pub fn start() -> Self {
        Self::from_board(START, RED)
    }

    pub fn start_without(removed: &[usize]) -> Self {
        let mut sq = START;
        for &s in removed {
            if s < 90 {
                sq[s] = 0;
            }
        }
        Self::from_board(sq, RED)
    }

    pub fn from_board(sq: [i8; 90], turn: i8) -> Self {
        let mut pos = Self {
            sq,
            turn,
            kings: [0, 0],
            hash: 0,
            material: 0,
            style_attack: 0,
            style_defense: 0,
            counts: [[0; 8]; 2],
            hist: Vec::with_capacity(256),
        };
        for (s, &p) in sq.iter().enumerate() {
            if p == 0 {
                continue;
            }
            pos.hash ^= zobrist(p, s);
            pos.material += piece_value(p, s);
            pos.counts[side_index(p.signum())][p.unsigned_abs() as usize] += 1;
            if p == KING {
                pos.kings[0] = s;
            } else if p == -KING {
                pos.kings[1] = s;
            }
        }
        if turn == BLACK {
            pos.hash ^= ZOBRIST_SIDE;
        }
        (pos.style_attack, pos.style_defense) = pos.compute_style();
        pos
    }

    pub fn compute_style(&self) -> (i32, i32) {
        let (mut attack, mut defense) = (0, 0);
        for (s, &p) in self.sq.iter().enumerate() {
            if p != 0 && p.abs() != KING {
                let (a, d) = piece_style(p, s, self.kings);
                attack += a;
                defense += d;
            }
        }
        if self.kings[0] == 85 {
            defense += 8;
        }
        if self.kings[1] == 4 {
            defense -= 8;
        }
        (attack, defense)
    }

    pub fn make(&mut self, m: Move) {
        let (f, t) = (from_sq(m), to_sq(m));
        let p = self.sq[f];
        let cap = self.sq[t];
        self.hist.push(Undo {
            mv: m,
            captured: cap,
            hash: self.hash,
            material: self.material,
            style: (self.style_attack, self.style_defense),
        });
        self.sq[t] = p;
        self.sq[f] = 0;
        self.hash ^= zobrist(p, f) ^ zobrist(p, t) ^ ZOBRIST_SIDE;
        self.material += piece_value(p, t) - piece_value(p, f);
        if cap != 0 {
            self.hash ^= zobrist(cap, t);
            self.material -= piece_value(cap, t);
            self.counts[side_index(cap.signum())][cap.unsigned_abs() as usize] -= 1;
        }
        if p.abs() == KING {
            self.kings[side_index(p.signum())] = t;
            (self.style_attack, self.style_defense) = self.compute_style();
        } else {
            let (a1, d1) = piece_style(p, t, self.kings);
            let (a0, d0) = piece_style(p, f, self.kings);
            self.style_attack += a1 - a0;
            self.style_defense += d1 - d0;
            if cap != 0 {
                let (ac, dc) = piece_style(cap, t, self.kings);
                self.style_attack -= ac;
                self.style_defense -= dc;
            }
        }
        self.turn = -self.turn;
    }

    pub fn unmake(&mut self) {
        let u = self.hist.pop().expect("unmake without move");
        self.turn = -self.turn;
        self.hash = u.hash;
        self.material = u.material;
        (self.style_attack, self.style_defense) = u.style;
        if u.mv == NULL_MOVE {
            return;
        }
        let (f, t) = (from_sq(u.mv), to_sq(u.mv));
        let p = self.sq[t];
        self.sq[f] = p;
        self.sq[t] = u.captured;
        if u.captured != 0 {
            self.counts[side_index(u.captured.signum())][u.captured.unsigned_abs() as usize] += 1;
        }
        if p == KING {
            self.kings[0] = f;
        } else if p == -KING {
            self.kings[1] = f;
        }
    }

    pub fn make_null(&mut self) {
        self.hist.push(Undo {
            mv: NULL_MOVE,
            captured: 0,
            hash: self.hash,
            material: self.material,
            style: (self.style_attack, self.style_defense),
        });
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
            if on_board(hr, hc)
                && self.sq[at(hr, hc)] == by * KNIGHT
                && self.sq[at(r + dr.signum(), c + dc.signum())] == 0
            {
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
                        if on_board(nr, nc)
                            && own_half(nr, side)
                            && self.sq[at(r + dr, c + dc)] == 0
                        {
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

    pub fn repeated_since(&self, prior: usize) -> Option<usize> {
        let n = self.hist.len();
        let mut found = 0;
        let mut i = n;
        while i > 0 {
            i -= 1;
            let u = &self.hist[i];
            if u.captured != 0 || u.mv == NULL_MOVE {
                return None;
            }
            if (n - i) % 2 == 0 && u.hash == self.hash {
                found += 1;
                if found == prior {
                    return Some(i);
                }
            }
        }
        None
    }

    pub fn repetition_verdict(&mut self, since: usize) -> RepVerdict {
        let moves: Vec<Move> = self.hist[since..].iter().map(|u| u.mv).collect();
        for _ in 0..moves.len() {
            self.unmake();
        }
        let mut violating = [true, true];
        let mut checked = [false, false];
        let mut chased = [false, false];
        for &m in &moves {
            let mover = self.turn;
            let idx = side_index(mover);
            let before = self.chase_targets(mover);
            self.make(m);
            if self.in_check() {
                checked[idx] = true;
            } else if self
                .chase_targets(mover)
                .iter()
                .any(|t| !before.contains(t))
            {
                chased[idx] = true;
            } else {
                violating[idx] = false;
            }
        }
        let kind = |idx: usize| match (checked[idx], chased[idx]) {
            (true, true) => Violation::Mixed,
            (true, false) => Violation::Check,
            _ => Violation::Chase,
        };
        match violating {
            [true, false] => RepVerdict::Loses {
                side: RED,
                kind: kind(0),
            },
            [false, true] => RepVerdict::Loses {
                side: BLACK,
                kind: kind(1),
            },
            _ => RepVerdict::Draw,
        }
    }

    fn chase_targets(&mut self, attacker: i8) -> Vec<usize> {
        let passed = self.turn != attacker;
        if passed {
            self.make_null();
        }
        let mut list = MoveList::new();
        self.generate(&mut list, true);
        let mut targets = Vec::new();
        for &m in list.as_slice() {
            let (f, t) = (from_sq(m), to_sq(m));
            let (hunter, prey) = (self.sq[f].abs(), self.sq[t].abs());
            if matches!(hunter, KING | PAWN) || matches!(prey, KING | PAWN) || targets.contains(&t)
            {
                continue;
            }
            if !self.make_legal(m) {
                continue;
            }
            let protected = self.can_capture_on(t);
            self.unmake();
            if !protected || chase_rank(prey) > chase_rank(hunter) {
                targets.push(t);
            }
        }
        if passed {
            self.unmake();
        }
        targets
    }

    fn can_capture_on(&mut self, target: usize) -> bool {
        let mut list = MoveList::new();
        self.generate(&mut list, true);
        for &m in list.as_slice() {
            if to_sq(m) == target && self.make_legal(m) {
                self.unmake();
                return true;
            }
        }
        false
    }

    pub fn plies_since_capture(&self) -> usize {
        self.hist
            .iter()
            .rev()
            .take_while(|u| u.captured == 0)
            .count()
    }

    pub fn has_attackers(&self, side: i8) -> bool {
        self.sq
            .iter()
            .any(|&p| p != 0 && (p > 0) == (side > 0) && matches!(p.abs(), ROOK | KNIGHT | CANNON))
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
    fn incremental_style_matches_full_recompute() {
        let mut pos = Position::start();
        let mut seed: u64 = 12345;
        for _ in 0..400 {
            let moves = pos.legal_moves();
            if moves.is_empty() || pos.plies_since_capture() > 100 {
                pos = Position::start();
                continue;
            }
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let m = moves[(seed >> 33) as usize % moves.len()];
            let before = (pos.style_attack, pos.style_defense);
            pos.make(m);
            assert_eq!(
                (pos.style_attack, pos.style_defense),
                pos.compute_style(),
                "after {m}"
            );
            assert_eq!(
                pos.counts,
                Position::from_board(pos.sq, pos.turn).counts,
                "counts after {m}"
            );
            pos.unmake();
            assert_eq!((pos.style_attack, pos.style_defense), before);
            pos.make(m);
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
        assert!(moves
            .iter()
            .all(|&m| !(from_sq(m) == 49 && col(to_sq(m)) != 4)));
    }

    fn play_cycle(pos: &mut Position, cycle: &[Move], times: usize) {
        for _ in 0..times {
            for &m in cycle {
                assert!(pos.make_legal(m), "illegal {m}");
            }
        }
    }

    fn kings_only() -> [i8; 90] {
        let mut sq = [0i8; 90];
        sq[4] = -KING;
        sq[84] = KING;
        sq
    }

    #[test]
    fn idle_shuffling_is_a_draw() {
        let mut pos = Position::start();
        play_cycle(&mut pos, &[mv(81, 72), mv(0, 9), mv(72, 81), mv(9, 0)], 2);
        let since = pos.repeated_since(2).expect("third occurrence");
        assert_eq!(since, 0);
        assert_eq!(pos.repetition_verdict(since), RepVerdict::Draw);
        assert_eq!(pos.repeated_since(1), Some(4));
    }

    #[test]
    fn verdict_leaves_position_untouched() {
        let mut pos = Position::start();
        play_cycle(&mut pos, &[mv(81, 72), mv(0, 9), mv(72, 81), mv(9, 0)], 2);
        let (hash, sq, turn) = (pos.hash, pos.sq, pos.turn);
        pos.repetition_verdict(0);
        assert_eq!((pos.hash, pos.sq, pos.turn), (hash, sq, turn));
    }

    #[test]
    fn perpetual_check_loses() {
        let mut sq = kings_only();
        sq[53] = ROOK;
        let mut pos = Position::from_board(sq, RED);
        pos.make(mv(53, 8));
        play_cycle(&mut pos, &[mv(4, 13), mv(8, 17), mv(13, 4), mv(17, 8)], 2);
        let since = pos.repeated_since(2).expect("third occurrence");
        assert_eq!(
            pos.repetition_verdict(since),
            RepVerdict::Loses {
                side: RED,
                kind: Violation::Check
            }
        );
    }

    #[test]
    fn alternating_check_and_chase_loses() {
        let mut sq = kings_only();
        sq[53] = ROOK;
        sq[36] = -KNIGHT;
        let mut pos = Position::from_board(sq, RED);
        pos.make(mv(53, 8));
        play_cycle(&mut pos, &[mv(4, 13), mv(8, 44), mv(13, 4), mv(44, 8)], 2);
        let since = pos.repeated_since(2).expect("third occurrence");
        assert_eq!(
            pos.repetition_verdict(since),
            RepVerdict::Loses {
                side: RED,
                kind: Violation::Mixed
            }
        );
    }

    #[test]
    fn perpetual_chase_of_loose_piece_loses() {
        let mut sq = kings_only();
        sq[55] = ROOK;
        sq[27] = -KNIGHT;
        let mut pos = Position::from_board(sq, RED);
        play_cycle(
            &mut pos,
            &[mv(55, 54), mv(27, 10), mv(54, 55), mv(10, 27)],
            2,
        );
        let since = pos.repeated_since(2).expect("third occurrence");
        assert_eq!(
            pos.repetition_verdict(since),
            RepVerdict::Loses {
                side: RED,
                kind: Violation::Chase
            }
        );
    }
}
