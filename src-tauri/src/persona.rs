use std::time::Duration;

use serde::Serialize;

use crate::engine::search::Style;

pub struct Lines {
    pub start: &'static [&'static str],
    pub capture: &'static [&'static str],
    pub check: &'static [&'static str],
    pub losing: &'static [&'static str],
    pub win: &'static [&'static str],
    pub lose: &'static [&'static str],
    pub resign: &'static [&'static str],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Start,
    Capture,
    Check,
    Losing,
    Win,
    Lose,
    Resign,
}

impl Lines {
    pub fn get(&self, event: Event) -> &'static [&'static str] {
        match event {
            Event::Start => self.start,
            Event::Capture => self.capture,
            Event::Check => self.check,
            Event::Losing => self.losing,
            Event::Win => self.win,
            Event::Lose => self.lose,
            Event::Resign => self.resign,
        }
    }
}

impl std::fmt::Debug for Lines {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Lines")
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Persona {
    pub id: String,
    pub name: String,
    pub title: String,
    pub quote: String,
    pub blurb: String,
    pub calc: u8,
    pub blunder: u8,
    pub attack: u8,
    pub defense: u8,
    pub draw: i8,
    pub resign_at: Option<i32>,
    pub custom: bool,
    #[serde(skip)]
    pub pace_ms: u64,
    #[serde(skip)]
    pub quiesce: bool,
    #[serde(skip)]
    pub overconfident: bool,
    #[serde(skip)]
    pub lines: &'static Lines,
}

pub const DRAW_LABELS: [&str; 5] = ["不和", "略求勝", "中立", "願和", "想和"];
const TOLERANCE: [i32; 6] = [0, 20, 50, 100, 180, 300];
const THINK_MS: [u64; 6] = [100, 100, 300, 600, 1000, 3000];
pub const CUSTOM_RESIGN_AT: i32 = 500;
pub const OVERCONFIDENT_LEAD: i32 = 150;
pub const STYLE_PER_STAR: i32 = 3;

static LIU_SHAN: Lines = Lines {
    start: &["此間樂，不思蜀。下棋嘛，輕鬆就好。", "相父不在，朕自己下下看。"],
    capture: &["咦，吃到了？", "這顆朕就收下了。"],
    check: &["將軍……這樣說對嗎？", "朕也會將軍了！"],
    losing: &["這盤好像不太妙……", "要不，咱們和了吧？"],
    win: &["朕贏了？快告訴相父！", "原來朕也挺厲害的。"],
    lose: &["輸了也好，回去聽曲。", "朕早就說不想下了。"],
    resign: &["朕降了，朕降了。", "打不過就降，這朕最拿手。"],
};

static ZHANG_FEI: Lines = Lines {
    start: &["燕人張翼德在此！誰敢與我決一死戰！", "少廢話，直接殺過來！"],
    capture: &["哈哈哈，痛快！", "擋我者死！"],
    check: &["吃俺一矛！", "看你往哪裡逃！"],
    losing: &["哇呀呀呀，氣煞我也！", "大哥，俺頂得住！"],
    win: &["哈哈哈，再來十盤！", "這才叫打仗！"],
    lose: &["不服！再來！", "俺只是喝多了。"],
    resign: &["……", "哼。"],
};

static GUAN_YU: Lines = Lines {
    start: &["關某溫酒斬華雄之時，你在何處？", "吾觀此局，如插標賣首耳。"],
    capture: &["土雞瓦犬罷了。", "此子已斬。"],
    check: &["過五關斬六將，豈懼你一將。", "納命來！"],
    losing: &["哼，一時大意。", "荊州之失，不會重演。"],
    win: &["不過如此。", "關某從未敗過。"],
    lose: &["大意了……大意失荊州。", "玉可碎而不可改其白。"],
    resign: &["……", "關某寧死不降。"],
};

static SIMA_YI: Lines = Lines {
    start: &["不急，慢慢來。", "老夫最擅長的，就是等。"],
    capture: &["這是你自己送上門的。", "沉得住氣的人，才吃得到。"],
    check: &["時候到了。", "等的就是這一步。"],
    losing: &["無妨，守住就好。", "能和，也是一種贏。"],
    win: &["你們都急，所以我贏。", "活得最久的，才是贏家。"],
    lose: &["老夫……輸了？", "終究還是急了一步。"],
    resign: &["……", "老夫不會降的。"],
};

static CAO_CAO: Lines = Lines {
    start: &["老驥伏櫪，志在千里。來吧。", "天下英雄，唯使君與操耳。"],
    capture: &["寧教我負天下人。", "此子，孤收下了。"],
    check: &["說曹操，曹操就到。", "你逃得掉嗎？"],
    losing: &["勝敗乃兵家常事。", "孤還有後手。"],
    win: &["天下歸心。", "對酒當歌，人生幾何！"],
    lose: &["孤竟敗於你手……好！", "割鬚棄袍也不過如此。"],
    resign: &["……", "孤從不言降。"],
};

static GENERIC: Lines = Lines {
    start: &["請指教。", "開始吧。"],
    capture: &["吃掉了。", "這顆我收下了。"],
    check: &["將軍！", "小心你的將。"],
    losing: &["情況不妙……", "還沒結束。"],
    win: &["承讓了。", "這盤是我的。"],
    lose: &["你贏了，佩服。", "下次再來。"],
    resign: &["我認輸。", "這盤我降了。"],
};

#[allow(clippy::too_many_arguments)]
fn builtin(
    id: &str,
    name: &str,
    title: &str,
    quote: &str,
    blurb: &str,
    stats: (u8, u8, u8, u8, i8),
    resign_at: Option<i32>,
    pace_ms: u64,
    overconfident: bool,
    lines: &'static Lines,
) -> Persona {
    let (calc, blunder, attack, defense, draw) = stats;
    Persona {
        id: id.into(),
        name: name.into(),
        title: title.into(),
        quote: quote.into(),
        blurb: blurb.into(),
        calc,
        blunder,
        attack,
        defense,
        draw,
        resign_at,
        custom: false,
        pace_ms,
        quiesce: blunder < 5,
        overconfident,
        lines,
    }
}

pub fn builtins() -> Vec<Persona> {
    vec![
        builtin("liu-shan", "劉禪", "蜀後主", "此間樂，不思蜀。", "最好相處的對手：算得淺、常漏子，落後一點就投降。", (1, 5, 1, 2, 2), Some(150), 800, false, &LIU_SHAN),
        builtin("zhang-fei", "張飛", "燕人", "燕人張翼德在此！", "一路衝殺不回頭，秒下、不求和，但破綻也多。", (2, 4, 5, 1, -2), None, 0, false, &ZHANG_FEI),
        builtin("guan-yu", "關羽", "武聖", "玉可碎而不可改其白。", "算得不差，但一領先就輕敵，大意失荊州。", (3, 2, 4, 3, -1), None, 1200, true, &GUAN_YU),
        builtin("sima-yi", "司馬懿", "冢虎", "老夫最擅長的，就是等。", "攻少守多、算得深，願意和棋，非常難輸。", (5, 0, 2, 5, 1), None, 0, false, &SIMA_YI),
        builtin("cao-cao", "曹操", "魏武帝", "老驥伏櫪，志在千里。", "攻守兼備的最終頭目：算得深、攻得狠，也守得住。", (5, 0, 5, 5, -1), None, 0, false, &CAO_CAO),
    ]
}

pub fn builtin_by_id(id: &str) -> Option<Persona> {
    builtins().into_iter().find(|p| p.id == id)
}

pub struct CustomSpec {
    pub id: i64,
    pub name: String,
    pub calc: u8,
    pub blunder: u8,
    pub attack: u8,
    pub defense: u8,
    pub draw: i8,
    pub resign: bool,
}

pub fn custom_id(id: i64) -> String {
    format!("custom-{id}")
}

pub fn parse_custom_id(id: &str) -> Option<i64> {
    id.strip_prefix("custom-")?.parse().ok()
}

pub fn from_custom(spec: &CustomSpec) -> Persona {
    let draw_label = DRAW_LABELS[(spec.draw + 2).clamp(0, 4) as usize];
    let blurb = format!(
        "自創對手：算 {}、穩 {}、攻 {}、守 {}，{}，{}。",
        spec.calc,
        5 - spec.blunder,
        spec.attack,
        spec.defense,
        draw_label,
        if spec.resign { "落後很多會投降" } else { "不投降" }
    );
    Persona {
        id: custom_id(spec.id),
        name: spec.name.clone(),
        title: "自創".into(),
        quote: String::new(),
        blurb,
        calc: spec.calc,
        blunder: spec.blunder,
        attack: spec.attack,
        defense: spec.defense,
        draw: spec.draw,
        resign_at: spec.resign.then_some(CUSTOM_RESIGN_AT),
        custom: true,
        pace_ms: 0,
        quiesce: spec.blunder < 5,
        overconfident: false,
        lines: &GENERIC,
    }
}

impl Persona {
    pub fn style(&self) -> Style {
        Style {
            attack: self.attack as i32 * STYLE_PER_STAR,
            defense: self.defense as i32 * STYLE_PER_STAR,
            contempt: -(self.draw as i32) * 20,
            quiesce: self.quiesce,
        }
    }

    pub fn think_time(&self) -> Duration {
        Duration::from_millis(THINK_MS[self.calc.min(5) as usize])
    }

    pub fn tolerance(&self, ahead_by: i32) -> i32 {
        let boost = if self.overconfident && ahead_by > OVERCONFIDENT_LEAD { 2 } else { 0 };
        TOLERANCE[(self.blunder + boost).min(5) as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_persona_has_every_line() {
        let events = [Event::Start, Event::Capture, Event::Check, Event::Losing, Event::Win, Event::Lose, Event::Resign];
        for p in builtins() {
            for e in events {
                assert!(!p.lines.get(e).is_empty(), "{} lacks {:?}", p.name, e);
            }
        }
    }

    #[test]
    fn builtins_are_ordered_weak_to_strong() {
        let strength: Vec<i32> = builtins().iter().map(|p| p.calc as i32 * 2 - p.blunder as i32).collect();
        assert!(strength.windows(2).all(|w| w[0] <= w[1]), "{strength:?}");
    }

    #[test]
    fn guan_yu_gets_careless_when_ahead() {
        let guan = builtin_by_id("guan-yu").unwrap();
        assert!(guan.tolerance(300) > guan.tolerance(0));
        let sima = builtin_by_id("sima-yi").unwrap();
        assert_eq!(sima.tolerance(300), 0);
    }

    #[test]
    fn custom_ids_round_trip() {
        assert_eq!(parse_custom_id(&custom_id(42)), Some(42));
        assert_eq!(parse_custom_id("cao-cao"), None);
    }
}
