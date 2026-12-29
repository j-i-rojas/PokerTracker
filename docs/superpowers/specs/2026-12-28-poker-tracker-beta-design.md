# Poker Tracker: Android beta design

Status: approved by the owner on 2026-12-28. Items marked **(call)** were chosen by Claude, not stated by the owner.

## Why

A group of friends plays cash poker. One person is the bank: everyone transfers money to them before receiving chips, rebuys work the same way, and at the end everyone counts chips, checks the count is right, and the bank transfers the money back. Nothing keeps a lasting record. The app keeps that record: who earned what, per night, per set of games, and overall.

## Goals

1. Record a night as it happens: players, buy-ins, rebuys, final chip counts.
2. Catch counting mistakes before anyone is paid.
3. Tell the bank exactly who to pay and how much.
4. Show earnings per game, per cash tourney (a set of cash games), and all time.
5. Run elimination tourneys: equal buy-ins, a pot held by a bank, blind timer, knockouts and prizes by place.
6. Export everything to a file that another phone can import to carry on.
7. A neobrutalist look.

## Non-goals for the beta

Accounts, servers, sync, iPhone, moving real money, merging two histories, charts, Play Store release.

## Anti-goals

- Losing history, including through a bad import.
- Closing a night whose numbers don't add up.
- Being slow to use at the table: a repeat buy-in takes two taps from the game screen.

## Constraints

Android only; data lives on the host's phone; works fully offline; Rust is the main language.

## Approaches considered

| Approach | Trade-off |
|---|---|
| **Tauri + Leptos (picked by the owner)** | Rust logic and screens, CSS styling, existing Android file picker plugin. Screens and storage are separate parts exchanging messages. |
| Dioxus | Simpler single app, but no solid Android export option found. |
| Slint | No web view, but no Android file picker found and less flexible styling. |

Picked because export and import are essential and this gives them the most proven path.

## How it behaves

### Players
Names the host adds once and reuses. Names are unique, ignoring case and surrounding spaces. A player can be renamed. One with history can be hidden from selection but not deleted; one without history can be deleted. **(call)**

### Chip sets
Chips have different values (owner's requirement). A chip set lists each chip's color and value, for example white $100, red $500, blue $1,000, black $5,000. Settings holds the usual set; each new cash game starts with a copy that can be changed for that night, so later changes never alter old games. Every value must be a multiple of the smallest one. **(call)**

### Cash games
- A game has a date (editable, so old nights can be entered), an optional name, a bank, players, an optional cash tourney, a chip set and a usual buy-in amount in money. **(call)**
- Chip values are fixed once the first buy-in is recorded. To change them, remove the buy-ins. **(call)**
- The bank is anyone in the player list, whether or not they are playing. **(call)**
- Players can join while the game is open. A player without buy-ins can be removed.
- Each buy-in is recorded once its transfer arrives. **Buy-ins and rebuys are typed as money, never as chips** (owner's decision). The usual amount is prefilled. Amounts must be a multiple of the smallest chip. The host hands over any mix of chips worth that amount; the app does not track the mix, so players can freely change chips with each other. Mistaken buy-ins can be deleted.
- Someone leaving early can have their final count entered while the game continues. A rebuy after that requires clearing their count first. **(call)**
- Several games may be open at once. Open games survive the app being closed. **(call)**

### Closing a cash game
1. For each player, enter how many chips of each color they have; the app adds up the value. Blank colors count as zero, but each player must be confirmed as counted, including those with nothing.
2. The app compares the total value counted with the money in the bank and shows the exact difference in money.
3. The game closes only when there is at least one buy-in, every player with a buy-in is confirmed as counted, and the difference is zero. There is no override: if a chip is truly lost, the group agrees whose count to adjust. This keeps every night's earnings summing to zero. **(call)**
4. The payout list shows what the bank sends each player, with a "paid" tick for each. The bank's own share is shown as "keeps", not as a transfer. Zero payouts are omitted.

A closed game can be reopened to fix a mistake, and leaves the statistics until closed again. Deleting a game needs confirmation, and also erases what was marked as sent.

What was marked as sent is kept through any correction:

- The app keeps the amount that was marked as sent to each player, not only a tick. A payout is ticked when exactly that amount was sent. The "sent" total is everything marked as sent, whatever the payouts are now.
- A payout that differs from what was sent is unticked. Its row says what was marked as sent, and how much more to send or to ask back. If a later correction brings back the old payout, it is ticked again.
- Ticking such a row means that it is settled: what was sent is now the payout. The older amount is forgotten, so the app asks first.
- Someone who was sent money and now has no payout, or is now the bank, stays listed until settled. What the new bank got goes back to the bank's money.
- A player with money marked as sent can't be removed from the game until that is settled.

### Money rules
- Money is stored as whole cents and chip counts as whole numbers; never floating point.
- Cash payout = the sum of chip count × chip value over all colors, which is always exact.
- Elimination prizes are rounded down to the cent and any leftover goes to first place. Payouts always equal the money received.
- Earnings = payout − total bought in.
- One currency symbol for the whole app, set in Settings, default `$`. **(call)**

### Cash tourneys
A cash tourney is a named set of cash games with its own leaderboard. A cash game belongs to one or none, and can be assigned or moved at any time. Deleting a cash tourney keeps its games. **(call)**

### Elimination tourneys
A single event where players are knocked out until one is left. The owner asked for this type; rules not marked as the owner's are proposals. **(call)**

- Setup: date, name, bank, players, buy-in, starting chips, blind levels with minutes per level, and the prize split.
- Every player pays the same buy-in to the bank, once. There are no rebuys. The pot is the sum of the buy-ins (owner's decision). The app ticks off who has paid, and the event starts once everyone has. The player list is fixed from then on.
- The timer shows the current blinds, time left and next blinds. It can be paused, and levels can be moved back or forward. It is worked out from saved times, so it stays right if the app is closed. The screen stays on and a sound marks each new level while the app is open; there is no background alarm.
- The host marks each knockout. Places follow the order. If two players go out in the same hand, the host marks the lower finisher first. The last knockout can be undone.
- Default prize split: 50% / 30% / 20%. The host can change the places and percentages until the event is closed. They must total 100%, with no more paid places than players.
- When one player is left, the app shows the results. Closing locks them and shows the same payout list with paid ticks as a cash game. No chip count is needed.
- Earnings = prize - buy-in. They count in the all-time leaderboard but not in a cash tourney.
- Closed events can be reopened and deleted like cash games. Prizes marked as sent follow the same rules as payouts, whether the knockout order or the split changes.

### Statistics
Only closed cash games and elimination tourneys count. Leaderboards rank by earnings, then by fewer games played, then name. Each row shows earnings and games played. A player's page adds total in, total out, best night, worst night, and their list of games.

### Export and import
- Export writes all data to one versioned JSON file, `poker-tracker-YYYY-MM-DD.json`, where the user chooses. It can then be shared through any app.
- Import replaces everything on the phone. Before confirming, it shows what is in the file and what will be replaced.
- The file is fully checked first (format version, references, and the closing rules above). A bad or newer-format file is rejected with a clear reason and changes nothing.
- Replacement is all or nothing. The previous data is kept as one backup, and Settings offers "Restore previous data". **(call)**
- Restoring swaps the two: the backup becomes the current data and the current data becomes the backup, in one step. So it can be reversed the same way. The confirmation shows the totals of both.
- Data without players and games never becomes the backup, and never replaces one. So a new phone has nothing to restore after its first import. Restoring over such data leaves no backup.
- An import that replaces an existing backup warns that it will be gone for good.
- A file with a number, time or date that the app could not read or add up later is refused. One game or event holds $10,000,000,000,000 at most, and dates go from year 1 to 9999.
- If the current data can't be opened, the app offers the backup there too, unless the database is from a newer version. It first copies the unreadable database to another file on the phone, and restores nothing if that fails.

## Screens

Bottom navigation: Games, Tourneys, Players, Settings. Tourneys lists both types. The all-time leaderboard is the Players screen.

```
OPEN GAME                      COUNT CHIPS
+--------------------------+   +--------------------------+
| FRIDAY NIGHT             |   | Ana     $12,000  counted |
| In the bank    $50,000   |   | Beto         $0  counted |
+--------------------------+   | Caro    $26,000  counted |
| Ana   $10,000 [Add money]|   | Dani    $11,000  counted |
| Beto  $20,000 [Add money]|   +--------------------------+
| Caro  $10,000 [Add money]|   | $1,000 missing           |
| Dani  $10,000 [Add money]|   +--------------------------+
+--------------------------+   | [ Close game ] disabled  |
| [Add player][Count chips]|   +--------------------------+
+--------------------------+

ONE PLAYER'S CHIPS             PAYOUTS
+--------------------------+   +--------------------------+
| DANI'S CHIPS             |   | ANA PAYS OUT             |
| White $100       [  10 ] |   | Caro      $26,000    [x] |
| Red   $500       [   4 ] |   | Dani      $12,000    [ ] |
| Blue  $1,000     [   3 ] |   | Ana keeps $12,000        |
| Black $5,000     [   1 ] |   +--------------------------+
| Total          $11,000   |
+--------------------------+
```

"Add money" opens a sheet with the usual amount filled in; confirming is the second tap.

## Look

- 3px borders, black in the light theme, and hard offset shadows without blur, flat colors, square or barely rounded corners.
- Pressing a button moves it into its shadow.
- The background color tells you where you are: felt green for cash games, orange-red for elimination, blue for leaderboards. White cards, yellow for the main action. Wide heavy headings (Archivo) with aligned digits for money. **(call)**
- Wins and losses always carry + or −, never color alone. Text has strong contrast and touch targets are at least 48px.
- Light and dark themes, following the phone's setting, with a manual choice in Settings. Dark uses deep green, red and blue backgrounds, near-black cards, light borders, and bright section-colored shadows, because black shadows disappear on dark. **(call)**
- Fonts ship inside the app. English text, kept in one place for later translation. **(call)**

## Structure

| Part | Responsibility |
|---|---|
| `crates/core` | Poker and money rules, statistics, export format and validation. No Android, database or UI code, so a server can reuse it. |
| `src-tauri` | Android app: SQLite storage, commands called by the screens, file pickers via `tauri-plugin-android-fs`. |
| `ui` | Leptos screens and CSS. Displays results and never calculates money itself. |

Records use UUIDs so a future server can merge histories. The database has versioned migrations. Closing, reopening and importing each run in a single transaction. Failed saves show an error and keep what was typed.

## Checking it works

- Automated tests for the rules: balancing, prize rounding, knockout order and undo, mixed chip values, timer after a restart, earnings summing to zero, early leavers, non-playing bank, leaderboards.
- Storage tests, including export then import giving identical data, and failed imports changing nothing.
- On an Android emulator and, if available, a real phone: play a full night with rebuys, kill the app midway, close, pay out, export, reinstall, import, and compare the statistics.
- Build the export and import path early, since it depends on a community plugin.

## Delivery

An APK that friends install directly. Release builds must always use the same signing key, stored outside the repository and backed up: Android refuses updates signed with another key, and uninstalling erases the data.

Setup: update Rust, add the Android and WebAssembly targets, and install the NDK, Tauri CLI and Trunk.

## Left to the builder

Exact versions, table layout, component breakdown, precise colors and fonts, and wording.
