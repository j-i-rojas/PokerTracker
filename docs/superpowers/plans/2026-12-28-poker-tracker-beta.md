# Poker Tracker Beta Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** An offline Android app that records cash poker nights and elimination tourneys, tells the bank who to pay, and keeps earnings history that can be exported and imported.

**Architecture:** All data is one `AppData` value. Every change is an `Action` applied by pure Rust code in `crates/core`, which holds every rule. `crates/store` saves `AppData` in SQLite, one transaction per action. `src-tauri` exposes a few commands; the Leptos `ui` holds the latest `AppData` in a signal and shows results from core's read-only functions.

**Tech Stack:** Rust stable (at least 1.96.1), Tauri 2.13, Leptos 0.8 (client-side) with leptos_router 0.8, Trunk 0.22, rusqlite 0.44 (`bundled`), tauri-plugin-android-fs 31, Playwright's Android API for end-to-end checks.

**Spec:** `docs/superpowers/specs/2026-12-28-poker-tracker-beta-design.md`
**Mockups (approved look, open in a browser):** `docs/superpowers/specs/mockups/poker-screens.html`

## Global Constraints

- Android only, `minSdk` 24. No network permission use, no remote fonts or scripts: the app works fully offline.
- App identifier `io.pokertracker.mobile`, product name `Poker Tracker`. Never change the identifier after the first release.
- Money is `i64` cents, chip counts are `u32`. No floating point for money anywhere.
- `crates/core` has no Android, database, clock, randomness or UI dependency. Times arrive as `now_ms: i64`; IDs arrive inside actions.
- The UI never does money arithmetic. It calls core functions, including for live totals.
- Limits: names 1-30 characters after trimming; 1-20 chip colors; chip value 1 to 10^10 cents; chip count up to 100,000 per color; buy-in 1 to 10^12 cents.
- Cash buy-ins and rebuys are typed as money, never chips. Elimination tourneys have one equal buy-in per player and no rebuys.
- 3px borders, hard shadows with no blur, touch targets at least 48px, wins and losses always show `+` or `−`.
- All user-facing text lives in `ui/src/text.rs`, in English, sentence case. Core returns typed errors, not messages.
- SQLite data and exports must never be partly written.
- Each task runs `cargo fmt --all` and `cargo clippy --workspace --exclude ui -- -D warnings`, plus `cargo clippy -p ui --target wasm32-unknown-unknown -- -D warnings` once `ui` exists, before its commit.

## Review Focus

1. Money typed the Argentine way: `10.000` must mean ten thousand, not ten. (Task 3)
2. A double tap on "Add $10,000" on a slow phone must record one buy-in. (Tasks 4 and 10)
3. The phone's clock moving backwards during an elimination tourney must not give a negative or longer-than-level time. (Task 5)
4. Choosing a photo, a cut-off export or another app's JSON for import, or cancelling the picker, must leave all data intact. (Tasks 7 and 13)
5. Twelve players with 30-character names and amounts like $1,000,000,000 must stay readable at 360px wide, with the keyboard not covering the field in use. (Tasks 9 and 10)

## File Structure

```
Cargo.toml, rust-toolchain.toml, .gitignore, README.md
crates/core/src/
  lib.rs            re-exports
  model.rs          data types
  action.rs         Action enum and AppData::apply
  error.rs          RuleError, CommandError
  money.rs          parse and format
  players.rs        player, settings and chip set rules
  cash.rs           cash game rules, summary, payouts
  elimination.rs    elimination rules, timer, prizes, payouts
  stats.rs          cash tourney rules, leaderboards, player history
  transfer.rs       export file, parsing, whole-data validation
crates/store/src/lib.rs   SQLite storage (own crate so it tests without Android)
src-tauri/src/{lib,commands,files}.rs, src-tauri/gen/android/ (committed)
ui/src/{main,app,state,text}.rs
ui/src/components/  shared buttons, cards, rows, sheets, chips, navigation
ui/src/screens/     one file per screen
ui/styles.css, ui/assets/fonts/
e2e/                Playwright scripts for the emulator
```

---

### Task 1: Toolchain and an app that opens on Android

**Files:** Create `Cargo.toml`, `rust-toolchain.toml`, `.gitignore`, `src-tauri/**`, `ui/Cargo.toml`, `ui/Trunk.toml`, `ui/index.html`, `ui/src/main.rs`, `README.md`

**Interfaces:** Produces the workspace, the `poker_beta` emulator, and the commands in README used by every later task.

- [ ] **Step 1: Start the repository.** `git init -b main`, commit `docs/`, then `git switch -c beta`. Ignore `target/`, `ui/dist/`, `node_modules/`, `*.jks`, `keystore.properties`, and Gradle build output.
- [ ] **Step 2: Update Rust.** `rustup update stable`; pin the installed version in `rust-toolchain.toml` with components `rustfmt`, `clippy` and targets `wasm32-unknown-unknown`, `aarch64-linux-android`, `armv7-linux-androideabi`, `i686-linux-android`, `x86_64-linux-android`. Then `cargo install --locked trunk@0.22.3 tauri-cli@2.13.1`.
  Check: `rustc --version` is at least 1.96.1; `trunk --version` and `cargo tauri --version` work.
- [ ] **Step 3: Install Android pieces.** Download Google's Linux command-line tools into `~/Android/Sdk/cmdline-tools/latest`, checking the SHA-256 published on developer.android.com. Use `sdkmanager` to install the newest stable NDK r29. Record `ANDROID_HOME`, `NDK_HOME` and `JAVA_HOME` exports in README; do not edit shell startup files.
- [ ] **Step 4: Create the emulator.** `avdmanager create avd -n poker_beta -k "system-images;android-36;google_apis_playstore;x86_64" -d pixel_6`. Leave existing emulators alone.
- [ ] **Step 5: Create the app shell.** Workspace members `src-tauri`, `ui`. The UI shows the heading `Poker Tracker`. In `tauri.conf.json`: `beforeBuildCommand` and `beforeDevCommand` run Trunk in `ui`, `frontendDist` is `../ui/dist`, and the CSP is `default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; connect-src 'self' ipc: http://ipc.localhost`. Run `cargo tauri android init`.
- [ ] **Step 6: Set Android behavior.** Set `android:allowBackup="false"` in the manifest. In `MainActivity.kt`, pad the content view by the `systemBars` and `ime` insets with a black background, so nothing sits under system bars or the keyboard.
- [ ] **Step 7: Verify.** `cargo tauri android build --debug --apk --target x86_64`, install with `adb install -r`, launch.
  Expected: a screenshot shows `Poker Tracker` below the status bar.
- [ ] **Step 8: Commit** `chore: set up Tauri and Leptos Android app`

### Task 2: Prove saving and opening files

**Files:** Create `src-tauri/src/files.rs`; modify `src-tauri/src/lib.rs`, `ui/src/main.rs`

**Interfaces:** Produces:
- `pub async fn save_text(app: &AppHandle, file_name: &str, text: &str) -> Result<Option<FsUri>, String>`; `None` means cancelled
- `pub async fn pick_text(app: &AppHandle) -> Result<Option<String>, String>`; `None` means cancelled
- `pub async fn share(app: &AppHandle, uri: &FsUri) -> Result<(), String>`

- [ ] **Step 1: Implement the three functions** with `app.android_fs_async()`: `picker().save_file(None, file_name, Some("application/json"), false)` then `write`; `picker().pick_file(None, &["*/*"], false)` then `read`; `opener().share_file`. If a write fails, remove the new file and return the error. Reject files over 20 MB and text that isn't UTF-8.
- [ ] **Step 2: Add temporary buttons** "Save test" and "Open test" to the page. Save writes `{"test":"áé−"}`; open shows the text. Task 13 replaces them.
- [ ] **Step 3: Verify on the emulator.** Save to Downloads, open the same file, and see identical text. Cancel each picker and see no error. If this cannot be made to work, stop and tell the owner: the choice of framework rested on it.
- [ ] **Step 4: Commit** `feat: save and open files through Android pickers`

### Task 3: Core data, money, players and settings

**Files:** Create `crates/core/Cargo.toml` and `src/{lib,model,action,error,money,players}.rs`; tests in `crates/core/tests/{money,players}.rs`

**Interfaces:** Produces (all data types derive `Clone, Debug, PartialEq, Serialize, Deserialize`):

```rust
pub type Cents = i64;
pub type Id = uuid::Uuid;
pub struct AppData { pub players: Vec<Player>, pub cash_games: Vec<CashGame>,
    pub cash_tourneys: Vec<CashTourney>, pub eliminations: Vec<Elimination>, pub settings: Settings }
pub struct Player { pub id: Id, pub name: String, pub hidden: bool }
pub struct ChipKind { pub name: String, pub color: String /* #rrggbb */, pub value: Cents }
pub struct Settings { pub currency: String, pub theme: Theme, pub chip_set: Vec<ChipKind>, pub usual_buy_in: Cents }
pub enum Theme { System, Light, Dark }

pub struct CashGame { pub id: Id, pub date: NaiveDate, pub name: Option<String>, pub bank: Id,
    pub tourney: Option<Id>, pub chip_set: Vec<ChipKind>, pub usual_buy_in: Cents,
    pub seats: Vec<Seat>, pub closed: bool }
pub struct Seat { pub player: Id, pub buy_ins: Vec<BuyIn>,
    pub count: Option<Vec<u32>>, // same order as chip_set; None = not counted
    pub paid: Option<Cents> }    // amount ticked as paid
pub struct BuyIn { pub id: Id, pub amount: Cents, pub at_ms: i64 }
pub struct CashTourney { pub id: Id, pub name: String }

pub struct Elimination { pub id: Id, pub date: NaiveDate, pub name: String, pub bank: Id,
    pub entrants: Vec<Entrant>, pub buy_in: Cents, pub starting_chips: u32, pub levels: Vec<Level>,
    pub split: Vec<u8>, pub stage: Stage, pub timer: Timer, pub knocked_out: Vec<Id> /* first out first */ }
pub struct Entrant { pub player: Id, pub buy_in_paid: bool, pub prize_paid: Option<Cents> }
pub struct Level { pub small: u32, pub big: u32, pub minutes: u32 }
pub enum Stage { Setup, Running, Closed }
pub struct Timer { pub level: usize, pub elapsed_ms: i64, pub running_since: Option<i64> }

impl AppData { pub fn apply(&mut self, action: Action, now_ms: i64) -> Result<(), RuleError>; }
pub fn parse_money(text: &str) -> Result<Cents, RuleError>;
pub fn format_money(cents: Cents, symbol: &str) -> String;   // "$10,000", "$10.50"
pub fn format_signed(cents: Cents, symbol: &str) -> String;  // "+$2,000", "−$20,000", "$0"
pub fn check_chip_set(chips: &[ChipKind]) -> Result<(), RuleError>;
pub enum CommandError { Rule(RuleError), Storage(String), File(String) }
```

Actions in this task: `AddPlayer{id,name}`, `RenamePlayer{id,name}`, `SetPlayerHidden{id,hidden}`, `DeletePlayer{id}`, `UpdateSettings{settings}`. `apply` works on a copy and replaces `self` only on success. `Action` and `RuleError` also derive serde. `AppData::default()` has currency `$`, theme `System`, usual buy-in 1,000,000 cents, and chips White `#d9d9d9` $100, Red `#ff2d4d` $500, Blue `#1560ff` $1,000, Black `#222222` $5,000.

- [ ] **Step 1: Write failing money tests.** The last separator is a decimal point only when followed by one or two final digits; separators followed by groups of three digits are grouping.

```rust
#[test] fn parses_both_number_styles() {
    for (text, cents) in [("10000",1_000_000),("10.000",1_000_000),("10,000",1_000_000),
        ("1.234,50",123_450),("1,234.50",123_450),("10,5",1_050),(" 1.000.000 ",100_000_000)] {
        assert_eq!(parse_money(text), Ok(cents), "{text}");
    }
    for text in ["", "-5", "10.0000", "1.00.000", "abc", "99999999999999999999"] {
        assert!(parse_money(text).is_err(), "{text}");
    }
}
#[test] fn formats_signs() {
    assert_eq!(format_money(1_000_000,"$"), "$10,000");
    assert_eq!(format_money(1_050,"$"), "$10.50");
    assert_eq!(format_signed(-2_000_000,"$"), "−$20,000");
    assert_eq!(format_signed(0,"$"), "$0");
}
```

- [ ] **Step 2: Write failing player and settings tests:** adding `" ana "` after `"Ana"` gives `RuleError::NameTaken`; empty and 31-character names give `BadName`; an unused player can be deleted; chip values 200 and 500 give `ChipValuesNotMultiples`; an empty chip set gives `BadChipSet`; a failed action leaves `AppData` equal to its earlier copy.
- [ ] **Step 3:** Run `cargo test -p poker-core`. Expected: fails to compile, functions missing.
- [ ] **Step 4: Implement.** `RuleError` has one variant per named rule. The package is named `poker-core` with library name `poker_core`, to avoid clashing with Rust's `core`.
- [ ] **Step 5:** Run `cargo test -p poker-core` and `cargo build -p poker-core --target wasm32-unknown-unknown`. Expected: pass.
- [ ] **Step 6: Commit** `feat(core): add data model, money, players and settings`

### Task 4: Core cash games

**Files:** Create `crates/core/src/cash.rs`; modify `action.rs`, `error.rs`, `players.rs`; test `crates/core/tests/cash.rs`

**Interfaces:** Produces:

```rust
pub fn chips_value(chips: &[ChipKind], counts: &[u32]) -> Cents;
pub fn cash_summary(game: &CashGame) -> CashSummary;
pub struct CashSummary { pub in_bank: Cents, pub counted: Cents, pub difference: Cents, // in_bank - counted
    pub all_counted: bool, pub can_close: bool, pub rows: Vec<CashRow> }
pub struct CashRow { pub player: Id, pub total_in: Cents, pub payout: Option<Cents>, pub net: Option<Cents> }
pub fn cash_payouts(game: &CashGame) -> PayoutList;
pub struct PayoutList { pub rows: Vec<Payout>, pub bank_keeps: Option<Cents>, pub sent: Cents, pub to_send: Cents }
pub struct Payout { pub player: Id, pub amount: Cents, pub paid: bool }
```

Actions: `CreateCashGame{id,date,name,bank,tourney,chip_set,usual_buy_in,players}`, `EditCashGame{id,date,name,tourney}` (always allowed), and while open: `SetCashBank{game,bank}`, `SetUsualBuyIn{game,amount}`, `SetChipSet{game,chip_set}`, `AddSeat{game,player}`, `RemoveSeat{game,player}`, `AddBuyIn{game,player,buy_in,amount}`, `DeleteBuyIn{game,buy_in}`, `SetCount{game,player,counts:Option<Vec<u32>>}`, `CloseCashGame{game}`. When closed: `ReopenCashGame{game}`, `SetPayoutPaid{game,player,paid}`. Any time: `DeleteCashGame{game}`.

- [ ] **Step 1: Write failing tests** using a helper that creates Ana (bank), Beto, Caro, Dani with the default chips, buy-ins of $10,000 each and one $10,000 rebuy for Beto:

```rust
#[test] fn finds_missing_money_then_closes() {
    let mut t = friday();                       // counts: White, Red, Blue, Black
    t.count("Ana",  [0,0,2,2]);                 // $12,000
    t.count("Beto", [0,0,0,0]);
    t.count("Caro", [0,0,1,5]);                 // $26,000
    t.count("Dani", [10,4,3,1]);                // $11,000
    let s = cash_summary(t.game());
    assert_eq!((s.in_bank, s.difference, s.can_close), (5_000_000, 100_000, false));
    assert_eq!(t.close(), Err(RuleError::ChipsDoNotMatch { difference: 100_000 }));
    t.count("Dani", [10,6,3,1]);                // $12,000
    t.close().unwrap();
    assert_eq!(t.nets(), [200_000, -2_000_000, 1_600_000, 200_000]);
    let p = cash_payouts(t.game());
    assert_eq!(p.bank_keeps, Some(1_200_000));
    assert_eq!(p.rows.iter().map(|r| r.amount).collect::<Vec<_>>(), [2_600_000, 1_200_000]);
}
```

  Also test, one test each: 
  - uncounted player blocks closing with `NotEveryoneCounted`; no buy-ins blocks with `NoBuyIns`
  - buy-in of $150 with a smallest chip of $100 gives `NotAChipMultiple`
  - the same `buy_in` ID sent twice succeeds and records one buy-in
  - adding or deleting a buy-in for a counted player gives `AlreadyCounted`; it works after `SetCount` with `None`
  - chip set cannot change after a buy-in (`ChipSetLocked`), and changing Settings leaves existing games equal
  - removing a seat with buy-ins gives `HasBuyIns`
  - a bank who isn't playing gives `bank_keeps == None` and everyone else in `rows`
  - reopening, changing Caro and Dani by $1,000, and closing keeps Ana's and Beto's `paid` values but clears Caro's and Dani's
  - a player used only as a bank cannot be deleted (`PlayerHasHistory`) but can be hidden
  - counts over 100,000 or of the wrong length give `BadCount`
- [ ] **Step 2:** `cargo test -p poker-core --test cash`. Expected: fails to compile.
- [ ] **Step 3: Implement.** `paid` stores the amount when ticked; closing clears it wherever it differs from the new payout.
- [ ] **Step 4:** Run the same command. Expected: pass.
- [ ] **Step 5: Commit** `feat(core): add cash game rules and payouts`

### Task 5: Core elimination tourneys

**Files:** Create `crates/core/src/elimination.rs`; modify `action.rs`, `error.rs`, `players.rs`; test `crates/core/tests/elimination.rs`

**Interfaces:** Consumes `PayoutList`. Produces:

```rust
pub struct EliminationSetup { pub date: NaiveDate, pub name: String, pub bank: Id, pub players: Vec<Id>,
    pub buy_in: Cents, pub starting_chips: u32, pub levels: Vec<Level>, pub split: Vec<u8> }
pub fn default_levels() -> Vec<Level>;
pub fn default_split(players: usize) -> Vec<u8>;      // 3 or more: [50,30,20]; 2: [100]
pub fn pot(e: &Elimination) -> Cents;
pub fn prizes(pot: Cents, split: &[u8]) -> Vec<Cents>;
pub fn timer_view(levels: &[Level], timer: &Timer, now_ms: i64) -> TimerView;
pub struct TimerView { pub level: usize, pub remaining_ms: i64, pub running: bool }
pub fn standings(e: &Elimination) -> Vec<Standing>;   // still in first, then best place first
pub struct Standing { pub player: Id, pub place: Option<u32>, pub prize: Cents, pub net: Option<Cents> }
pub fn elimination_payouts(e: &Elimination) -> PayoutList;
```

Actions: `CreateElimination{id,setup}`, `EditElimination{id,setup}` (Setup only; keeps paid ticks for players who stay unless the buy-in changed), `EditEliminationDetails{id,date,name}` (always), `SetBuyInPaid{event,player,paid}` (Setup), `StartElimination{event}`, while Running: `KnockOut{event,player}`, `UndoKnockOut{event}`, `PauseTimer{event}`, `ResumeTimer{event}`, `SetLevel{event,level}`, `SetSplit{event,split}`, `CloseElimination{event}`; when Closed: `ReopenElimination{event}` (back to Running, timer paused), `SetPrizePaid{event,player,paid}`; any time: `DeleteElimination{event}`.

Default levels, 15 minutes each: 25/50, 50/100, 100/200, 150/300, 200/400, 300/600, 500/1000, 1000/2000. Default starting chips 5,000. The last level runs until the end and shows zero remaining once its time is up.

- [ ] **Step 1: Write failing tests:**

```rust
#[test] fn prizes_always_equal_the_pot() {
    assert_eq!(prizes(6_000_000, &[50,30,20]), [3_000_000, 1_800_000, 1_200_000]);
    assert_eq!(prizes(101, &[50,30,20]), [51, 30, 20]);   // floors 50+30+20, leftover to first
}
#[test] fn timer_survives_restarts_and_clock_changes() {
    let levels = [Level{small:25,big:50,minutes:10}, Level{small:50,big:100,minutes:10}];
    let t = Timer { level: 0, elapsed_ms: 0, running_since: Some(1_000_000) };
    assert_eq!(timer_view(&levels, &t, 1_000_000 + 12*60_000),
        TimerView { level: 1, remaining_ms: 8*60_000, running: true });
    assert_eq!(timer_view(&levels, &t, 0).remaining_ms, 10*60_000);      // clock moved back
    assert_eq!(timer_view(&levels, &t, i64::MAX).remaining_ms, 0);
}
```

  Also test, one test each: 
  - starting before everyone paid gives `BuyInsNotPaid`; fewer than two players gives `NotEnoughPlayers`
  - six $10,000 buy-ins with knockouts Fede, Eli, Beto, Caro, Ana give Dani first and nets `+20,000, +8,000, +2,000, −10,000, −10,000, −10,000` dollars
  - undo restores the last player out only, and knocking the same player out twice gives `AlreadyOut`
  - the last standing player cannot be knocked out; reaching one player pauses the timer
  - closing with two players left gives `StillPlaying`
  - splits totaling 99, containing 0, or longer than the player count give `BadSplit`
  - pausing then resuming loses no time; `SetLevel` restarts that level's time and keeps the paused or running state
  - changing the split after reopening clears only the changed prize ticks at closing
  - a player used in an elimination tourney cannot be deleted
- [ ] **Step 2:** `cargo test -p poker-core --test elimination`. Expected: fails to compile.
- [ ] **Step 3: Implement.** Pausing first settles the timer to the current level and its elapsed time. Use saturating arithmetic on times.
- [ ] **Step 4:** Run the same command. Expected: pass.
- [ ] **Step 5: Commit** `feat(core): add elimination tourneys`

### Task 6: Core cash tourneys and statistics

**Files:** Create `crates/core/src/stats.rs`; modify `action.rs`, `error.rs`; test `crates/core/tests/stats.rs`

**Interfaces:** Produces:

```rust
pub enum Scope { AllTime, CashTourney(Id) }
pub fn leaderboard(data: &AppData, scope: Scope) -> Vec<LeaderRow>;
pub struct LeaderRow { pub player: Id, pub net: Cents, pub games: u32 }
pub fn player_history(data: &AppData, player: Id) -> PlayerHistory;
pub struct PlayerHistory { pub total_in: Cents, pub total_out: Cents, pub net: Cents,
    pub best: Option<Cents>, pub worst: Option<Cents>, pub games: Vec<HistoryRow> } // newest first
pub struct HistoryRow { pub event: EventRef, pub date: NaiveDate, pub name: Option<String>, pub net: Cents }
pub enum EventRef { Cash(Id), Elimination(Id) }
```

Actions: `CreateCashTourney{id,name}`, `RenameCashTourney{id,name}`, `DeleteCashTourney{id}`.

- [ ] **Step 1: Write failing tests,** one each: open and reopened games are excluded; the all-time board includes cash games and eliminations and its nets sum to zero; a cash tourney board includes only its games; ties rank by fewer games, then case-insensitive name; seats without buy-ins and non-playing banks don't count as a game; hidden players still appear; deleting a cash tourney keeps its games with `tourney == None`; history totals, best and worst match a player with one win and one loss.
- [ ] **Step 2:** `cargo test -p poker-core --test stats`. Expected: fails to compile.
- [ ] **Step 3: Implement,** then rerun. Expected: pass.
- [ ] **Step 4: Commit** `feat(core): add cash tourneys and leaderboards`

### Task 7: Core export format and validation

**Files:** Create `crates/core/src/transfer.rs`; modify `error.rs`; test `crates/core/tests/transfer.rs`

**Interfaces:** Produces:

```rust
pub const FORMAT_VERSION: u32 = 1;
pub fn to_export(data: &AppData, now_ms: i64) -> String;       // {"app":"poker-tracker","format_version":1,"exported_at_ms":..,"data":{..}}
pub fn from_export(text: &str) -> Result<AppData, ImportError>;
pub enum ImportError { NotOurFile, NewerVersion { found: u32 }, Damaged(RuleError) }
pub fn validate(data: &AppData) -> Result<(), RuleError>;
pub fn summarize(data: &AppData) -> DataSummary;
pub struct DataSummary { pub players: usize, pub cash_games: usize, pub cash_tourneys: usize,
    pub eliminations: usize, pub latest: Option<NaiveDate> }
pub struct ImportPreview { pub incoming: DataSummary, pub current: DataSummary }
```

- [ ] **Step 1: Write failing tests,** one each: a data set with open, closed and reopened games and eliminations in all three stages survives export and import unchanged; empty text, `{}`, another app's JSON and an export cut in half give `NotOurFile`; version 2 gives `NewerVersion { found: 2 }` even when its `data` has an unknown shape; and each of these altered files gives `Damaged`: duplicate ID, duplicate name, missing player, bank or tourney reference, a closed game $1 out of balance, a buy-in that isn't a chip multiple, wrong count length, a split totaling 90, a running event with an unpaid buy-in, a closed event with two players left, a timer level past the end, a value over a Global Constraints limit.
- [ ] **Step 2:** `cargo test -p poker-core --test transfer`. Expected: fails to compile.
- [ ] **Step 3: Implement.** Read `app` and `format_version` before parsing `data`. Reuse the same checks as the actions, so the rules exist once.
- [ ] **Step 4:** `cargo test -p poker-core`. Expected: all pass.
- [ ] **Step 5: Commit** `feat(core): add checked export and import format`

### Task 8: SQLite storage

**Files:** Create `crates/store/Cargo.toml`, `crates/store/src/lib.rs`; test `crates/store/tests/store.rs`

**Interfaces:** Produces:

```rust
pub struct Store { /* rusqlite::Connection */ }
impl Store {
    pub fn open(path: &Path) -> Result<Store, StoreError>;
    pub fn load(&self) -> Result<AppData, StoreError>;
    pub fn apply(&mut self, action: Action, now_ms: i64) -> Result<AppData, StoreError>;
    pub fn replace_all(&mut self, incoming: &AppData) -> Result<AppData, StoreError>; // keeps old data as the backup
    pub fn has_backup(&self) -> Result<bool, StoreError>;
    pub fn undo_import(&mut self) -> Result<AppData, StoreError>;                     // restores, then clears the backup
}
pub enum StoreError { Rule(RuleError), NoBackup, NewerDatabase, Sql(rusqlite::Error), Damaged(String) }
```

Schema version 1, tracked by `PRAGMA user_version`:

```sql
CREATE TABLE record (kind TEXT NOT NULL, id TEXT NOT NULL, position INTEGER NOT NULL, body TEXT NOT NULL,
  PRIMARY KEY (kind, id)) STRICT;   -- kinds: player, cash_game, cash_tourney, elimination, settings; body is JSON
CREATE TABLE backup (id INTEGER PRIMARY KEY CHECK (id = 1), body TEXT NOT NULL) STRICT;
```

- [ ] **Step 1: Write failing tests** with a temporary file database, one each: a new database loads `AppData::default()`; actions survive closing and reopening the store; a rejected action changes no rows; list order is kept after a deletion; export, `replace_all` into a second store, then `load` gives equal data; an SQL trigger that aborts inserts partway through `replace_all` leaves the old data and old backup intact; `undo_import` restores the previous data and then `has_backup` is false; `user_version` 2 gives `NewerDatabase` and the file bytes are unchanged; an unreadable `body` gives `Damaged` and is not overwritten.
- [ ] **Step 2:** `cargo test -p poker-store`. Expected: fails to compile.
- [ ] **Step 3: Implement.** Use an immediate transaction for each write, `synchronous=FULL`, and write only rows that changed.
- [ ] **Step 4:** Run the same command. Expected: pass.
- [ ] **Step 5: Commit** `feat(store): save app data in SQLite`

### Task 9: Commands, app frame, Players and Settings

**Files:** Create `src-tauri/src/commands.rs`, `ui/src/{app,state,text}.rs`, `ui/src/components/*.rs`, `ui/src/screens/{players,settings}.rs`, `ui/styles.css`, `ui/assets/fonts/{Archivo.woff2,OFL.txt}`, `e2e/package.json`, `e2e/device.mjs`, `e2e/players.mjs`

**Interfaces:**
- Consumes: `Store`, `Action`, `CommandError`.
- Produces Tauri commands: `load() -> AppData`, `apply(action: Action) -> AppData`, both returning `Result<_, CommandError>`. The store sits in a `Mutex` in app state; the database is `poker.db` in the app data directory.
- Produces UI state: `AppState { data: RwSignal<AppData>, saving: RwSignal<bool>, error: RwSignal<Option<CommandError>> }` with `async fn run(&self, action: Action) -> bool`. It ignores calls while `saving` is true, replaces `data` on success, and otherwise sets `error` and returns false. Screens clear typed input only on true.
- Produces components: `Screen(section: Section)` with `Section::{Cash, Elimination, Board}`, `Button`, `Card`, `Row`, `MoneyInput`, `Sheet`, `Confirm`, `ChipIcon`, `Amount` (signed), `BottomNav`.
- Produces `text::rule_message(&RuleError, currency: &str) -> String`, saying what is wrong and how to fix it.
- Produces `e2e/device.mjs`: `openApp({ fresh: boolean })` returning Playwright's Android `device` and the WebView `page`; `fresh` clears app data.

- [ ] **Step 1: Write `e2e/players.mjs`.** From fresh: add Ana; adding `ana` shows the name-taken message with the text still in the field; rename Ana to Anita; hide and unhide her; set chip White to $150 and see the multiples message; set theme Dark and currency `€`; force-stop, reopen, and see all saved changes.
- [ ] **Step 2:** Run it on the debug build. Expected: fails, no such screens.
- [ ] **Step 3: Implement commands and state.** A database that cannot be opened shows a full-screen message and never creates a replacement file.
- [ ] **Step 4: Implement styles** from the mockup file's CSS variables for both themes, following `prefers-color-scheme` unless Settings overrides it. Bundle Archivo with its width axis. Honor `prefers-reduced-motion`. Raise mockup controls under 48px to 48px.
- [ ] **Step 5: Implement routes** `/games`, `/tourneys`, `/players`, `/settings`, with the app opening at `/games`. Players lists the all-time leaderboard, then players without results, then hidden ones behind "Show hidden players". Empty screens say what to do first.
- [ ] **Step 6:** Rerun Step 1's script. Expected: pass. Check the Android back button returns to the previous screen and leaves the app from the first one. View both themes at 360px wide with a 30-character name.
- [ ] **Step 7: Commit** `feat(ui): add app frame, players and settings`

### Task 10: Cash game screens

**Files:** Create `ui/src/screens/{games,cash_setup,cash_game,buy_in,count,payouts}.rs`, `e2e/cash.mjs`; modify `app.rs`, `text.rs`

**Interfaces:** Consumes `cash_summary`, `cash_payouts`, `chips_value`. Produces routes `/games/new`, `/cash/:id`, `/cash/:id/count`, `/cash/:id/count/:player`, `/cash/:id/payouts`, and a `PayoutView` component taking `PayoutList`, the bank's name and an `on_paid` callback, reused by Task 12.

- [ ] **Step 1: Write `e2e/cash.mjs`.** Play the Friday night from Task 4 through the screens: type `10.000` for one buy-in and see "Add $10,000"; record a repeat buy-in with exactly two taps; double-tap the confirm button and see one buy-in; force-stop midway and find the game still open; see "$1,000 missing" with "Close game" disabled; fix Dani; close; see Ana keeps $12,000, Caro $26,000, Dani $12,000; tick Caro and see "$26,000 of $38,000 sent"; reopen, close, and see Caro still ticked.
- [ ] **Step 2:** Run it. Expected: fails.
- [ ] **Step 3: Implement the screens** to match the mockups. Create each buy-in's UUID when its sheet opens, not when tapped. "New game" asks for cash game or elimination tourney; the second option arrives in Task 12 and is hidden until then. Tapping a player's row shows their buy-ins with delete, "Cash out" for early leavers, and remove when they have no buy-ins. Blank chip fields count as zero, and "Save count" is what marks a player counted. Deleting a game or buy-in uses `Confirm`.
- [ ] **Step 4:** Rerun. Expected: pass. Check twelve players with 30-character names and a $1,000,000,000 buy-in at 360px: nothing overlaps or is cut off, long lists scroll, and the keyboard leaves the active field visible.
- [ ] **Step 5: Commit** `feat(ui): add cash games`

### Task 11: Cash tourneys and player pages

**Files:** Create `ui/src/screens/{tourneys,cash_tourney,player}.rs`, `e2e/tourneys.mjs`; modify `app.rs`, `text.rs`

**Interfaces:** Consumes `leaderboard`, `player_history`. Produces routes `/tourneys`, `/tourneys/cash/:id`, `/players/:id`.

- [ ] **Step 1: Write `e2e/tourneys.mjs`.** Create "Summer 2027", add an existing closed game, and see Caro first with +$16,000; create a new game from the tourney and find the tourney preselected; move the first game out and see the board change; delete the tourney and find both games still in Games; open Caro's page and see total in, total out, best and worst night.
- [ ] **Step 2:** Run it. Expected: fails.
- [ ] **Step 3: Implement,** matching the leaderboard mockup. "Add a game" offers "New game" and "Existing game".
- [ ] **Step 4:** Rerun. Expected: pass.
- [ ] **Step 5: Commit** `feat(ui): add cash tourneys and player pages`

### Task 12: Elimination screens

**Files:** Create `ui/src/screens/{elimination_setup,elimination,elimination_results}.rs`, `ui/src/screen_lock.rs`, `ui/src/sound.rs`, `e2e/elimination.mjs`; modify `MainActivity.kt`, `app.rs`, `text.rs`, `games.rs`, `tourneys.rs`

**Interfaces:** Consumes Task 5's functions and `PayoutView`. Produces routes `/elimination/new`, `/elimination/:id`, `/elimination/:id/results`; `screen_lock::keep_on(on: bool)` calling a JavaScript interface named `AndroidScreen` that sets or clears `FLAG_KEEP_SCREEN_ON`; `sound::level_up()`, a short tone made with Web Audio.

- [ ] **Step 1: Write `e2e/elimination.mjs`.** Create a six-player $10,000 event with one-minute levels; "Start" stays disabled until all six are ticked as paid, then shows a $60,000 pot; force-stop for 70 seconds, reopen, and see level 2; pause and see time stop; knock out Fede and Eli, undo Eli, then finish in Task 5's order; see prizes of $30,000, $18,000 and $12,000; change the split and see the results update; close, tick a prize, and see the event in the all-time board but in no cash tourney board.
- [ ] **Step 2:** Run it. Expected: fails.
- [ ] **Step 3: Implement,** matching the mockups. Refresh the timer from `timer_view` every 250 ms and never store ticks. Keep the screen on only while this screen is visible and the timer runs. Play the sound when the shown level rises while the screen is visible, not on opening. Show the elimination option in "New game".
- [ ] **Step 4:** Rerun. Expected: pass. Check `adb shell dumpsys window` lists `KEEP_SCREEN_ON` while running and not after leaving the screen.
- [ ] **Step 5: Commit** `feat(ui): add elimination tourneys`

### Task 13: Export, import and undo

**Files:** Modify `src-tauri/src/commands.rs`, `ui/src/screens/settings.rs`, `ui/src/text.rs`, `ui/src/main.rs`; create `ui/src/screens/import.rs`, `e2e/transfer.mjs`

**Interfaces:** Consumes `save_text`, `pick_text`, `share`, `to_export`, `from_export`, `Store::{replace_all, undo_import, has_backup}`. Produces commands `export_data() -> bool` (false if cancelled), `share_last_export()`, `pick_import() -> Option<ImportPreview>`, `confirm_import() -> AppData`, `cancel_import()`, `has_backup() -> bool`, `undo_import() -> AppData`. The checked file waits in app state between preview and confirmation. Import errors reach the UI as a new `CommandError::Import(ImportError)` variant.

- [ ] **Step 1: Write `e2e/transfer.mjs`,** driving Android's pickers with Playwright's `device.tap`. Export data to Downloads; clear app data; import; see the preview counts; confirm; compare `load()` with the data before export. Then, with data present: cancel the picker, choose a PNG, choose a half-length export, and choose a version 2 file; each leaves `load()` unchanged and all but the cancel show a specific message. Finally import a smaller file and undo it.
- [ ] **Step 2:** Run it. Expected: fails.
- [ ] **Step 3: Implement,** removing Task 2's temporary buttons. The file name uses the phone's local date. After export, offer "Share file". The import warning shows incoming and current totals. The undo confirmation says that changes made since the import will be lost.
- [ ] **Step 4:** Rerun. Expected: pass.
- [ ] **Step 5: Commit** `feat: export, import and undo`

### Task 14: Full-night check and installable APK

**Files:** Create `e2e/full-night.mjs`; modify `src-tauri/gen/android/app/build.gradle.kts`, `README.md`

- [ ] **Step 1: Write and run `e2e/full-night.mjs`:** a cash night with rebuys and an early leaver, a force-stop midway, close and pay out, an elimination event, export, uninstall, reinstall, import, and equal leaderboards before and after. Expected: pass; fix any failure with a core or store test first where possible.
- [ ] **Step 2: Create the signing key** at `~/.config/poker-tracker/release.jks` with its random password in `keystore.properties` beside it, both mode 600. Never overwrite an existing key. Gradle reads that path and fails the release build with a clear message if it is missing.
- [ ] **Step 3: Build.** `cargo tauri android build --apk --target aarch64 --target armv7 --target x86_64`. Verify with `apksigner verify --print-certs`, and confirm `git status` and `git ls-files` show no key or password.
- [ ] **Step 4: Test the release APK** on the emulator, repeating export and import by hand since release builds shrink code and block WebView testing. Install a second build with a higher version code over it and confirm data survives. Repeat on a real phone if one is connected.
- [ ] **Step 5: Write README:** setup, development, tests, release, backing up the key, installing the APK, and moving data to another phone.
- [ ] **Step 6: Run everything:** `cargo test --workspace --exclude ui`, both clippy commands, `cargo fmt --all --check`, and all `e2e` scripts. Expected: all pass.
- [ ] **Step 7: Commit** `chore: prepare beta release`
