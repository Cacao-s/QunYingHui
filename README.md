# QunYingHui 群英會

Play Xiangqi against Three Kingdoms legends. Each hero is a different AI with its own strength and style.

QunYingHui (群英會) is a Chinese chess (Xiangqi) game where every AI opponent is a hero of the Three Kingdoms. Each hero has a strength (how deep it calculates, how steady it is) and a style (attack, defense, attitude to draws, favourite pieces). Their starting ratings were measured by letting the heroes play each other; Cao Cao, the final boss, comes out on top.

## 功能

**棋手**
- 輸入名號就能開始下，密碼可以不填；有密碼的帳號，切換時才要輸入
- 重開程式自動以上次的棋手登入
- 右上「我方：名字 ▾」選單：直接換帳號、打開竹帛錄（單局榜）與月旦評（積分榜）、還原所有 AI 分數、回登入畫面
- 點將出陣：選一位人物出陣（例如劉禪打曹操），輪到我方可以親手下，也可以按「下一步」讓人物代下；出陣人物的投降規則照樣生效。只記竹帛錄單局分，不計總分

**對手**
- 9 位人物，由弱到強：劉禪、張飛、呂布、關羽、趙雲、周瑜、司馬懿、諸葛亮、曹操
- 每位有強度（算、穩）、棋風（攻、守、和棋態度、愛用的棋子、換子習慣、棄子搶攻）、台詞、認輸時機與思考節奏
- 自創對手：自己調參數與台詞（每句可從範本選、自己打或留空），建立前就顯示預估起始分
- 左上「☰ 對手」選單隨時換對手，下到一半的棋保留、不算勝負

**對局**
- 悔棋、讓子（開局前在棋盤上點選要讓的子）、認輸
- 每盤自動保留，可以逐步重播、從任何一步重下

**竹帛錄（單局榜）**
- 每盤下完的棋記一筆單局分；代下劉禪贏曹操，比自己贏曹操分數高（劉禪被將五次就投降，量出拖累約 1.15 倍），再依親手下的比例打折

**月旦評（積分榜）**
- 所有帳號與人物的 Elo 式積分：贏強者加得多、贏弱者加得少，輸了扣分；新帳號從劉禪的 1500 起
- 讓子換算成積分差；悔棋扣分；中途重下、點將出陣的對局不計總分，避免刷分

規格與規劃文件在 `docs/`（連到 dev_docs 的 `qunyinghui` 資料夾，由 dev_docs 的 `bootstrap.sh` 建立）。

## 技術

- Tauri 2：Rust 後端，前端是純 HTML/CSS/JS（沒有 npm）
- SQLite（`rusqlite` bundled）：桌面版的 `qunyinghui.db` 放在 exe 旁邊，iOS 放在 app data 目錄；schema 用 `PRAGMA user_version` 自動升級（目前第 11 版）
- 密碼用 Argon2 雜湊，不存明碼
- AI 引擎用 Rust 自己寫：negamax、alpha-beta、PVS、iterative deepening、置換表、quiescence、null move、LMR，加上人物棋風的評估項（增量計算）。曹操開局 5 秒約算到 12 層以上
- 人物起始分、讓子價值、棋風權重都用 AI 互下量測（`cargo test --release -- --ignored`，見 `docs/PLAN-personas.md`、`docs/PLAN-handicap.md`）

## 規則

- 同一局面重複三次：一方長將、長捉或一將一捉判負，否則判和
- 六十回合（120 步）沒有吃子判和
- 內建開局庫（10 條常見布局），AI 依人物攻守挑布局，每盤會變化

## 開發

環境需求：Rust（Windows 用 `stable-msvc`，另需 Visual Studio Build Tools 的 C++ 桌面開發）。Windows 沒有 make，用同名指令的 `make.ps1`；第一次先在 PowerShell 執行 `Set-ExecutionPolicy -Scope CurrentUser RemoteSigned`。

| macOS | Windows（PowerShell） | 做什麼 |
|---|---|---|
| `make setup` | `.\make.ps1 setup` | 裝 Tauri CLI、啟用 pre-push hook（push 前跑 lint） |
| `make run` | `.\make.ps1 run` | 開發 |
| `make test` | `.\make.ps1 test` | 測試（含 perft 走法驗證，用 release 編譯才快） |
| `make check` | `.\make.ps1 check` | lint（rustfmt、clippy）＋測試，push 或打 tag 前跑 |
| `make` | `.\make.ps1` | 列出所有指令 |

## 發布（GitHub Actions）

- 推到 `main` 或開 PR：`ci.yml` 在 Windows 上跑全部測試
- 推 `v` 開頭的 tag：`release.yml` 先確認 tag 跟 `tauri.conf.json`、`Cargo.toml` 的版本一致並跑測試，通過後建立 GitHub Release，兩個平台各自建好就各自上傳
  - Windows：`QunYingHui-X.Y.Z-windows-x64.exe`
  - macOS：Apple 晶片＋Intel 通用的 `QunYingHui-X.Y.Z-macos-universal.zip`
  - 某個平台失敗時，修好後把 tag 移到新 commit 再推一次，只會重建還沒上傳的平台
- 發新版的步驟（Windows 把 `make` 換成 `.\make.ps1`、`VERSION=` 換成 `-Version `）：

```
make bump VERSION=0.2.0    # 同時改 tauri.conf.json 與 Cargo.toml
make check
git commit -am "chore: v0.2.0"
git tag v0.2.0
git push origin main
git push origin refs/tags/v0.2.0
```

兩個平台都免安裝：

- Windows：exe 是單一檔案，直接執行；資料庫 `qunyinghui.db` 建在 exe 同一個資料夾
- macOS：解壓縮 zip 得到 QunYingHui.app，可以直接打開，也可以拖進「應用程式」。App 有 Apple 開發者簽章，但還沒公證，第一次打開若被擋，到「系統設定 → 隱私權與安全性」按「強制打開」；資料庫在 `~/Library/Application Support/com.zeyanlin.qunyinghui/`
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

## 贊助

贊助完全自願，不會解鎖任何功能。除了 Ko-fi，也可以用 [USDT 或 BTC](https://linzeyan.github.io/zh-tw/support/)。

<a href="https://ko-fi.com/C7A32D2NFU"><img height="36" src="https://storage.ko-fi.com/cdn/kofi6.png?v=6" alt="Buy Me a Coffee at ko-fi.com"></a>
