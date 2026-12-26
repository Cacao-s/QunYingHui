use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rusqlite::params;
use serde::Serialize;
use tauri::test::MockRuntime;
use tauri::{App, Manager, State};

use crate::ai;
use crate::commands::{self as c, AppState};
use crate::db;
use crate::engine::board::{Position, BLACK, RED};
use crate::engine::search::Searcher;
use crate::game;
use crate::persona;
use crate::store;

struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn env(name: &str, fallback: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(fallback)
}

fn out_dir() -> PathBuf {
    let dir = std::env::var("QYH_STRESS_OUT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir().join("qyh-stress"));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn memory_mb(field: &str) -> f64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with(field))
                .and_then(|l| l.split_whitespace().nth(1)?.parse::<f64>().ok())
        })
        .map(|kb| kb / 1024.0)
        .unwrap_or(0.0)
}

fn measure<T: Serialize>(name: &str, times: usize, mut run: impl FnMut(usize) -> T) -> T {
    let _ = std::fs::write("/proc/self/clear_refs", "5");
    let before = memory_mb("VmRSS");
    let mut took = Vec::with_capacity(times);
    let mut last = None;
    for i in 0..times {
        let start = Instant::now();
        let value = run(i);
        let json = serde_json::to_vec(&value).unwrap();
        took.push(start.elapsed().as_secs_f64() * 1000.0);
        last = Some((value, json.len()));
    }
    took.sort_by(f64::total_cmp);
    let (value, bytes) = last.unwrap();
    println!(
        "PERF {{\"step\":\"{name}\",\"median_ms\":{:.2},\"max_ms\":{:.2},\"json_kb\":{:.0},\"peak_mb\":{:.0},\"over_mb\":{:.0}}}",
        took[times / 2],
        took[times - 1],
        bytes as f64 / 1024.0,
        memory_mb("VmHWM"),
        memory_mb("VmHWM") - before,
    );
    value
}

fn playout(dice: &mut Dice, plies: usize) -> Vec<u16> {
    let mut pos = Position::start();
    let mut moves = Vec::with_capacity(plies);
    while moves.len() < plies {
        if game::ending(&mut pos).is_some() {
            if moves.len() * 10 >= plies * 9 {
                break;
            }
            pos = Position::start();
            moves.clear();
        }
        let legal = pos.legal_moves();
        let m = legal[dice.below(legal.len() as u64) as usize];
        pos.make(m);
        moves.push(m);
    }
    moves
}

const OTHERS: [&str; 2] = ["乙", "丙"];
const CUSTOMS: usize = 100;
const LONG: usize = 300;

struct World {
    me: i64,
    guarded: i64,
    long_done: i64,
    long_open: i64,
}

fn build_world(path: &Path, games: usize) -> World {
    let _ = std::fs::remove_file(path);
    let conn = db::open(path).unwrap();
    conn.execute_batch("BEGIN").unwrap();
    let me = store::create_user(&conn, "甲", None).unwrap();
    let mut users = vec![me];
    for name in OTHERS {
        users.push(store::create_user(&conn, name, None).unwrap());
    }
    let guarded = store::create_user(&conn, "丁", Some("secret")).unwrap();
    let heroes: Vec<String> = persona::builtins().into_iter().map(|p| p.id).collect();
    let mut customs = Vec::new();
    for i in 0..CUSTOMS {
        let spec = persona::CustomSpec {
            id: 0,
            name: format!("自創{i}"),
            calc: 1 + (i % 5) as u8,
            blunder: (i % 5) as u8,
            attack: 3,
            defense: 3,
            draw: 0,
            resign: 3,
            lines: persona::default_custom_lines(),
        };
        let id = store::create_custom(&conn, me, &spec).unwrap();
        customs.push(persona::from_custom(&persona::CustomSpec { id, ..spec }).id);
    }
    let mut dice = Dice(20261226);
    let mut insert = |user: i64, i: usize, moves: &[u16], finished: bool| -> i64 {
        let opponent = if user == me && dice.below(4) == 0 {
            &customs[dice.below(customs.len() as u64) as usize]
        } else {
            &heroes[dice.below(heroes.len() as u64) as usize]
        };
        let seat = (dice.below(8) == 0).then(|| &heroes[dice.below(9) as usize]);
        let day = i as i64 * 700 / games.max(1) as i64;
        let at = |minute: i64| {
            (chrono::NaiveDate::from_ymd_opt(2025, 1, 1)
                .unwrap()
                .and_hms_opt(8, 0, 0)
                .unwrap()
                + chrono::Duration::days(day)
                + chrono::Duration::seconds((i % 720) as i64 * 60 + minute * 60))
            .format("%Y-%m-%d %H:%M:%S")
            .to_string()
        };
        let result = ["win", "loss", "draw"][dice.below(3) as usize];
        let hand = (0..moves.len())
            .step_by(4)
            .map(|p| p.to_string())
            .collect::<Vec<_>>()
            .join(",");
        conn.execute(
            "INSERT INTO games (user_id, opponent_id, player_color, moves, result, reason, started_at, ended_at, undo_count, seat, handicap, ranked, hand_plies)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                user,
                opponent,
                if dice.below(2) == 0 { RED } else { BLACK },
                store::encode_moves(moves),
                finished.then_some(result),
                finished.then_some("將死"),
                at(0),
                finished.then(|| at(20)),
                (dice.below(6) == 0) as i64,
                seat,
                "",
                dice.below(12) != 0,
                seat.map(|_| hand).unwrap_or_default(),
            ],
        )
        .unwrap();
        conn.last_insert_rowid()
    };
    let mut pick = Dice(7);
    for i in 0..games {
        let user = match pick.below(10) {
            0..=3 => users[0],
            4..=6 => users[1],
            _ => users[2],
        };
        let plies = if pick.below(20) == 0 {
            LONG
        } else {
            40 + pick.below(120) as usize
        };
        let moves = playout(&mut pick, plies);
        insert(user, i, &moves, true);
    }
    for i in 0..30 {
        let moves = playout(&mut pick, 40);
        insert(me, games - 1 - i, &moves, false);
    }
    let long = playout(&mut pick, LONG);
    let long_done = insert(me, games, &long, true);
    let long_open = insert(me, games, &long, false);
    conn.execute(
        "UPDATE games SET player_color = ?1, opponent_id = 'liu-shan', seat = NULL, ranked = 1 WHERE id IN (?2, ?3)",
        params![if long.len() % 2 == 0 { RED } else { BLACK }, long_done, long_open],
    )
    .unwrap();
    store::set_current_user(&conn, me).unwrap();
    conn.execute_batch("COMMIT").unwrap();
    World {
        me,
        guarded,
        long_done,
        long_open,
    }
}

fn launch(path: &Path) -> App<MockRuntime> {
    let app = tauri::test::mock_app();
    app.manage(AppState {
        conn: Mutex::new(db::open(path).unwrap()),
        searcher: Mutex::new(Some(Searcher::for_play())),
    });
    app
}

fn save<T: Serialize>(name: &str, value: &T) {
    let dir = out_dir().join("fixtures");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join(format!("{name}.json")),
        serde_json::to_vec(value).unwrap(),
    )
    .unwrap();
}

#[test]
#[ignore]
fn stress_commands() {
    let path = out_dir().join("stress.db");
    let games = env("QYH_STRESS_GAMES", 5000) as usize;
    let started = Instant::now();
    let world = build_world(&path, games);
    println!(
        "world: {games} finished games, {:.1} MB, built in {:.1} s",
        std::fs::metadata(&path).unwrap().len() as f64 / 1048576.0,
        started.elapsed().as_secs_f64()
    );
    measure("open the database", 10, |_| {
        db::open(&path).map(|_| 0).unwrap()
    });
    let app = launch(&path);
    let state = || -> State<AppState> { app.state::<AppState>() };
    println!("memory at rest: {:.0} MB", memory_mb("VmRSS"));

    save(
        "bootstrap",
        &measure("bootstrap", 20, |_| c::bootstrap(state()).unwrap()),
    );
    save(
        "session",
        &measure("session", 20, |_| c::session(state()).unwrap()),
    );
    let heroes: Vec<String> = persona::builtins().into_iter().map(|p| p.id).collect();
    measure("select_opponent", 18, |i| {
        c::select_opponent(state(), heroes[i % heroes.len()].clone()).unwrap()
    });
    measure("select_seat", 18, |i| {
        c::select_seat(state(), Some(heroes[i % heroes.len()].clone())).unwrap()
    });
    c::select_seat(state(), None).unwrap();
    save(
        "game_list",
        &measure("game_list", 20, |_| c::game_list(state()).unwrap()),
    );
    save(
        "game_scores",
        &measure("game_scores", 20, |_| c::game_scores(state()).unwrap()),
    );
    save(
        "chronicle",
        &measure("chronicle", 20, |_| c::chronicle(state()).unwrap()),
    );
    save(
        "game_replay",
        &measure("game_replay, 300 plies", 20, |_| {
            c::game_replay(state(), world.long_done).unwrap()
        }),
    );
    let opened = measure("resume_game, 300 plies", 20, |_| {
        c::resume_game(state(), world.long_open).unwrap()
    });
    let view = opened.game.expect("resumed game");
    assert_eq!(view.id, world.long_open);
    let long: Vec<u16> = {
        let conn = state().inner().conn.lock().unwrap();
        store::ongoing_by_id(&conn, world.me, world.long_open)
            .unwrap()
            .unwrap()
            .moves
    };
    let rewind = |moves: &[u16]| {
        let conn = state().inner().conn.lock().unwrap();
        conn.execute(
            "UPDATE games SET result = NULL, reason = NULL, ended_at = NULL WHERE id = ?1",
            [world.long_open],
        )
        .unwrap();
        store::save_moves(&conn, world.long_open, moves).unwrap();
    };
    let [from, to] = view.legal[0];
    let mut times = Vec::new();
    for _ in 0..20 {
        let start = Instant::now();
        c::play_move(state(), from, to).unwrap();
        times.push(start.elapsed().as_secs_f64() * 1000.0);
        rewind(&long);
    }
    times.sort_by(f64::total_cmp);
    println!(
        "PERF {{\"step\":\"play_move, 300 plies\",\"median_ms\":{:.2},\"max_ms\":{:.2}}}",
        times[10], times[19]
    );
    let mut times = Vec::new();
    for _ in 0..20 {
        let start = Instant::now();
        c::undo_move(state()).unwrap();
        times.push(start.elapsed().as_secs_f64() * 1000.0);
        rewind(&long);
    }
    times.sort_by(f64::total_cmp);
    println!(
        "PERF {{\"step\":\"undo_move, 300 plies\",\"median_ms\":{:.2},\"max_ms\":{:.2}}}",
        times[10], times[19]
    );
    c::resign(state()).unwrap();
    save("after_resign", &c::session(state()).unwrap());
    measure("branch_from, 299 plies", 10, |_| {
        c::branch_from(state(), world.long_done, long.len() - 1).unwrap()
    });
    {
        let conn = state().inner().conn.lock().unwrap();
        conn.execute("DELETE FROM games WHERE result IS NULL", [])
            .unwrap();
    }
    save(
        "start_game",
        &measure("start_game", 20, |_| {
            c::start_game(state(), "cao-cao".into(), RED, None).unwrap()
        }),
    );
    measure("resign, then session", 10, |_| {
        c::resign(state()).unwrap();
        let fresh = c::session(state()).unwrap();
        c::start_game(state(), "cao-cao".into(), RED, None).unwrap();
        fresh
    });
    measure("create_opponent", 10, |i| {
        c::create_opponent(state(), format!("新{i}"), 3, 3, 3, 3, 0, 3, None).unwrap()
    });
    measure("reset_hero_ratings", 5, |_| {
        c::reset_hero_ratings(state()).unwrap()
    });
    measure("login with a password", 5, |_| {
        c::login(state(), world.guarded, Some("secret".into())).unwrap()
    });
    println!("memory at the end: {:.0} MB", memory_mb("VmRSS"));
}

fn selfplay(plies: usize) -> Vec<u16> {
    let mut hero = persona::builtin_by_id("cao-cao").unwrap();
    hero.think_ms = 10;
    let mut searcher = Searcher::new(16);
    let mut dice = Dice(3);
    let mut pos = Position::start();
    let mut moves = Vec::new();
    while moves.len() < plies && game::ending(&mut pos).is_none() {
        let Some(d) = ai::decide(&mut pos, &hero, &mut searcher, dice.next()) else {
            break;
        };
        pos.make(d.mv);
        moves.push(d.mv);
    }
    moves
}

#[test]
#[ignore]
fn stress_ai() {
    let mut searcher = Searcher::new(20);
    let full = selfplay(400);
    println!("self-play game: {} plies", full.len());
    let mut worst: f64 = 0.0;
    for hero in persona::builtins() {
        for share in [0, 10, 40, 70, 95] {
            let plies = full.len() * share / 100;
            let mut pos = game::replay(&[], &full[..plies]).unwrap();
            let start = Instant::now();
            let d = ai::decide(&mut pos, &hero, &mut searcher, 1).unwrap();
            let ms = start.elapsed().as_secs_f64() * 1000.0;
            worst = worst.max(ms - hero.think_ms as f64);
            println!(
                "PERF {{\"step\":\"{} at ply {plies}\",\"think_ms\":{},\"took_ms\":{ms:.0},\"book\":{},\"depth\":{},\"nodes\":{}}}",
                hero.id, hero.think_ms, d.info.book, d.info.depth, d.info.nodes
            );
        }
    }
    println!("longest overrun: {worst:.1} ms");
}

#[test]
#[ignore]
fn stress_switch_while_thinking() {
    let path = out_dir().join("switch.db");
    let _ = std::fs::remove_file(&path);
    let app = launch(&path);
    let moves = selfplay(31);
    {
        let state = app.state::<AppState>();
        let conn = state.conn.lock().unwrap();
        let me = store::create_user(&conn, "甲", None).unwrap();
        store::set_current_user(&conn, me).unwrap();
        for id in ["cao-cao", "zhang-fei"] {
            let g = store::create_game(&conn, me, id, RED, None).unwrap();
            store::save_moves(&conn, g, &moves).unwrap();
        }
    }
    let alone = {
        c::select_opponent(app.state::<AppState>(), "zhang-fei".into()).unwrap();
        let start = Instant::now();
        c::ai_move(app.state::<AppState>()).unwrap();
        start.elapsed()
    };
    c::select_opponent(app.state::<AppState>(), "cao-cao".into()).unwrap();
    {
        let state = app.state::<AppState>();
        let conn = state.conn.lock().unwrap();
        conn.execute(
            "UPDATE games SET moves = ?1 WHERE opponent_id = 'zhang-fei'",
            [store::encode_moves(&moves)],
        )
        .unwrap();
    }
    let handle = app.handle().clone();
    let slow = std::thread::spawn(move || c::ai_move(handle.state::<AppState>()).map(|v| v.id));
    std::thread::sleep(Duration::from_millis(200));
    let start = Instant::now();
    c::select_opponent(app.state::<AppState>(), "zhang-fei".into()).unwrap();
    let selected = start.elapsed();
    c::ai_move(app.state::<AppState>()).unwrap();
    println!(
        "PERF {{\"step\":\"zhang-fei moves after a switch from cao-cao in thought\",\"alone_ms\":{},\"switch_ms\":{},\"answer_ms\":{}}}",
        alone.as_millis(),
        selected.as_millis(),
        start.elapsed().as_millis()
    );
    println!("the first game's move: {:?}", slow.join().unwrap());
}
