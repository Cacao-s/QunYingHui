# QunYingHui 群英會

Play Xiangqi against Three Kingdoms legends. Each hero is a different AI with its own strength and style.

QunYingHui (群英會) is a Chinese chess (Xiangqi) game where every AI opponent is a hero of the Three Kingdoms. Each hero is rated on three axes: **算** (calculation, how deep it searches), **攻** (attack), and **守** (defense). The final boss, Cao Cao, is maxed out on all three.

## 功能

- 輸入名號就能開始下，密碼可以不填；有填密碼的棋手，切換時才需要輸入
- 重開程式自動以上次的棋手登入，不必再輸入密碼
- 可以切換棋手，每位棋手各自保留戰績與最近對局
- 對局中途關掉程式，下次打開會接著下
- 規格與規劃文件在 `docs/`（連到 dev_docs 的 `qunyinghui` 資料夾，由 dev_docs 的 `bootstrap.sh` 建立）
- 目前的對手：曹操（算 5、攻 5、守 5）

## 技術

- Tauri 2：Rust 後端，前端是純 HTML/CSS/JS（沒有 npm）
- SQLite（`rusqlite` bundled）：桌面版的 `qunyinghui.db` 放在 exe 旁邊，iOS 放在 app data 目錄
- 密碼用 Argon2 雜湊，不存明碼
- AI 引擎用 Rust 自己寫：negamax、alpha-beta、PVS、iterative deepening、置換表、quiescence、null move、LMR，再加上依人物「攻／守」權重調整的評估函數。開局 3 秒約能算到 11～12 層

## 規則

- 同一局面重複三次：一方長將、長捉（或一將一捉）判負，否則判和
- 六十回合（120 步）沒有吃子判和
- 內建開局庫（10 條常見布局），AI 依人物的攻、守挑布局，每盤會變化
- 可以悔棋，一次退回自己的上一步和 AI 的回應，戰績會記悔棋次數

## Windows 開發

環境需求與 WorkLog 相同：Visual Studio Build Tools（C++ 桌面開發）、Rust（`stable-msvc`）、`cargo install tauri-cli --version "^2"`。

```
cd src-tauri
cargo tauri dev            # 開發
cargo test --release       # 測試（含 perft 走法驗證，要 release 才快）
cargo tauri build          # 產生 src-tauri/target/release/qunyinghui.exe
```

## iOS（要在 macOS 上做）

```
xcode-select --install                     # 另外從 App Store 裝 Xcode
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
cargo install tauri-cli --version "^2"
cd src-tauri
cargo tauri ios init
cargo tauri ios dev                        # 模擬器或接上的 iPhone
cargo tauri ios build                      # 要在 Xcode 設定 Apple 開發者 Team
```

`icons/ios/` 已經產生好了。iOS 流程還沒有在 Mac 上實際跑過。
