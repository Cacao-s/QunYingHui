use std::time::Duration;

use serde::Serialize;

use crate::engine::search::Style;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Persona {
    pub id: &'static str,
    pub name: &'static str,
    pub title: &'static str,
    pub quote: &'static str,
    pub blurb: &'static str,
    pub calc: u8,
    pub attack: u8,
    pub defense: u8,
}

pub const PERSONAS: &[Persona] = &[Persona {
    id: "cao-cao",
    name: "曹操",
    title: "魏武帝",
    quote: "老驥伏櫪，志在千里。",
    blurb: "攻守兼備的最終頭目：算得深、攻得狠，也守得住。",
    calc: 5,
    attack: 5,
    defense: 5,
}];

pub fn find(id: &str) -> Option<&'static Persona> {
    PERSONAS.iter().find(|p| p.id == id)
}

impl Persona {
    pub fn style(&self) -> Style {
        Style {
            attack: self.attack as i32 * 14,
            defense: self.defense as i32 * 14,
            contempt: (self.attack as i32 - self.defense as i32 + 3) * 8,
        }
    }

    pub fn think_time(&self) -> Duration {
        let ms = [100, 300, 600, 1000, 2000, 3000][self.calc.min(5) as usize];
        Duration::from_millis(ms)
    }
}
