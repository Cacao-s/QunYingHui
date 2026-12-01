use std::time::Duration;

use serde::Serialize;

use crate::engine::board::{CANNON, KNIGHT, ROOK};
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

pub const EVENTS: [Event; 7] = [
    Event::Start,
    Event::Capture,
    Event::Check,
    Event::Losing,
    Event::Win,
    Event::Lose,
    Event::Resign,
];
pub const LINE_MAX_CHARS: usize = 40;

impl Event {
    pub fn index(self) -> usize {
        EVENTS.iter().position(|&e| e == self).expect("listed")
    }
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
    pub resign_within: u8,
    pub surrender_checks: u8,
    pub custom: bool,
    pub favorite: i8,
    pub trade: i8,
    pub daring: u8,
    pub think_ms: u64,
    #[serde(skip)]
    pub pace_ms: u64,
    #[serde(skip)]
    pub quiesce: bool,
    #[serde(skip)]
    pub overconfident: bool,
    #[serde(skip)]
    pub lines: &'static Lines,
    pub custom_lines: Vec<Option<String>>,
}

pub const DRAW_LABELS: [&str; 5] = ["不和", "略求勝", "中立", "願和", "想和"];
const TOLERANCE: [i32; 6] = [0, 20, 50, 100, 180, 300];
const THINK_MS: [u64; 6] = [100, 100, 300, 600, 1000, 3000];
pub const MAX_RESIGN_WITHIN: u8 = 5;
pub const OVERCONFIDENT_LEAD: i32 = 150;
pub const STYLE_PER_STAR: i32 = 3;
pub const DARING_PER_LEVEL: i32 = 12;

static LIU_SHAN: Lines = Lines {
    start: &[
        "此間樂，不思蜀。下棋嘛，輕鬆就好。",
        "相父不在，朕自己下下看。",
    ],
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

static LU_BU: Lines = Lines {
    start: &["人中呂布，馬中赤兔！誰敢一戰？", "方天畫戟在此，速來受死！"],
    capture: &["螻蟻也敢擋我？", "哈哈哈，再來！"],
    check: &["方天畫戟到了！", "轅門射戟都中，何況你的將？"],
    losing: &["可惡……吾豈能敗於此！", "赤兔，給我衝！"],
    win: &["天下無人能擋我！", "無雙之勇，誰能比肩？"],
    lose: &["縛太急，乞緩之！", "白門樓……又是白門樓。"],
    resign: &["……", "呂布從不投降！"],
};

static ZHAO_YUN: Lines = Lines {
    start: &["吾乃常山趙子龍也！", "願與閣下一較高下。"],
    capture: &["此子已破。", "一身是膽，何懼之有？"],
    check: &["長坂坡前，七進七出！", "將軍，請小心。"],
    losing: &["不可輕敵，穩住陣腳。", "子龍還撐得住。"],
    win: &["承讓了。", "子龍幸不辱命。"],
    lose: &["勝敗乃兵家常事。", "子龍佩服。"],
    resign: &["子龍認輸。", "此局是在下輸了。"],
};

static ZHOU_YU: Lines = Lines {
    start: &["曲有誤，周郎顧。來吧。", "赤壁一把火，今日再燒一次。"],
    capture: &["東風已至。", "火燒連營，片甲不留。"],
    check: &["火攻！", "看你如何脫身。"],
    losing: &["既生瑜……", "此局尚有轉機。"],
    win: &["談笑間，檣櫓灰飛煙滅。", "江東子弟，無往不利。"],
    lose: &["既生瑜，何生亮！", "天不助我……"],
    resign: &["瑜認輸。", "今日之敗，來日必報。"],
};

static ZHUGE_LIANG: Lines = Lines {
    start: &["亮願與閣下對弈一局。", "羽扇綸巾，請。"],
    capture: &["一切盡在亮的算計之中。", "此子，亮早有安排。"],
    check: &["八陣圖已成。", "將軍，此局已定。"],
    losing: &["出師未捷……", "亮還有錦囊妙計。"],
    win: &["運籌帷幄之中，決勝千里之外。", "閣下棋藝不凡，亮僥倖。"],
    lose: &["謀事在人，成事在天。", "亮輸了，心服口服。"],
    resign: &["亮認輸。", "此局，亮甘拜下風。"],
};

static SILENT: Lines = Lines {
    start: &[],
    capture: &[],
    check: &[],
    losing: &[],
    win: &[],
    lose: &[],
    resign: &[],
};

pub const LINE_TEMPLATES: [&[&str]; 7] = [
    &["請指教。", "開始吧。", "今日就分個高下。", "棋盤上見真章。"],
    &[
        "這顆我收下了。",
        "吃掉了。",
        "破綻在此。",
        "送上門來，豈有不收之理。",
    ],
    &["將軍！", "小心你的將。", "看你如何應對。", "九宮已危。"],
    &[
        "情況不妙……",
        "還沒結束。",
        "撐住，還有機會。",
        "且慢，容我想想。",
    ],
    &["承讓了。", "這盤是我的。", "好棋，謝謝指教。", "勝負已分。"],
    &[
        "佩服，下次再來。",
        "技不如人，甘拜下風。",
        "這盤輸得心服口服。",
        "回去再練練。",
    ],
    &[
        "我認輸。",
        "這盤我降了。",
        "大勢已去，就此罷手。",
        "不必再下了。",
    ],
];

pub fn default_custom_lines() -> Vec<Option<String>> {
    LINE_TEMPLATES
        .iter()
        .map(|t| Some(t[0].to_string()))
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn builtin(
    id: &str,
    name: &str,
    title: &str,
    quote: &str,
    blurb: &str,
    stats: (u8, u8, u8, u8, i8),
    resign_within: u8,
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
        resign_within,
        surrender_checks: 0,
        custom: false,
        favorite: 0,
        trade: 0,
        daring: 0,
        think_ms: THINK_MS[calc.min(5) as usize],
        pace_ms,
        quiesce: blunder < 5,
        overconfident,
        lines,
        custom_lines: Vec::new(),
    }
}

impl Persona {
    fn flavor(mut self, favorite: i8, trade: i8, daring: u8) -> Self {
        self.favorite = favorite;
        self.trade = trade;
        self.daring = daring;
        self
    }

    fn timid(mut self, checks: u8) -> Self {
        self.surrender_checks = checks;
        self
    }

    fn thinking(mut self, ms: u64) -> Self {
        self.think_ms = ms;
        self
    }
}

pub fn builtins() -> Vec<Persona> {
    vec![
        builtin(
            "liu-shan",
            "劉禪",
            "蜀後主",
            "此間樂，不思蜀。",
            "最好相處的對手：算得淺、常漏子；被將軍五次就投降（自己領先時被將不算）。",
            (1, 5, 1, 2, 2),
            0,
            800,
            false,
            &LIU_SHAN,
        )
        .timid(5),
        builtin(
            "zhang-fei",
            "張飛",
            "燕人",
            "燕人張翼德在此！",
            "一路衝殺不回頭，秒下、不求和，但破綻也多。",
            (2, 4, 5, 1, -2),
            0,
            0,
            false,
            &ZHANG_FEI,
        )
        .flavor(0, -1, 3),
        builtin(
            "lu-bu",
            "呂布",
            "飛將",
            "人中呂布，馬中赤兔。",
            "三國第一猛將：攻得兇、守得鬆，有勇無謀，從不求和、也從不投降。",
            (3, 3, 5, 1, -2),
            0,
            0,
            false,
            &LU_BU,
        )
        .flavor(0, -1, 3),
        builtin(
            "guan-yu",
            "關羽",
            "武聖",
            "玉可碎而不可改其白。",
            "算得不差，但一領先就輕敵，大意失荊州。",
            (3, 2, 4, 3, -1),
            0,
            1200,
            true,
            &GUAN_YU,
        )
        .flavor(ROOK, 0, 1),
        builtin(
            "zhao-yun",
            "趙雲",
            "常勝將軍",
            "吾乃常山趙子龍也！",
            "攻守穩健、極少失誤，一身是膽卻不冒進；看出三步內要被將死才認輸。",
            (3, 1, 3, 4, 0),
            3,
            600,
            false,
            &ZHAO_YUN,
        )
        .flavor(KNIGHT, 0, 0),
        builtin(
            "zhou-yu",
            "周瑜",
            "美周郎",
            "既生瑜，何生亮！",
            "算得深、攻勢凌厲，偏好中炮開局；看出三步內要被將死才認輸。",
            (4, 1, 4, 3, 0),
            3,
            800,
            false,
            &ZHOU_YU,
        )
        .flavor(CANNON, 0, 1),
        builtin(
            "sima-yi",
            "司馬懿",
            "冢虎",
            "老夫最擅長的，就是等。",
            "攻少守多、算得深，願意和棋，非常難輸；看出兩步內要被將死才認輸。",
            (5, 0, 2, 5, 1),
            2,
            0,
            false,
            &SIMA_YI,
        )
        .flavor(0, 2, 0)
        .thinking(3000),
        builtin(
            "zhuge-liang",
            "諸葛亮",
            "臥龍",
            "鞠躬盡瘁，死而後已。",
            "算得最深、幾乎不失誤，攻守都有、布局多變；看出三步內要被將死才認輸。",
            (5, 0, 4, 3, 0),
            3,
            0,
            false,
            &ZHUGE_LIANG,
        )
        .flavor(0, 1, 0)
        .thinking(4000),
        builtin(
            "cao-cao",
            "曹操",
            "魏武帝",
            "老驥伏櫪，志在千里。",
            "攻守兼備的最終頭目：算得深、攻得狠，也守得住，絕不投降。",
            (5, 0, 5, 5, -1),
            0,
            0,
            false,
            &CAO_CAO,
        )
        .flavor(0, 1, 0)
        .thinking(5000),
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
    pub resign: u8,
    pub lines: Vec<Option<String>>,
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
        if spec.resign == 0 {
            "絕不投降".to_string()
        } else {
            format!("看出 {} 步內要被將死就投降", spec.resign)
        }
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
        resign_within: spec.resign.min(MAX_RESIGN_WITHIN),
        surrender_checks: 0,
        custom: true,
        pace_ms: 0,
        quiesce: spec.blunder < 5,
        overconfident: false,
        lines: &SILENT,
        custom_lines: if spec.lines.is_empty() {
            default_custom_lines()
        } else {
            spec.lines.clone()
        },
        favorite: 0,
        trade: 0,
        daring: 0,
        think_ms: THINK_MS[spec.calc.min(5) as usize],
    }
}

impl Persona {
    pub fn style(&self) -> Style {
        Style {
            attack: self.attack as i32 * STYLE_PER_STAR + self.daring as i32 * DARING_PER_LEVEL,
            defense: self.defense as i32 * STYLE_PER_STAR,
            contempt: -(self.draw as i32) * 20,
            quiesce: self.quiesce,
            favorite: self.favorite,
            trade: self.trade as i32,
        }
    }

    pub fn line(&self, event: Event, roll: u64) -> Option<String> {
        if self.custom {
            return self
                .custom_lines
                .get(event.index())
                .cloned()
                .flatten()
                .filter(|t| !t.trim().is_empty());
        }
        let lines = self.lines.get(event);
        (!lines.is_empty()).then(|| lines[(roll % lines.len() as u64) as usize].to_string())
    }

    pub fn think_time(&self) -> Duration {
        Duration::from_millis(self.think_ms)
    }

    pub fn tolerance(&self, ahead_by: i32) -> i32 {
        let boost = if self.overconfident && ahead_by > OVERCONFIDENT_LEAD {
            2
        } else {
            0
        };
        TOLERANCE[(self.blunder + boost).min(5) as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_persona_has_every_line() {
        let events = [
            Event::Start,
            Event::Capture,
            Event::Check,
            Event::Losing,
            Event::Win,
            Event::Lose,
            Event::Resign,
        ];
        for p in builtins() {
            for e in events {
                assert!(!p.lines.get(e).is_empty(), "{} lacks {:?}", p.name, e);
            }
        }
    }

    #[test]
    fn builtins_are_ordered_weak_to_strong() {
        let strength: Vec<i32> = builtins()
            .iter()
            .map(|p| p.calc as i32 * 2 - p.blunder as i32)
            .collect();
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
    fn custom_heroes_say_only_what_the_player_wrote() {
        let mut lines = vec![None; 7];
        lines[Event::Lose.index()] = Some("下次再戰！".to_string());
        lines[Event::Win.index()] = Some("   ".to_string());
        let spec = CustomSpec {
            id: 1,
            name: "小喬".into(),
            calc: 2,
            blunder: 2,
            attack: 3,
            defense: 3,
            draw: 0,
            resign: 0,
            lines,
        };
        let hero = from_custom(&spec);
        assert_eq!(hero.line(Event::Lose, 0).as_deref(), Some("下次再戰！"));
        assert_eq!(hero.line(Event::Win, 0), None);
        assert_eq!(hero.line(Event::Start, 1), None);
        let legacy = from_custom(&CustomSpec {
            lines: Vec::new(),
            ..spec
        });
        assert_eq!(
            legacy.line(Event::Start, 0).as_deref(),
            Some(LINE_TEMPLATES[0][0])
        );
        let cao = builtin_by_id("cao-cao").unwrap();
        assert!(CAO_CAO
            .start
            .contains(&cao.line(Event::Start, 1).unwrap().as_str()));
    }

    #[test]
    fn custom_ids_round_trip() {
        assert_eq!(parse_custom_id(&custom_id(42)), Some(42));
        assert_eq!(parse_custom_id("cao-cao"), None);
    }
}
