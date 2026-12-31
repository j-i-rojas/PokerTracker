# Poker Tracker

**Keeps the money straight on poker night.** Poker Tracker is an Android app for a group
of friends who play for money. It records who put in how much, checks that the chips add
up, and says exactly who the bank has to pay. It also remembers who is ahead.

It never moves money itself. Your data stays on your phone, with no account and no ads.

**[⬇ Download for Android](https://github.com/j-i-rojas/PokerTracker/releases/latest/download/poker-tracker.apk)**
· [How to install it](#install) · [All versions](https://github.com/j-i-rojas/PokerTracker/releases)

| Your games | A game in progress | Who gets paid |
|:---:|:---:|:---:|
| <img src="docs/screenshots/games.png" width="240" alt="The list of games: one cash game and one elimination tourney in progress, and four finished ones with their winners"> | <img src="docs/screenshots/game.png" width="240" alt="A cash game with $65,000 in the bank and what each of the five players has put in"> | <img src="docs/screenshots/payouts.png" width="240" alt="The payouts: a tick for each player already paid, and what each one won or lost"> |

**What it does**

- [Cash games](#a-cash-game-step-by-step) with rebuys, chips of different values and
  players who leave early
- [Changing the bank](#when-someone-leaves-early) in the middle of a game
- [Tourneys](#tourneys): a league of cash games, or an elimination with a blind timer
- [The clock on a TV](#on-a-tv), with the blinds and who is still in, controlled from the phone
- [Results](#results) for each game, each league and all time
- [Copies of your data](#your-data) that you can move to another phone

## How it works

One person is **the bank**: everyone sends them their money before getting chips, and they
pay everyone at the end. One person, the same or another, records it in the app. The
others need nothing on their phones.

## A cash game, step by step

### 1. Start the game

Tap **New game**, then **Cash game**. Choose the bank and tick who plays. The first time,
add your friends right there. You can also check what each chip color is worth. The chips
and the usual buy-in come from Settings, so you set them once.

### 2. Add the money

When someone's money reaches the bank, tap **Add money** beside their name. The usual
amount is already filled in. The app says how much to hand over in chips. A rebuy is the
same tap again.

| New game | The game | Adding money |
|:---:|:---:|:---:|
| <img src="docs/screenshots/new-game.png" width="240" alt="The form of a new cash game: date, name, bank, cash tourney and who plays"> | <img src="docs/screenshots/game.png" width="240" alt="The game, with an Add money button beside each player"> | <img src="docs/screenshots/buy-in.png" width="240" alt="Mateo adds $10,000, and the app says to hand over chips worth $10,000"> |

Made a mistake? Tap the player's name to see each amount they put in, and delete the wrong
one.

### 3. Count the chips

At the end, tap **Count chips**, then each player, and type how many chips of each color
they have. The game can only be closed when the chips match the money that came in, so a
wrong count shows before anyone is paid.

### 4. Pay everyone

Tap **Close game**. The app lists what the bank sends each player. Tick each one once the
money is sent. Below that is what everyone won or lost tonight.

| Counting | Paying |
|:---:|:---:|
| <img src="docs/screenshots/count.png" width="240" alt="Everyone's chips are counted and all $65,000 match, so the game can be closed"> | <img src="docs/screenshots/payouts.png" width="240" alt="Sofia, the bank, has sent $38,000 of $57,000"> |

Found a mistake later? **Reopen game** lets you correct it.

## When someone leaves early

**A player leaves.** Tap their name, then **Cash out**, and count their chips. The app says
what the bank sends them. Tick it once it is sent. The others play on, and whoever left can
buy in again later.

**The bank leaves.** Tap the bank's name, then **Cash out**, count their chips and choose the
new bank. The old bank keeps what their chips are worth and sends the rest to the new one.
Send the money first, then tap **Money sent**. If the bank isn't playing, tap **Hand over the
bank** instead: there are no chips to count.

| Camila cashes out | The bank pays Camila | Sofia hands over the bank |
|:---:|:---:|:---:|
| <img src="docs/screenshots/cash-out.png" width="240" alt="Camila's chips are counted: Sofia sends Camila $16,500"> | <img src="docs/screenshots/left-early.png" width="240" alt="The game goes on. Camila is marked as left, with a tick for the $16,500 that Sofia sends"> | <img src="docs/screenshots/hand-over.png" width="240" alt="Sofia keeps $8,000 and sends Mateo, the new bank, $40,500"> |

**Undo.** While the game is open you can undo a cash-out by tapping the player, a payment by
unticking it, and the last change of bank with the **Undo** beside it. If the app refuses,
something that came later has to be undone first, and it says what. If the game is closed,
reopen it.

## Tourneys

There are two kinds, both under **Tourneys**:

- **Cash tourney:** a group of cash games with one ranking, such as a winter league. Choose
  it when you start a game.
- **Elimination tourney:** everyone pays the same once, without rebuys, and the prizes go to
  the last players standing. You choose the buy-in, the blind levels and how the pot is
  split.

During an elimination the app shows the clock and the blinds, keeps the screen on, and plays
a sound when the blinds go up. Tap **Knock out** as each player loses, and the app works out
the places and prizes.

| A league | An elimination | The prizes |
|:---:|:---:|:---:|
| <img src="docs/screenshots/league.png" width="240" alt="Winter league: the ranking of six players and the games in it"> | <img src="docs/screenshots/elimination.png" width="240" alt="The blind timer at level 3, with the players still in and the ones knocked out"> | <img src="docs/screenshots/elimination-results.png" width="240" alt="Lucia wins $35,000 of a $50,000 pot, and Camila gets $15,000"> |

**Stats.** Once a game of a cash tourney is closed, tap **Stats** at its top. The chart shows
how each player's winnings went up and down from game to game, with a dashed line over the
games they missed. Tap a player to take their line off or put it back, and tap a game to see
its amounts below. Under them are the awards: best and worst night, most rebuys, winning
streak, most nights won and biggest comeback.

| The race | The awards |
|:---:|:---:|
| <img src="docs/screenshots/stats.png" width="240" alt="The stats of Winter league: a line for each of six players over eight games, with Sofia ending ahead"> | <img src="docs/screenshots/awards.png" width="240" alt="The awards: Diego has the best night, the worst night and the most rebuys, and Mateo the biggest comeback"> |

## On a TV

Show an elimination or the results of a league on a TV with Google Cast, such as one with
Google TV or a Chromecast.

<img src="docs/screenshots/tv.png" width="720" alt="The clock of an elimination on a TV, with the level, the blinds, the next blinds and the players">

1. Open the tourney on the phone and tap the button with a screen, beside **Edit**.
2. Choose the TV. What is open on the phone is now on the TV, and a black bar on the phone
   says so.
3. Go on as always. When you pause, change the level or knock someone out, the TV follows.

The TV plays the sound when the blinds go up, and the phone's screen may turn off. In a league,
choose **Ranking** or **Awards** in the black bar. To show another tourney, open it and tap
**Show this**. **Stop** closes it on the TV.

**The clock doesn't depend on the phone.** If the phone sleeps, loses the Wi-Fi or leaves, the TV
goes on. Open the app again, and it goes back to the TV by itself.

**If you don't see your TV:**

- The phone and the TV must be on the same Wi-Fi, and the TV needs internet.
- From Android 17 on, the phone asks whether the app may find nearby devices. If you said no,
  allow it in Android's settings, under Apps.
- Without the button, your phone doesn't have the Google Play services that casting needs. In a
  league, the button comes once a game is closed.

## Results

**Players** shows who is ahead over all your closed games and tourneys. Settings has a light
and a dark theme, or follows your phone. There you also set your currency symbol.

| All-time results | Dark theme | Blind timer in the dark |
|:---:|:---:|:---:|
| <img src="docs/screenshots/players.png" width="240" alt="All-time results: Lucia leads with $35,000"> | <img src="docs/screenshots/dark-game.png" width="240" alt="A cash game in the dark theme"> | <img src="docs/screenshots/dark-elimination.png" width="240" alt="The blind timer in the dark theme"> |

## Install

You need Android 7 or newer. It has been tested mostly on Android 16.

1. On your phone, download
   [poker-tracker.apk](https://github.com/j-i-rojas/PokerTracker/releases/latest/download/poker-tracker.apk)
   and open it.
2. The first time, Android asks you to allow installing apps from your browser. Follow its
   link to Settings, allow it, go back and open the file again.
3. If Play Protect suggests a scan, you can scan the app, or tap **More details** and then
   **Install without scanning**. It asks because the app isn't in the Play Store. Only
   install the file from this page or from someone you trust.

**Updates.** The app tells you when there is a new version. Tap **Download**, open the file
and choose **Update**. Your data stays. If your browser doesn't show the file, look in its
menu, under Downloads. If there are several, open the newest.

> **Don't uninstall the app to update it: that erases your data.** If Android says that the
> app was not installed, leave it as it is and download the file again from this page.

**From 2027** Google plans to block apps whose developers haven't registered with it. If that
ever affects this app, Android will ask for a one-time setup. What you recorded stays on the
phone; don't uninstall it.

## Your data

Your games are only on your phone. By itself the app uses the internet for one thing: asking
GitHub whether there is a new version. It sends nothing about you or your games, though GitHub
sees your internet address, as any website does. Everything else but the TV works without a
connection.

**When you use a TV,** the names and results it shows go from the phone to the TV over your Wi-Fi,
encrypted. The TV keeps none of them. It loads its page from GitHub and Google, who see its
internet address and that the page was opened, but get no names or results from the app. Google's
part of the app, which does the casting, also tells Google how it is used.

**Make a copy now and then.** In Settings, tap **Export data**, then **Share file** to send it
somewhere safe.

**Move to another phone.** Export on the old phone and send the file to the new one. There,
install the app, open Settings, tap **Import data** and pick the file. Check your games
before you erase anything from the old phone.

**Importing replaces everything in the app.** Two histories can't be combined, so agree on
one person who records. If you import the wrong file, **Restore previous data** in Settings
brings back what you had before the last import.

## Try new things early

**Poker Tracker PRE** is a separate app with a purple icon, where new things are tested. It
may break, so record real nights in the normal app. Get it in Settings, with **Try the
pre-release**. It has its own data and leaves the normal app alone. To go back, just open
Poker Tracker.

To take games from one to the other, export in one and import in the other. That replaces
what the other had. The normal app may not be able to read a file from a newer PRE; it then
says so and changes nothing.

## If something goes wrong

**"Poker Tracker couldn't start", or an empty screen:** don't uninstall it, your data is still
there. In the Play Store, update Android System WebView and Chrome, then close the app and
open it again.

**Anything else:** [open an issue](https://github.com/j-i-rojas/PokerTracker/issues) and say
what you did and what you saw. Issues are public, so leave out names and amounts.

## For developers

How to build, test and publish the app is in [README-DEV.md](README-DEV.md).

## License

[PolyForm Noncommercial 1.0.0](LICENSE): you may use, change and share this code for
any noncommercial purpose, if you keep the license and its notice. Commercial use is
not allowed, so this is "source-available" rather than open source. The font and the
libraries the app uses keep their own licenses; the font's is in `ui/assets/fonts/OFL.txt`.
