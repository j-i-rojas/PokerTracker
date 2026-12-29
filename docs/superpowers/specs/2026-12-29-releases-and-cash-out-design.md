# Releases through GitHub, a PRE app and cash-out: design

Status: the owner asked for the build plan on 2026-12-29. Items marked **(call)** were chosen by Claude, not stated by the owner. It adds to the [beta design](2026-12-28-poker-tracker-beta-design.md); where they differ, this one wins.

## Why

Players leave before the night ends, and sometimes the one leaving is the bank. The app can't record that they were paid, nor that the money passed to another bank. And changes need a way to reach users: first to those willing to test, then to everyone, with a way back when a test version breaks.

## Goals

1. Record a player leaving early and being paid while the game goes on.
2. Record the bank leaving: they keep their own share and transfer the rest to a new bank.
3. A public GitHub repository that checks and builds every change, and publishes it to users.
4. Users can try the pre-release without risking the stable app or its data.
5. The app says when there is an update.

**Non-goals:** iPhone, Play Store, accounts, moving data between the two apps automatically, installing updates without the browser, cash-out in elimination tourneys.

**Anti-goals:** paying someone twice or losing track of who holds the money; a broken pre-release harming stable data; an update check that delays or interrupts a game; the signing key leaking.

## Approaches

| Question | Considered | Picked by the owner |
|---|---|---|
| Way back from a pre-release | One app with a channel switch: Android refuses older versions, so a rollback must be republished. Separate apps: rollback is immediate, but each has its own data. | Separate PRE app |
| Repository | Private code with public downloads: a second repository and a token. Public: one repository, free builds, anyone can read it. | Public. Commits keep the owner's email |
| Updates | App installs them itself: fewer taps, more code and permissions. Download page only: people miss updates. App checks and the browser downloads. | App checks when it opens, browser downloads |

## Part 1: GitHub and the two apps

### Branches
Any branch → `dev` → `pre-release` → `main` (owner's decision).

| Branch | Takes changes from | What it gives |
|---|---|---|
| `dev` | any working branch | Checks and security audits. Nothing is published |
| `pre-release` | `dev` only | A new PRE app |
| `main` | `pre-release` only | A new stable app for all users |

All three take changes only through pull requests whose checks pass. No approving review is needed, since the owner works alone. Pull requests are merged with merge commits, so the branches don't drift apart. **(call)**

### Actions
- **Build** runs on every pull request to the three branches: the checks of `scripts/check.sh`, the branch rule above, and a debug build of the app that can be downloaded from the run. It has no access to the signing key. For `main` it also requires a version higher than the last stable release.
- **Security** runs on every pull request to `dev`, and must pass. It looks for: known vulnerabilities in the Rust and test dependencies, dependencies with licenses that don't fit ours, passwords or keys in the code or its history, risky code (GitHub's CodeQL, for the languages it supports), and unsafe settings in the Actions themselves. It runs again on pull requests to `pre-release` and `main`, and every week on `main`, because new vulnerabilities are found in code that hasn't changed. **(call)**
- A finding that doesn't affect the app can be accepted only in a file in the repository, with the reason. **(call)**
- GitHub's own secret scanning, which blocks uploads that contain a known kind of key, and its alerts for vulnerable dependencies are turned on.
- **Deploy** runs when `pre-release` or `main` changes: the same checks, then the signed build with every check of `scripts/release.sh`, then a GitHub release with the APK and its SHA-256. If anything fails, nothing is published.
- **Merging to `main` publishes to all users.** So the owner merges to `main`, or says so explicitly each time.
- End-to-end tests still run on this computer's emulator, before each pull request to `main`. **(call)**

### The signing key
The key and its password are stored as GitHub secrets that only Deploy can read, and only on `pre-release` and `main`. They are never printed. Both apps use the same key. **(call)** The files on the owner's computer, and their backups, stay the originals.

### Two apps

| | Poker Tracker | Poker Tracker PRE |
|---|---|---|
| Built from | `main` | `pre-release` |
| Android ID | `io.pokertracker.mobile` | `io.pokertracker.mobile.pre` |
| Version shown | 0.2.0 | 0.2.0-pre.14 |
| GitHub release | normal | marked as pre-release |

They install side by side, each with its own data. PRE has another icon color and a "PRE" label on every main screen, so nobody records a night in the wrong one. **(call)** PRE's Android build number is the number of the Deploy run, so each build updates the one before.

### Settings
- **Stable app:** "Try the pre-release" opens a warning, then the browser with the newest PRE download. The warning says that it may break or lose what is recorded in it, that it is a separate app with its own data, that this app stays as it is, and that real nights belong here. It explains how to export here and import there.
- **PRE app:** says that it is the pre-release and how to go back: open Poker Tracker, and uninstall PRE if wanted. Games recorded only in PRE have to be exported and imported, which replaces what stable has, and works only when stable reads that data format. It has a link to download the stable app.
- Both show their version.

### Update check
- Each time the app is loaded (owner's decision) it asks GitHub for its newest release: stable looks only at stable releases, PRE only at pre-releases. It doesn't check again when it only returns to the front.
- It never delays the screens. Offline, or if GitHub doesn't answer properly, nothing is shown.
- A newer version shows a notice on the main screens, not inside a game: "Version 0.3.0 is available", Download and Later. Later hides it until the next load. **(call)**
- Download opens the APK of our own repository in the browser. The user opens the file and confirms; data stays.
- The app gets internet permission for this. It sends no data; GitHub sees the request and its internet address, as with any website. Everything else keeps working offline.

### An outside deadline: Google's developer verification
Google says it will extend this to all countries during 2027, with no exact date. After that, phones block installing **and updating** apps whose developer hasn't registered them, unless the user goes through a one-time setup with a one-day wait. A free account covers 50 devices and needs no government ID, but each phone must be authorized; a full account costs $25 and needs ID. Only the owner can register. Both Android IDs above must be registered with our key. This doesn't block the work, but should be done early in 2027.

## Part 2: Cash-out

The first change to travel the whole path. Cash games only.

```
CARO CASHES OUT            ANA (BANK) CASHES OUT
Chips counted   $26,000    Bank holds     $50,000
Ana sends Caro  $26,000    Ana keeps      $12,000
[ Cash out ]               New bank       [ Beto v ]
                           Ana sends Beto $38,000
                           [ Money sent ]
```

### A player leaves
1. "Cash out" on a player in an open game; their chips are counted as at the end of the night.
2. The value is locked in and the player shows as left. The bank sends the money and ticks it, while the game stays open.
3. They may buy in again, and leave again. All their buy-ins and everything they got count in one result for the night.
4. Leaving with no chips is allowed; there is nothing to send.

### The bank leaves
1. "Cash out" on the bank. If they are playing, their chips are counted. A bank that isn't playing hands over everything.
2. The host picks the new bank: any player in the list, as when creating a game, except the current one.
3. The app shows what the bank holds, keeps and must transfer. The transfer is what they hold minus what they keep, so it includes money for anyone not paid yet, who is now paid by the new bank.
4. Confirming says that the money was sent. In one step it records the cash-out and the transfer, and changes the bank. Until then nothing changes.
5. This can happen any number of times. The game lists every transfer: from, to and amount.

What a bank holds = all buy-ins − everything marked as sent or kept by anyone but the current bank. If the new bank had been paid earlier that night, that money counts as held again.

### Closing
Everyone with chips still on the table must be counted; those who left are not asked again. Buy-ins must equal all cash-outs plus the final counts. The payout list then shows what remains to send. Someone paid earlier who is owed more sees "sent before" and the rest, not a mistake to correct.

### Mistakes
- A cash-out worth more than the chips that can still be on the table (buy-ins minus earlier cash-outs) is refused, saying that there is a counting mistake.
- A player's latest cash-out can be undone, unless they bought in again since. Money already marked as sent stays recorded, with the existing "send more / ask back" rules.
- The latest bank transfer can be undone, which also brings back the previous bank and undoes their cash-out. The app asks first and says that the money must go back.
- What was recorded before a bank transfer (buy-ins, cash-outs and money sent) can't be changed until that transfer is undone, because the transferred amount came from it. The order comes from how things were recorded, not from the phone's clock, which can go back. **(call)**
- "Change bank" stays for a bank picked by mistake, and says that no money moves. It isn't offered after a bank transfer.
- Buy-ins made before a player's cash-out can't be deleted until it is undone.
- Every payment stays in the record, so unticking the latest one brings back the earlier one. In the beta it was forgotten, which could lead to paying twice. This applies to prizes too. **(call)**
- A buy-in can't be deleted if more would have left the table than came in. **(call)**

### Data
Export files and the database go to version 2, and version 1 of both keeps being read. The stable app refuses version 2 files until it gets this change, with the message it already has.

## License
The owner wants a permissive license that prevents commercial use. The repository uses the **PolyForm Noncommercial License 1.0.0**: anyone may use, change and share the code for noncommercial purposes, keeping the license and the copyright notice. **(call)** Strictly, this is "source-available" and not "open source", since open source licenses can't forbid commercial use. The owner keeps all rights, including selling the app. The fonts and libraries inside keep their own licenses. The copyright notice names the GitHub account, not a personal name. **(call)**

## Order of work
1. Merge the finished beta into `main` locally. Create the public repository `PokerTracker` in the owner's account and upload `main`, `pre-release` and `dev`. Nothing is published to users by this.
2. Part 1 on its own branch → `dev` → `pre-release`, which publishes the first PRE. After the owner tries it → `main`, which publishes the first stable release, 0.2.0.
3. Part 2 on its own branch, the same way, as 0.3.0. This also proves that both update notices work.

## Checking it works
- Rules: leaving, returning, several banks, unpaid leavers at a transfer, a bank that isn't playing, every undo, balances that always sum to zero, and version 1 data.
- On the emulator: both apps side by side; an update over existing data in each; offline and broken answers from GitHub; a night with a leaver, a bank change and a close.
- On GitHub: a failing check or audit blocks the merge; a wrong branch is refused; the published APK has the right ID, version and signature.

## Left to the builder
Workflow layout, how data is stored, exact wording and colors. Third-party actions are pinned to exact commits.
