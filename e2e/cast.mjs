// The Cast button and the bar, with a stand-in for `Cast.kt`: no TV is needed.
// What the TV does with the messages is in `tv.mjs`. Give the names of cases to
// run only those.
import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";

import {
  changeSaves,
  closeApp,
  connect,
  disconnect,
  doubleTap,
  keepsScreenOn,
  openApp,
  phone,
} from "./device.mjs";

const HOME = "http://tauri.localhost/";
const MINUTE = 60_000;
const YEAR = new Date().getFullYear();
const FILE = "/sdcard/Download/cast-test.json";
const SIX = ["Ana", "Beto", "Caro", "Dani", "Eli", "Fede"];
/** Long enough for a message that must not come. */
const QUIET = 700;
const REFUSED =
  "Poker Tracker can't find TVs without access to nearby devices. Allow it in Android's settings, under Apps.";
const UNREACHABLE =
  "Den TV couldn't be reached. If it still shows the game, close it with the TV's remote.";

let { device, page } = await openApp({ fresh: true });
const android = phone(() => device);

/** Takes the place of `Cast.kt`. Like that, it outlives a page loaded again. */
await page.addInitScript(() => {
  const off = JSON.stringify({ state: "off" });
  window.calls = [];
  const standIn = {
    available: () => !sessionStorage.noServices,
    state: () => sessionStorage.castState ?? off,
    choose: () => void window.calls.push("choose"),
    stop: () => void window.calls.push("stop"),
    send: (text) => void window.calls.push(JSON.parse(text)),
  };
  // Android puts the real one in its place only after this.
  Object.defineProperty(window, "AndroidCast", { get: () => standIn, set() {} });
  window.castSays = (event) => {
    const isOver = ["refused", "unreachable"].includes(event.state);
    sessionStorage.castState = isOver ? off : JSON.stringify(event);
    window.castChanged(JSON.stringify(event));
  };
});

const sheet = () => page.getByRole("dialog");
const button = (name) => page.getByRole("button", { name, exact: true });
const inSheet = (name) => sheet().getByRole("button", { name, exact: true });
const link = (name) => page.getByRole("link", { name });
const goTo = (name) => page.getByRole("link", { name, exact: true }).click();
const heading = (name) => page.getByRole("heading", { name, exact: true }).waitFor();
const see = (text) => page.getByText(text, { exact: true }).first().waitFor();
const gone = (text) => page.getByText(text, { exact: true }).waitFor({ state: "detached" });
const castButton = () => button("Show on a TV");
const radio = (name) => page.getByRole("radio", { name, exact: true });

const load = () =>
  page.evaluate(() => (window.realInvoke ?? window.__TAURI__.core.invoke)("load"));
const send = (action) =>
  page.evaluate(
    (action) => (window.realInvoke ?? window.__TAURI__.core.invoke)("apply", { action }),
    action,
  );

const calls = () => page.evaluate(() => window.calls);
const messages = async () => (await calls()).filter((call) => call.screen);
const says = (event) => page.evaluate((event) => window.castSays(event), event);
const isOn = () => says({ state: "on", tv: "Den TV", cast: "1234" });
const isLost = () => says({ state: "lost", tv: "Den TV" });

/** Waits for message number `count` since the page was loaded, and that no other
    comes. Returns its screen. */
async function sent(count) {
  for (let tries = 0; tries < 50 && (await messages()).length < count; tries++) {
    await page.waitForTimeout(100);
  }
  await page.waitForTimeout(QUIET);
  const all = await messages();
  assert.equal(all.length, count, JSON.stringify(all.map((message) => message.screen.kind)));
  const last = all.at(-1);
  assert.equal(last.cast, "1234");
  assert.equal(last.v, 1);
  assert.ok(Math.abs(last.now_ms - (await page.evaluate(() => Date.now()))) < 10_000);
  return last.screen;
}

/** Taps the button and has the TV connect, as `Cast.kt` tells it. */
async function cast() {
  await castButton().click();
  assert.equal((await calls()).at(-1), "choose");
  await says({ state: "connecting", tv: "Den TV" });
  await see("Connecting to Den TV");
  await isOn();
  await see("On Den TV");
}

async function makeEvent({ name = "Holiday knockout", started = true, out = [], closed = false } = {}) {
  const { players } = await load();
  const id = (name) => players.find((player) => player.name === name).id;
  const event = randomUUID();
  const setup = {
    date: `${YEAR}-06-05`,
    name,
    bank: id("Ana"),
    players: SIX.map(id),
    buy_in: 1_000_000,
    starting_chips: 5_000,
    levels: [1, 2, 3, 4].map((n) => ({ small: 25 * n, big: 50 * n, minutes: 15 })),
    split: [50, 30, 20],
  };
  await send({ CreateElimination: { id: event, setup } });
  for (const name of SIX) await send({ SetBuyInPaid: { event, player: id(name), paid: true } });
  if (started) await send({ StartElimination: { event } });
  for (const name of out) await send({ KnockOut: { event, player: id(name) } });
  if (closed) await send({ CloseElimination: { event } });
  return event;
}

const makeTourney = async (name) => {
  const id = randomUUID();
  await send({ CreateCashTourney: { id, name } });
  return id;
};

async function makeGame(name, tourney, { open = false } = {}) {
  const { players, settings } = await load();
  const [ana, beto] = ["Ana", "Beto"].map((name) => players.find((p) => p.name === name).id);
  const game = randomUUID();
  const { chip_set, usual_buy_in } = settings;
  const about = { date: `${YEAR}-06-05`, name, bank: ana, tourney, chip_set, usual_buy_in };
  await send({ CreateCashGame: { id: game, ...about, players: [ana, beto] } });
  for (const [player, dollars] of [[ana, 200], [beto, 0]]) {
    await send({ AddBuyIn: { game, player, buy_in: randomUUID(), amount: 1_000_000 } });
    await send({ SetCount: { game, player, counts: [dollars, 0, 0, 0] } });
  }
  if (!open) await send({ CloseCashGame: { game } });
}

async function makeLeague(name = "Winter league") {
  const id = await makeTourney(name);
  await makeGame("Friday night", id);
  return id;
}

/** Shows the list of games with what was made without the screens. */
async function reload() {
  await page.goto(HOME);
  await heading("Games");
}

/** From any screen, without loading the page again. */
async function open(path) {
  // Presses are ignored for a moment after something opens or closes.
  await page.waitForTimeout(400);
  await page.evaluate((path) => {
    const away = document.createElement("a");
    away.href = path;
    document.body.append(away);
    away.click();
    away.remove();
  }, path);
  await page.waitForFunction((path) => location.pathname.startsWith(path), path);
}

const ALL_OUT = ["Fede", "Eli", "Beto", "Caro", "Ana"];

/** Every case starts on Games, with six players and nothing else, and no TV. */
const cases = {
  async whereItIs() {
    const events = {
      setUp: await makeEvent({ started: false }),
      running: await makeEvent(),
      finished: await makeEvent({ out: ALL_OUT }),
      closed: await makeEvent({ out: ALL_OUT, closed: true }),
    };
    const league = await makeLeague();
    const empty = await makeTourney("No games");
    const unfinished = await makeTourney("One open game");
    await makeGame("Still open", unfinished, { open: true });
    const { cash_games } = await load();
    await reload();
    for (const [name, id] of Object.entries(events)) {
      await open(`/elimination/${id}`);
      await button("Edit").waitFor();
      assert.equal(await castButton().count(), 1, name);
    }
    for (const [id, count] of [[league, 1], [empty, 0], [unfinished, 0]]) {
      await open(`/tourneys/cash/${id}`);
      await button("Edit").waitFor();
      assert.equal(await castButton().count(), count, `tourney ${id}`);
    }
    for (const { id, name } of cash_games) {
      await open(`/cash/${id}`);
      await page.getByRole("heading").first().waitFor();
      assert.equal(await castButton().count(), 0, name);
    }
  },

  async noServices() {
    const event = await makeEvent();
    const league = await makeLeague();
    await page.evaluate(() => (sessionStorage.noServices = "1"));
    await reload();
    for (const path of [`/elimination/${event}`, `/tourneys/cash/${league}`]) {
      await open(path);
      await button("Edit").waitFor();
      assert.equal(await castButton().count(), 0, path);
    }
  },

  async elimination() {
    await makeEvent();
    await reload();
    await link(/^Holiday knockout/).click();
    await cast();
    let shown = await sent(1);
    assert.equal(shown.kind, "elimination");
    assert.equal(shown.still_in, "6 of 6 still in");
    assert.deepEqual(shown.players.map((row) => row.name).toSorted(), SIX);
    assert.equal(shown.levels.length, 4);
    // The clock runs, and the page on the TV counts by itself.
    await page.waitForTimeout(3_000);
    await sent(1);

    await button("Pause timer").click();
    assert.equal((await sent(2)).tag, "Paused");
    await button("Level forward").click();
    assert.equal((await sent(3)).timer.level, 1);
    await button("Knock out Beto").click();
    assert.equal((await sent(4)).still_in, "5 of 6 still in");
    // From another screen too.
    await open("/players");
    await button("Edit Caro").click();
    await sheet().getByLabel("Name").fill("Carolina");
    await inSheet("Save name").click();
    shown = await sent(5);
    assert.ok(shown.players.some((row) => row.name === "Carolina"));
  },

  async levelsEdited() {
    const id = await makeEvent({ started: false });
    await reload();
    await open(`/elimination/${id}`);
    await cast();
    assert.equal((await sent(1)).tag, "Not started");
    await button("Edit").click();
    await page.getByRole("button", { name: /^Blind levels/ }).click();
    await page.getByLabel("Level 1 minutes", { exact: true }).fill("20");
    await button("Save changes").click();
    assert.equal((await sent(2)).levels[0].level.minutes, 20);
    await button("Start tourney").click();
    assert.equal((await sent(3)).tag, null);
  },

  async theEnd() {
    await makeEvent({ out: ALL_OUT.slice(0, 4) });
    await reload();
    await link(/^Holiday knockout/).click();
    await cast();
    await button("Knock out Ana").click();
    await heading("Dani wins");
    assert.equal((await sent(2)).kind, "end");
    await see("On Den TV");
  },

  async league() {
    const league = await makeLeague();
    await reload();
    await open(`/tourneys/cash/${league}`);
    await cast();
    assert.equal((await sent(1)).kind, "ranking");
    assert.ok(await radio("Ranking").isChecked());
    await radio("Awards").click();
    assert.equal((await sent(2)).kind, "awards");
    assert.ok(await radio("Awards").isChecked());
    assert.ok(await radio("Board").isChecked(), "the phone stays as it was");
    await radio("Stats").click();
    await sent(2);
    await radio("Ranking").click();
    assert.equal((await sent(3)).kind, "ranking");
    assert.ok(await radio("Stats").isChecked());
  },

  async another() {
    const event = await makeEvent();
    const league = await makeLeague();
    await reload();
    await open(`/elimination/${event}`);
    await cast();
    await sent(1);
    await open(`/tourneys/cash/${league}`);
    await see("Den TV shows Holiday knockout");
    assert.equal(await radio("Ranking").count(), 0);
    assert.equal(await button("Stop").count(), 0);
    await sent(1);
    await button("Show this").click();
    assert.equal((await sent(2)).kind, "ranking");
    await see("On Den TV");
    await open(`/elimination/${event}`);
    await see("Den TV shows Winter league");
  },

  /** A league without a closed game has nothing to show, and isn't what is on the TV. */
  async anotherWithoutGames() {
    const league = await makeLeague();
    const event = await makeEvent();
    const empty = await makeTourney("New league");
    await reload();
    await open(`/tourneys/cash/${league}`);
    await cast();
    await sent(1);
    await open(`/tourneys/cash/${empty}`);
    await see("Den TV shows Winter league");
    assert.equal(await radio("Ranking").count(), 0);
    assert.equal(await button("Stop").count(), 0);
    assert.equal(await button("Show this").count(), 0);
    await open(`/elimination/${event}`);
    await button("Show this").click();
    await sent(2);
    await open(`/tourneys/cash/${empty}`);
    await see("Den TV shows Holiday knockout");
    assert.equal(await button("Stop").count(), 0);
  },

  async stop() {
    await makeEvent();
    await reload();
    await link(/^Holiday knockout/).click();
    await cast();
    await sent(1);
    await button("Stop").click();
    assert.equal((await calls()).at(-1), "stop");
    await says({ state: "off" });
    await gone("On Den TV");
    await button("Knock out Beto").click();
    await see("5 of 6 still in");
    await sent(1);
    assert.equal(await castButton().count(), 1);
  },

  async lost() {
    const event = await makeEvent();
    const league = await makeLeague();
    await reload();
    await open(`/elimination/${event}`);
    await cast();
    await sent(1);
    await isLost();
    await see("Reconnecting to Den TV. Its clock keeps running.");
    await button("Knock out Beto").click();
    await see("5 of 6 still in");
    await button("Pause timer").click();
    await button("Resume timer").waitFor();
    assert.equal((await load()).eliminations[0].knocked_out.length, 1);
    await sent(1);
    // The list can be opened and closed again. That changes nothing.
    await open(`/tourneys/cash/${league}`);
    await castButton().click();
    assert.equal((await calls()).at(-1), "choose");
    await isOn();
    const shown = await sent(2);
    assert.equal(shown.still_in, "5 of 6 still in");
    assert.equal(shown.tag, "Paused");
    await see("Den TV shows Holiday knockout");
    // The league has no clock.
    await button("Show this").click();
    await sent(3);
    await isLost();
    await see("Reconnecting to Den TV.");
  },

  async savingFails() {
    await makeEvent();
    await reload();
    await link(/^Holiday knockout/).click();
    await cast();
    await sent(1);
    await changeSaves(page, { error: { Storage: "disk_full" } });
    await button("Knock out Beto").click();
    await page.getByRole("alert").waitFor();
    await sent(1);
  },

  async deleted() {
    await makeEvent();
    await reload();
    await link(/^Holiday knockout/).click();
    await cast();
    await sent(1);
    await button("Edit").click();
    await inSheet("Delete tourney").click();
    await inSheet("Delete tourney").click();
    await heading("Games");
    assert.deepEqual(await sent(2), { kind: "empty" });
  },

  async replaced() {
    const league = await makeLeague();
    const data = { ...(await load()), cash_games: [], cash_tourneys: [], eliminations: [] };
    const file = { app: "poker-tracker", format_version: 2, exported_at_ms: 1, data };
    await device.push(Buffer.from(JSON.stringify(file)), FILE);
    await reload();
    await open(`/tourneys/cash/${league}`);
    await cast();
    await sent(1);
    await goTo("Settings");
    await button("Import data").click();
    await android.pick("cast-test.json");
    await button("Import this file").click();
    await inSheet("Replace data").click();
    await see("Import finished");
    assert.deepEqual(await sent(2), { kind: "empty" });
  },

  async loadedAgain() {
    const league = await makeLeague();
    await reload();
    await open(`/tourneys/cash/${league}`);
    await cast();
    await radio("Awards").click();
    await sent(2);
    await reload();
    // The first message of the new page. It never says that there is nothing.
    assert.equal((await sent(1)).kind, "awards");
    await open(`/tourneys/cash/${league}`);
    await see("On Den TV");
    assert.ok(await radio("Awards").isChecked());
  },

  async twice() {
    await makeEvent();
    await reload();
    await link(/^Holiday knockout/).click();
    await doubleTap(page, castButton());
    await page.waitForTimeout(QUIET);
    assert.deepEqual(await calls(), ["choose"]);
  },

  async refused() {
    await tellsOnce({ state: "refused" }, REFUSED);
  },

  async unreachable() {
    await tellsOnce({ state: "unreachable", tv: "Den TV" }, UNREACHABLE);
  },

  /** On a small phone with large text the title keeps its words whole. */
  async titleStaysWhole() {
    const id = await makeEvent();
    await reload();
    await open(`/elimination/${id}`);
    await castButton().waitFor();
    const lines = () =>
      page.evaluate(() => {
        const title = document.querySelector("h1");
        const range = document.createRange();
        return title.textContent.split(" ").map((word) => {
          const at = title.textContent.indexOf(word);
          range.setStart(title.firstChild, at);
          range.setEnd(title.firstChild, at + word.length);
          return new Set([...range.getClientRects()].map((rect) => rect.top)).size;
        });
      });
    const wide = () => page.evaluate(() => document.querySelector("main").scrollWidth <= innerWidth);
    for (const width of ["", "300px", "250px"]) {
      await page.evaluate((width) => (document.querySelector(".top").style.width = width), width);
      assert.deepEqual(await lines(), [1, 1], width);
      assert.ok(await wide(), width);
    }
  },

  /** What Android is asked, without a page connected, as that keeps the screen on. */
  async phoneQuiet() {
    await makeEvent();
    await reload();
    await page.evaluate(() => {
      window.tones = 0;
      const start = OscillatorNode.prototype.start;
      OscillatorNode.prototype.start = function (...args) {
        window.tones++;
        return start.apply(this, args);
      };
      const now = Date.now;
      window.moveClock = (ms) => (Date.now = () => now.call(Date) + ms);
    });
    const tones = () => page.evaluate(() => window.tones);
    const moveClock = (ms) => page.evaluate((ms) => window.moveClock(ms), ms);
    await link(/^Holiday knockout/).click();
    await cast();
    await moveClock(16 * MINUTE);
    await see("Level 2");
    await page.waitForTimeout(1_000);
    assert.equal(await tones(), 0, "the TV chimes");
    await isLost();
    await see("Reconnecting to Den TV. Its clock keeps running.");
    await page.waitForTimeout(1_000);
    assert.equal(await tones(), 0, "no chime for a level from before");
    await moveClock(31 * MINUTE);
    await see("Level 3");
    await page.waitForTimeout(1_000);
    assert.equal(await tones(), 1, "without the TV the phone chimes");

    await isOn();
    await see("On Den TV");
    // The page stays as it is without its connection.
    const LOST_AFTER = 9_000;
    const lostAt = Date.now() + LOST_AFTER;
    await page.evaluate(
      (ms) => setTimeout(() => window.castSays({ state: "lost", tv: "Den TV" }), ms),
      LOST_AFTER,
    );
    await closeApp({ device, page });
    ({ device } = await connect());
    await new Promise((resolve) => setTimeout(resolve, 1_500));
    const withTv = await keepsScreenOn(device);
    assert.ok(Date.now() < lostAt, "too slow to tell");
    assert.equal(withTv, false, "the TV has the clock");
    await new Promise((resolve) => setTimeout(resolve, lostAt + 1_500 - Date.now()));
    assert.equal(await keepsScreenOn(device), true, "without the TV");
    await disconnect(device);
    // The stand-in is gone after this, so this is the last case.
    ({ device, page } = await openApp({ fresh: false }));
  },
};

async function tellsOnce(event, text) {
  const id = await makeEvent();
  await reload();
  await open(`/elimination/${id}`);
  await castButton().click();
  await says(event);
  await see(text);
  assert.equal(await button("Stop").count(), 0);
  await open("/games");
  await open(`/elimination/${id}`);
  await button("Edit").waitFor();
  assert.equal(await page.getByText(text).count(), 0, "said once");
  // The button still works.
  await cast();
  await sent(1);
}

const chosen = process.argv.slice(2);
try {
  await heading("Games");
  await reload();
  for (const name of chosen.length ? chosen : Object.keys(cases)) {
    await page.evaluate(() => sessionStorage.clear());
    const { players, cash_games, cash_tourneys, eliminations } = await load();
    for (const { id } of cash_games) await send({ DeleteCashGame: { game: id } });
    for (const { id } of cash_tourneys) await send({ DeleteCashTourney: { id } });
    for (const { id } of eliminations) await send({ DeleteElimination: { event: id } });
    for (const { id } of players) await send({ DeletePlayer: { id } });
    for (const name of SIX) await send({ AddPlayer: { id: randomUUID(), name } });
    await reload();
    await cases[name]();
    console.log(`cast: ${name} passed`);
  }
  await device.shell(`rm -f ${FILE}`);
  await closeApp({ device, page });
  console.log("cast: passed");
} catch (error) {
  // First, since disconnecting can hang.
  console.error(error);
  process.exitCode = 1;
  await disconnect(device);
}
