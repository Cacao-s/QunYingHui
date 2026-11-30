# QunYingHui 群英會

Play Xiangqi against Three Kingdoms legends. Each hero is a different AI with its own strength and style.

QunYingHui (群英會) is a Chinese chess (Xiangqi) game where every AI opponent is a hero of the Three Kingdoms. Each hero has a strength (how deep it calculates, how steady it is) and a style (attack, defense, attitude to draws, favourite pieces). Their starting ratings were measured by letting the heroes play each other; Cao Cao, the final boss, comes out on top.

## 功能

**棋手**
- 輸入名號就能開始下，密碼可以不填；有密碼的帳號，切換時才要輸入
- 重開程式自動以上次的棋手登入
- 右上「我方：名字 ▾」選單：直接換帳號、打開竹帛錄、還原所有 AI 分數、回登入畫面
- 點將出陣：選一位人物替自己出陣（例如曹操打曹操），按「下一步」一步一步看，不計分

**對手**
- 9 位人物，由弱到強：劉禪、張飛、呂布、關羽、趙雲、周瑜、司馬懿、諸葛亮、曹操
- 每位有強度（算、穩）、棋風（攻、守、和棋態度、愛用的棋子、換子習慣、棄子搶攻）、台詞、認輸時機與思考節奏
- 自創對手：自己調參數與台詞（每句可從範本選、自己打或留空），建立前就顯示預估起始分
- 左上「☰ 對手」選單隨時換對手，下到一半的棋保留、不算勝負

**對局**
- 悔棋、讓子（開局前在棋盤上點選要讓的子）、認輸
- 每盤自動保留，可以逐步重播、從任何一步重下

**竹帛錄（積分榜）**
- 所有帳號與人物的 Elo 式積分：贏強者加得多、贏弱者加得少，輸了扣分；新帳號從劉禪的 1500 起
- 讓子換算成積分差；悔棋、中途重下、點將出陣的對局不計分，避免刷分

規格與規劃文件在 `docs/`（連到 dev_docs 的 `qunyinghui` 資料夾，由 dev_docs 的 `bootstrap.sh` 建立）。

## 技術

- Tauri 2：Rust 後端，前端是純 HTML/CSS/JS（沒有 npm）
- SQLite（`rusqlite` bundled）：桌面版的 `qunyinghui.db` 放在 exe 旁邊，iOS 放在 app data 目錄；schema 用 `PRAGMA user_version` 自動升級（目前第 8 版）
- 密碼用 Argon2 雜湊，不存明碼
- AI 引擎用 Rust 自己寫：negamax、alpha-beta、PVS、iterative deepening、置換表、quiescence、null move、LMR，加上人物棋風的評估項（增量計算）。曹操開局 5 秒約算到 12 層以上
- 人物起始分、讓子價值、棋風權重都用 AI 互下量測（`cargo test --release -- --ignored`，見 `docs/PLAN-personas.md`、`docs/PLAN-handicap.md`）

## 規則

- 同一局面重複三次：一方長將、長捉或一將一捉判負，否則判和
- 六十回合（120 步）沒有吃子判和
- 內建開局庫（10 條常見布局），AI 依人物攻守挑布局，每盤會變化

## Windows 開發

環境需求與 WorkLog 相同：Visual Studio Build Tools（C++ 桌面開發）、Rust（`stable-msvc`）、`cargo install tauri-cli --version "^2"`。

```
cd src-tauri
cargo tauri dev            # 開發
cargo test --release       # 測試（含 perft 走法驗證，要 release 才快）
cargo tauri build          # 產生 src-tauri/target/release/qunyinghui.exe
```

## 發布（GitHub Actions）

- 推到 `main` 或開 PR：`ci.yml` 在 Windows 上跑全部測試
- 推 `v` 開頭的 tag：`release.yml` 同時建兩個平台，都成功才建立 GitHub Release
  - Windows：確認 tag 跟 `tauri.conf.json`、`Cargo.toml` 的版本一致 → 跑測試 → 建置 `QunYingHui-vX.Y.Z-windows-x64.exe`
  - macOS：建 Apple 晶片＋Intel 通用的 `QunYingHui-vX.Y.Z-macos-universal.dmg`
- 發新版的步驟：先把 `src-tauri/tauri.conf.json` 與 `src-tauri/Cargo.toml` 的版本改成新版號並 commit，再

```
git tag v0.2.0
git push origin v0.2.0
```

- Windows：exe 是單一檔案、免安裝；資料庫 `qunyinghui.db` 建在 exe 同一個資料夾
- macOS：打開 dmg、把 QunYingHui 拖進「應用程式」。App 沒有 Apple 簽章，第一次要在 Finder 對它按右鍵 →「打開」；資料庫在 `~/Library/Application Support/com.adaruru.qunyinghui/`
- iOS 的自動發布以後再做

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
