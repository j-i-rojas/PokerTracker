# Poker Tracker on the TV

Design, 31 December 2026. Pictures of every screen are in [2026-12-31-tv-cast](2026-12-31-tv-cast).

## What and why

On a poker night only the phone that records the game shows the clock and the blinds. The
owner wants everyone in the room to see them on a TV while they play, and to show a league's
stats there, all controlled from that phone. It must also work on friends' TVs, with nothing
to install on them.

**Goals**

- An elimination on the TV: clock, blinds, who is in and who is out, then places and prizes.
- The stats of a cash tourney on the TV: ranking with the race, and awards.
- The phone is the only control. Recording a game works exactly as it does today.
- The clock on the TV goes on, and is right, whatever happens to the phone.

**Non-goals**

- Cash games on the TV: they only keep track of money.
- TVs without Google Cast, an app for the TV, or the TV remote as a control.
- Old Chromecasts. It is made for Google TV, as the owner asked: TVs that have it, and Chromecasts
  with it. On others it may work. Where the page can't start, it says that the TV is too old, in
  plain HTML, as `ui/index.html` does for old phones.
- Several phones controlling one TV, or one phone showing on several TVs.
- A server or account of ours, or saving anything on the TV.

**It has failed, even if it works, when**

- the TV shows a wrong time or wrong blinds;
- it interrupts something else that someone is watching;
- a problem with casting stops or slows down recording a game;
- updating the TV page breaks casting for a friend with an older app.

## Approaches

| Way | Trades off |
|---|---|
| **A page in Rust that the TV loads through Google Cast (chosen)** | Nothing to install on the TV, and it uses the app's own rules for the clock and chart. It needs internet, a page online and a Google Cast account ($5, paid) |
| The same page in plain JavaScript | Lighter, but the clock and chart rules would exist twice |
| An app installed on the TV | Works without internet, but has to be installed and updated on each TV |

The owner chose Cast over an installed app because it also works at friends' houses, and the
Rust page over the others.

**Already tried** on the owner's Chromecast, with a throwaway in `spikes/cast-clock` that isn't
committed. What it showed:

- The Rust page loads and stayed up for 24 minutes without the phone, with no screensaver. Its
  longest freeze was 0.6 seconds. The owner then tested the running clock, the chime and
  reconnecting, and says they work.
- The connection dropped after about 18 minutes with the phone locked. Google's library gets
  it back by itself only for video and music, so the app has to do it.
- On Android 17 the app finds no TV without the permission `ACCESS_LOCAL_NETWORK`. Google
  suggests the system's Output Switcher instead, but it is documented only for apps that play
  media, so we use the permission.

## What people see

Layouts, colors and type as in the pictures: the app's own, in Archivo, always in the app's
dark colors whatever the phone uses. Everything is sized by the screen, and keeps clear of its
edges, which some TVs cut off.

### On the TV

**Elimination** ([picture](2026-12-31-tv-cast/elimination.png)). Left: the level, the clock, the
blinds and the next blinds, or "Last level". Right: how many are still in, then the players, with
those out crossed out and their place. "Paused" shows in yellow, with the clock dimmed. No money
until the end.

- A new level chimes on the TV, with the sound the app has. Levels that passed while the page
  couldn't run don't chime late.
- Before it starts it shows the first level's full time, and "Not started" instead of "Paused".

**The end of an elimination** ([picture](2026-12-31-tv-cast/end.png)). When one player is left it
replaces the clock by itself: the winner and prize, the pot and its split, and everyone's place
and prize. Undoing the last knockout brings the clock back.

**Ranking** ([picture](2026-12-31-tv-cast/ranking.png)). The race as a running total, beside the
ranking. The chart has the first six of the ranking, and the list has their colors. Others are in
the list without a color.

**Awards** ([picture](2026-12-31-tv-cast/awards.png)). The awards that the phone shows, with the
same words, so the comeback also says after which games, which the picture leaves out. One that nobody has yet is left out, and the rest fill the room.

**When the lists are long.** Ten players fit at the size in the pictures, and up to twenty by
shrinking. Beyond that the list ends in "and 4 more": in an elimination those out first are left
out first, and in a ranking the last ones. Long names are cut with "…".

**Nothing to show.** Until the phone says what to show, and if the tourney shown is deleted or all
data is replaced, the TV shows the app's name and "Choose what to show on the phone".

### On the phone

[Pictures](2026-12-31-tv-cast/phone.png). They change only the screens of an elimination and of a
cash tourney.

1. **Cast button** beside Edit. For a cash tourney it appears once a game is closed, since before
   that there are no stats. Without Google Play services there is no button. Tapping it lists the
   TVs, in Google's own window. On Android 17 the phone first asks, once, to let the app find
   devices on the Wi-Fi. If refused, the app says that it can't find TVs without it, and how to
   allow it in Android's settings.
2. **What is open goes to the TV** on connecting: the elimination, or the league's ranking.
3. **A black bar** under the title says "On Den TV", with **Stop**. In a league it also has
   **Ranking** and **Awards**, which change only the TV.
4. **Another tourney** never changes the TV. Its bar says what the TV shows, with **Show this**.
5. **Connection lost:** the bar says that it is reconnecting and, for an elimination, that the clock
   keeps running. While the app is open it goes back by itself and sends what changed. If it can't,
   the Cast button works as at first.

Every saved change to what the TV shows is sent at once. While connected to a TV that shows a
running elimination, the phone doesn't chime and may turn its screen off. Without the connection
both are as today.

**Stop** closes the page on the TV, and the app forgets that TV. If the connection is lost at that
moment, it still forgets the TV at once, and says that the page may stay on until it is closed with
the TV's remote.

**If someone else takes the TV,** casting ends and the phone doesn't take it back. That goes for
another app, and also for a friend who casts from their own Poker Tracker: the last one to tap Cast has
the TV. Each cast has its own ID, which the page knows, so that the first phone can tell.

## How it works

```
Phone: page (Leptos) → bridge (Kotlin, Google's Cast library) → Wi-Fi → TV: page (Leptos)
                                                    the TV loads the page from GitHub Pages
```

**The page for the TV** is a new crate, built by Trunk like `ui`. It uses `poker-core` for the
clock. The arithmetic of the chart, now in `ui/src/chart.rs`, moves to where both can use it. Colors
and font come from the same files as the app's.

**Messages.** The phone sends all that a screen needs, each time, never only what changed. So a lost
message heals with the next, and a new connection needs nothing special.

- Words and amounts come ready to show, so the page has no rules about money and no language.
  Only the clock and the chart come as numbers.
- The clock comes as levels, `Timer` and the phone's time when sent. The page works out how far its
  own clock is from the phone's, and counts by itself.
- Each has a version number. The page understands every version that a released app sends. Saved
  examples of each are kept as tests, as `crates/core/tests/data` does for exports. For a version
  that is newer than it knows, it says to try again later, as the page is updated before the app.
- One message may have up to 64 KB, Google's limit. The race is cut to its latest games if needed.

**The bridge** is Kotlin, called by the page the way `ScreenLock` in `MainActivity.kt` is, in a file
of its own. It knows about TVs, connecting and sending text, and nothing about poker. Which TV and
what it shows are remembered outside the saved games, so exports don't change.

**Reconnecting must not take over a TV.** The phone may go back only while our page is still running
there, with this phone's cast. Google's library documents no simple way to ask that. So the first task is to find one, such
as the status that a TV announces. If there is none, the app doesn't go back by itself: the bar gets
a **Reconnect** button instead.

**The page closes itself** after four hours without a phone, so that a forgotten TV doesn't show it
all night.

**Failures** of casting only ever show in the bar. They never block saving, nor show as an error of
the game.

## Publishing

- **Two pages and two Cast app IDs**, for Poker Tracker and for PRE, so that trying PRE can't break
  the stable one. The stable ID is `B29D1E8A`. The version says which one a build uses, as it already
  does for its name and icon.
- **GitHub Pages** hosts both. It isn't turned on yet. Deploy publishes the page of its branch and
  leaves the other alone, before it publishes the app.
- **The stable page goes first.** Until Google has published it, friends would have a Cast button that
  finds no TV. So it has to be online and published before the release of Poker Tracker that has the
  button. That needs a way to publish the page alone. PRE has the button from the start.
- **`scripts/check-apk.sh` refuses new permissions**, and Google's library adds some. Allow exactly
  those that the finished app has, with a reason for each in README-DEV.md. Remove those that casting
  works without.
- `usesCleartextTraffic` stays off, and the page inside the app may not reach any new address: only
  the bridge talks to the TV.

**What only the owner can do**

1. Turn on GitHub Pages for the repository.
2. In the Cast console: add the second app for PRE, set both addresses, fill in name, description
   and icon, and publish the stable one. PRE can stay unpublished, with test TVs registered.

**A risk to know about.** Google's terms for Cast apply Google Play's content rules, which are
strict about gambling with real money. Poker Tracker only keeps records and moves no money, but Google
could still see it otherwise and refuse or remove it. Describe it as what it is. If that happens, only
TVs registered in the console work, and the owner decides whether the button still goes in the stable
app.

## Privacy

README.md says that the app uses the internet only to ask about updates, and must change. The new
facts: when you cast, names and results go from the phone to the TV over the Wi-Fi, encrypted by Cast.
The TV loads our page from GitHub and Google's library from Google, who see the TV's internet address
and that the page was opened. Neither gets names or results from us. The page saves nothing.

README.md also gets a section on casting, with a picture.

## Testing

- **Rules:** what each screen is sent, for each stage of an elimination, ties in awards, long lists
  and no closed games. The clock of the TV with the phone's clock ahead and behind.
- **The page:** in Chrome at 1920×1080 and 1280×720, fed with saved messages, one per screen and one
  per released version, with the longest names and amounts.
- **The phone:** end-to-end tests with a stand-in for the bridge: connecting, the bar, Show this,
  losing the connection and Stop. Emulators can't cast.
- **On a real TV, by hand,** before each release that touches this: an elimination with the phone
  locked for 25 minutes, reconnecting, starting YouTube on the TV meanwhile, the end and an undo, both
  stats, and Stop. The steps go in README-DEV.md.

## Decided by the owner

Cast; the Rust page; elimination and cash tourney stats only; the elimination layout with the list of
players; the other three TV screens; the phone's button and bar; no prizes until the end; dark on the
TV; no automatic switching between ranking and awards; only the TV chimes while connected.

## My calls, to check

- Two Cast app IDs, so PRE is separate.
- The permission question on Android 17, instead of Android's own list of devices.
- "Not started", the empty screen, and the Cast button only after the first closed game.
- Up to twenty players in the list, then "and 4 more".
- The page closes after four hours without a phone.
- The last phone to cast has the TV, and the first one doesn't take it back.
- Stop forgets the TV even when it can't reach it.
- The button waits for Google to publish the stable page.
- A Reconnect button if the phone can't tell whether our page is still on the TV.

## Left to the builder

Names and places of files, the exact form of the messages, how Deploy publishes the pages, and the
order of the work. But two things come first because they could change the design: telling whether
our page, with this phone's cast, is still on the TV, and Google's library inside a release build of the real app.
