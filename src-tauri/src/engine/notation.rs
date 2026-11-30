use super::board::*;

const RED_NAMES: [&str; 8] = ["", "帥", "仕", "相", "傌", "俥", "炮", "兵"];
const BLACK_NAMES: [&str; 8] = ["", "將", "士", "象", "馬", "車", "砲", "卒"];
const RED_DIGITS: [&str; 10] = ["", "一", "二", "三", "四", "五", "六", "七", "八", "九"];
const BLACK_DIGITS: [&str; 10] = ["", "１", "２", "３", "４", "５", "６", "７", "８", "９"];

pub fn chinese(pos: &Position, m: Move) -> String {
    let (f, t) = (from_sq(m), to_sq(m));
    let p = pos.sq[f];
    let side = if p > 0 { RED } else { BLACK };
    let kind = p.unsigned_abs() as usize;
    let name = if side == RED {
        RED_NAMES[kind]
    } else {
        BLACK_NAMES[kind]
    };
    let digit = |n: i32| {
        if side == RED {
            RED_DIGITS[n as usize]
        } else {
            BLACK_DIGITS[n as usize]
        }
    };
    let file = |c: i32| if side == RED { 9 - c } else { c + 1 };
    let (fr, fc, tr, tc) = (row(f), col(f), row(t), col(t));

    let mut same: Vec<i32> = (0..10)
        .filter(|&r| pos.sq[(r * 9 + fc) as usize] == p)
        .collect();
    let head = if same.len() > 1 {
        same.sort_by_key(|&r| if side == RED { r } else { -r });
        let rank = same.iter().position(|&r| r == fr).unwrap_or(0);
        let prefix = if rank == 0 {
            "前"
        } else if rank == same.len() - 1 {
            "後"
        } else {
            "中"
        };
        format!("{prefix}{name}")
    } else {
        format!("{name}{}", digit(file(fc)))
    };

    let forward = if side == RED { tr < fr } else { tr > fr };
    let (action, n) = if tr == fr {
        ("平", file(tc))
    } else if matches!(p.abs(), KNIGHT | BISHOP | ADVISOR) {
        (if forward { "進" } else { "退" }, file(tc))
    } else {
        (if forward { "進" } else { "退" }, (tr - fr).abs())
    };
    format!("{head}{action}{}", digit(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classic_openings() {
        let pos = Position::start();
        assert_eq!(chinese(&pos, mv(70, 67)), "炮二平五");
        assert_eq!(chinese(&pos, mv(1, 20)), "馬２進３");
        assert_eq!(chinese(&pos, mv(81, 72)), "俥九進一");
    }

    #[test]
    fn front_and_back_pieces() {
        let mut sq = [0i8; 90];
        sq[4] = -KING;
        sq[84] = KING;
        sq[38] = ROOK;
        sq[65] = ROOK;
        let pos = Position::from_board(sq, RED);
        assert_eq!(chinese(&pos, mv(38, 36)), "前俥平九");
        assert_eq!(chinese(&pos, mv(65, 74)), "後俥退一");
    }
}
