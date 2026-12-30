// Elimination tourneys: setup, the blind timer, knockouts and prizes. Give the
// names of cases to run only those.
import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";

import {
  adb,
  changeSaves,
  closeApp,
  connect,
  disconnect,
  doubleTap,
  forceStop,
  keepsScreenOn,
  openApp,
} from "./device.mjs";

const HOME = "http://tauri.localhost/";
const TEN = 1_000_000;
const MINUTE = 60_000;
/** Presses are ignored for a moment after something opens or closes. */
const SETTLE = 400;
const NOT_TURNED = "The emulator did not turn its screen back within 5 seconds.";
const FULL = { Storage: "disk_full" };
const YEAR = new Date().getFullYear();
const SIX = ["Ana", "Beto", "Caro", "Dani", "Eli", "Fede"];
/** First out first, from Task 5: Dani wins, Ana is second and Caro third. */
const ORDER = ["Fede", "Eli", "Beto", "Caro", "Ana"];

let { device, page } = await openApp({ fresh: true });

const sheet = () => page.getByRole("dialog");
const button = (name) => page.getByRole("button", { name, exact: true });
const inSheet = (name) => sheet().getByRole("button", { name, exact: true });
const link = (name) => page.getByRole("link", { name });
const box = (name) => page.getByRole("checkbox", { name });
const field = (name) => page.getByLabel(name, { exact: true });
const goTo = (name) => page.getByRole("link", { name, exact: true }).click();
const heading = (name) => page.getByRole("heading", { name, exact: true }).waitFor();
const see = (text) => page.getByText(text, { exact: true }).first().waitFor();
const missing = async (text) =>
  assert.equal(await page.getByText(text, { exact: true }).count(), 0, text);
const noSheet = () => sheet().waitFor({ state: "detached" });
const settle = () => page.waitForTimeout(SETTLE);
const notice = () => page.locator(".notice");
const knockOut = (name) => button(`Knock out ${name}`).click();
const path = () => page.evaluate(() => location.pathname);

const load = () =>
  page.evaluate(() => (window.realInvoke ?? window.__TAURI__.core.invoke)("load"));

const send = (action) =>
  page.evaluate(
    (action) => (window.realInvoke ?? window.__TAURI__.core.invoke)("apply", { action }),
    action,
  );

/** The first event, as it is stored. */
const event = async () => (await load()).eliminations[0];

/** The texts of the rows of the card at `at`. */
async function rows(at) {
  const texts = await page.locator("main .card").nth(at).locator(".row").allInnerTexts();
  return texts.map((text) => text.replace(/\s+/g, " ").trim());
}

async function until(what, check) {
  for (let tries = 0; tries < 50; tries++) {
    if (await check()) return;
    await page.waitForTimeout(100);
  }
  assert.fail(what);
}

/** Waits until the rows of the card at `at` are `expected`. */
async function seeRows(at, expected) {
  let shown;
  for (let tries = 0; tries < 50; tries++) {
    shown = await rows(at);
    if (JSON.stringify(shown) === JSON.stringify(expected)) return;
    await page.waitForTimeout(100);
  }
  assert.deepEqual(shown, expected);
}

/** The seconds the timer shows. */
async function clock() {
  const text = await page.getByRole("timer").locator("span").first().innerText();
  assert.match(text, /^\d{2,3}:\d\d$/);
  const [minutes, seconds] = text.split(":").map(Number);
  return minutes * 60 + seconds;
}

async function between(low, high) {
  const shown = await clock();
  assert.ok(low <= shown && shown <= high, `${shown} is not from ${low} to ${high}`);
}

/** The page's clock runs `ms` ahead of the phone's from now on. The Rust side
    still stamps actions with the phone's own. */
const moveClock = (ms) =>
  page.evaluate((ms) => {
    window.realNow ??= Date.now;
    Date.now = () => window.realNow.call(Date) + ms;
  }, ms);

/** Has the page think it went to the background, or came back. Playwright hides
    the real thing from it, which `screenStaysOn` tests. */
const setHidden = (hidden) =>
  page.evaluate((hidden) => {
    Object.defineProperty(document, "hidden", { configurable: true, value: hidden });
    document.dispatchEvent(new Event("visibilitychange", { bubbles: true }));
  }, hidden);

/** Notes each tone from now on in `window.tones`, and how loud the page's sound
    ever got in `window.loudest`. */
const listen = () =>
  page.evaluate(() => {
    window.tones = [];
    window.loudest = 0;
    if (window.listening) return;
    window.listening = true;
    const start = OscillatorNode.prototype.start;
    OscillatorNode.prototype.start = function (...args) {
      window.tones.push(this.context.state);
      return start.apply(this, args);
    };
    const connect = AudioNode.prototype.connect;
    AudioNode.prototype.connect = function (to, ...rest) {
      if (to instanceof AudioDestinationNode) {
        const meter = new AnalyserNode(this.context);
        connect.call(this, meter);
        const samples = new Float32Array(meter.fftSize);
        setInterval(() => {
          meter.getFloatTimeDomainData(samples);
          window.loudest = Math.max(window.loudest, ...samples.map(Math.abs));
        }, 20);
      }
      return connect.call(this, to, ...rest);
    };
  });

const tones = () => page.evaluate(() => window.tones.length);

const levels = (count, minutes = 15) =>
  Array.from({ length: count }, (_, i) => ({ small: 25 * (i + 1), big: 50 * (i + 1), minutes }));

const withBlinds = (smalls) => smalls.map((small) => ({ small, big: 2 * small, minutes: 15 }));
/** The ones a new event has. */
const DEFAULT_LEVELS = withBlinds([25, 50, 100, 150, 200, 300, 500, 1_000]);

/**
 * Starts the app again on a phone `width` wide (in the page's pixels), or on its
 * side, with this text size. Does `test`, and puts the phone back as it was,
 * also if that fails or ends the script.
 */
async function onPhone({ width, onItsSide = false, text = 1 }, test) {
  const shell = async (command) => (await device.shell(command)).toString().trim();
  const setting = async (name, usual) => {
    const value = await shell(`settings get system ${name}`);
    return `settings put system ${name} ${value === "null" ? usual : value}`;
  };
  const upright = await setting("user_rotation", 0);
  const [, pixels] = /Physical size: (\d+)x/.exec(await shell("wm size"));
  const override = /Override density: (\d+)/.exec(await shell("wm density"))?.[1];
  const before = [
    `wm density ${override ?? "reset"}`,
    await setting("font_scale", 1),
    upright,
    // Android keeps the phone on its side if it may turn by itself again before
    // it has turned back.
    `for i in $(seq 50); do dumpsys window displays | grep mDisplayRotation=ROTATION_${90 * upright.at(-1)} >/dev/null && turned=1 && break; sleep 0.1; done; [ "$turned" ] || echo "${NOT_TURNED}"`,
    await setting("accelerometer_rotation", 1),
  ];
  const wanted = [`settings put system font_scale ${text}`];
  if (width) wanted.push(`wm density ${Math.round((pixels * 160) / width)}`);
  if (onItsSide) {
    wanted.push("settings put system accelerometer_rotation 0");
    wanted.push("settings put system user_rotation 1");
  }
  const reopen = async (commands) => {
    // First, or the app would start its screen again for each change.
    await forceStop(device);
    let said = "";
    for (const command of commands) said += await shell(command);
    if (said.includes(NOT_TURNED)) throw new Error(NOT_TURNED);
    await new Promise((resolve) => setTimeout(resolve, 1_000));
    await disconnect(device);
    ({ device, page } = await openApp({ fresh: false }));
    await heading("Games");
  };
  // An error on the page ends the script at once, so without `finally`.
  const phone = device;
  const putBack = () => {
    if (adb(phone, "shell", before.join("; ")).includes(NOT_TURNED)) {
      console.error(NOT_TURNED);
      process.exitCode = 1;
    }
  };
  process.once("exit", putBack);
  try {
    await reopen(wanted);
    if (width) {
      const shown = await page.evaluate(() => screen.width);
      assert.ok(Math.abs(shown - width) <= 1, `${shown} wide instead of ${width}, text ${text}`);
    }
    if (onItsSide) assert.ok(await page.evaluate(() => innerWidth > innerHeight), "on its side");
    await test();
  } finally {
    await reopen(before);
    process.off("exit", putBack);
  }
}

/**
 * A point of a button, to press it later without looking again. `down` is how
 * far from its top: 0 is its upper edge and 1 its lower one.
 */
async function spot(locator, down = 0.5) {
  const { x, y, width, height } = await locator.boundingBox();
  return [x + width / 2, y + height * down];
}

/** How far down the list of players starts, on a page that isn't scrolled. */
const listTop = () =>
  page.evaluate(() => {
    document.querySelector("main").scrollTo(0, 0);
    return document.querySelectorAll(".table > .card")[1].getBoundingClientRect().top;
  });

/** Who is out, first out first. */
async function out() {
  const { players, eliminations } = await load();
  const { knocked_out } = eliminations.find((event) => event.stage === "Running");
  return knocked_out.map((id) => players.find((player) => player.id === id).name);
}

/**
 * Runs in the page: gives it each height from 300 to 420, as far as the clock can
 * tell, with the clock both too small and too large before. Tells at which ones
 * its size keeps `changing`, and the `misfits`: where it doesn't fill the room
 * there is, takes more, or depends on the size before. Leaves `setHeight`.
 */
async function sweepHeights() {
  const clock = document.querySelector(".clock");
  const time = clock.querySelector("span");
  const frames = async (count) => {
    for (let i = 0; i < count; i++) await new Promise(requestAnimationFrame);
  };
  window.setHeight = (height, from) => {
    Object.defineProperty(window, "innerHeight", { configurable: true, value: height });
    clock.style.fontSize = `${from}px`;
    window.dispatchEvent(new Event("resize"));
  };
  const changing = [];
  const misfits = [];
  for (let height = 300; height <= 420; height++) {
    const sizes = [];
    for (const from of [20, 200]) {
      window.setHeight(height, from);
      await frames(6);
      const seen = new Set();
      for (let i = 0; i < 6; i++) {
        seen.add(clock.style.fontSize);
        await frames(1);
      }
      if (seen.size > 1 && !changing.includes(height)) changing.push(height);
      sizes.push(clock.style.fontSize);
    }
    const range = document.createRange();
    range.selectNodeContents(time);
    const wide = range.getBoundingClientRect().width / clock.clientWidth;
    const high = clock.getBoundingClientRect().height / (height * 0.3);
    const fills = Math.max(wide, high);
    if (sizes[0] !== sizes[1] || fills > 1.005 || fills < 0.97) {
      misfits.push({ height, sizes, wide, high });
    }
  }
  return { changing, misfits };
}

/** Resolves in the page's first frame that shows this. */
const once = (test, arg) => page.waitForFunction(test, arg, { polling: "raf" });
const levelShown = (number) =>
  once(
    (start) => document.querySelector("main [role=status].unseen").innerText.startsWith(start),
    `Level ${number},`,
  );

/**
 * Makes an event without the screens, and gives its ID. `out` are knocked out,
 * first out first.
 */
async function makeEvent({
  name = "Christmas",
  day = "06-05",
  players = SIX,
  bank = "Ana",
  minutes = 15,
  count = 4,
  blinds = levels(count, minutes),
  split = [50, 30, 20],
  paid = players,
  started = true,
  out = [],
  closed = false,
} = {}) {
  const known = (await load()).players;
  const id = (name) => known.find((player) => player.name === name).id;
  const event = randomUUID();
  const setup = {
    date: `${YEAR}-${day}`,
    name,
    bank: id(bank),
    players: players.map(id),
    buy_in: TEN,
    starting_chips: 5_000,
    levels: blinds,
    split,
  };
  await send({ CreateElimination: { id: event, setup } });
  for (const name of paid) await send({ SetBuyInPaid: { event, player: id(name), paid: true } });
  if (started) await send({ StartElimination: { event } });
  for (const name of out) await send({ KnockOut: { event, player: id(name) } });
  if (closed) await send({ CloseElimination: { event } });
  return event;
}

/** Shows what was made without the screens, from the list of games. */
async function openEvent(name = "Christmas") {
  await page.goto(HOME);
  await heading("Games");
  await link(new RegExp(`^${name}`)).click();
}

async function newEvent() {
  await button("New game").click();
  await inSheet("Elimination tourney").click();
  await heading("New elimination tourney");
}

/** The height of the bar at the bottom of the phone, in its pixels. */
async function gestureBar() {
  const windows = (await device.shell("dumpsys window displays")).toString();
  const [, top, bottom] = /type=navigationBars.*?frame=\[\d+,(\d+)\]\[\d+,(\d+)\]/.exec(windows);
  return bottom - top;
}

/** Every case starts on Games, with six players and nothing else. */
const cases = {
  async christmas() {
    await newEvent();
    await field("Name").fill("Christmas");
    await field("Bank").selectOption({ label: "Ana" });
    for (const name of SIX) await box(name).check();
    assert.equal(await field("Buy-in").inputValue(), "10,000");
    assert.equal(await field("Starting chips").inputValue(), "5000");
    await button("Blind levels 8 levels, 15 minutes each").click();
    await field("Minutes for every level").fill("1");
    await button("Blind levels 8 levels, 1 minute each").waitFor();
    await button("Create tourney").click();
    await heading("Christmas");

    const start = button("Start tourney");
    await see("$60,000");
    await see("Tick everyone's buy-in as paid before starting.");
    await missing("1st");
    for (const [i, name] of SIX.entries()) {
      assert.ok(await start.isDisabled(), name);
      await box(new RegExp(`^${name}`)).click();
      await see(`$10,000 each, ${i + 1} of 6 paid`);
    }
    await start.click();
    await see("Ana is the bank. Pot $60,000");
    await see("Level 1");
    await see("Blinds 25 / 50");
    await see("Next 50 / 100");
    await see("6 of 6 still in");
    await between(55, 60);

    // Closed for longer than the first level.
    await page.waitForTimeout(500);
    await disconnectAndStop();
    await new Promise((resolve) => setTimeout(resolve, 70_000));
    ({ device, page } = await openApp({ fresh: false }));
    await link(/^Christmas/).click();
    await see("Level 2");
    await see("Blinds 50 / 100");
    await between(15, 50);

    await button("Pause timer").click();
    await see("Paused");
    const stopped = await clock();
    await page.waitForTimeout(2_500);
    assert.equal(await clock(), stopped);

    await knockOut("Fede");
    await see("5 of 6 still in");
    await knockOut("Eli");
    await see("4 of 6 still in");
    await seeRows(1, [
      "Ana Knock out",
      "Beto Knock out",
      "Caro Knock out",
      "Dani Knock out",
      "Eli 5th Undo",
      "Fede 6th",
    ]);
    await button("Undo").click();
    await see("5 of 6 still in");
    for (const name of ORDER.slice(1)) await knockOut(name);

    await heading("Dani wins");
    assert.match(await path(), /^\/elimination\/[^/]+\/results$/);
    await see("$60,000 pot, split 50 / 30 / 20");
    await seeRows(0, ["1 Dani $30,000", "2 Ana $18,000", "3 Caro $12,000"]);
    await see("Earnings after the $10,000 buy-in");
    await seeRows(1, [
      "Dani +$20,000",
      "Ana +$8,000",
      "Caro +$2,000",
      "Beto, Eli, Fede −$10,000 each",
    ]);

    await button("Change split").click();
    await inSheet("Remove 3rd place").click();
    await sheet().getByText("Total 80%, but it must be 100%.").waitFor();
    await sheet().getByLabel("1st place, %").fill("70");
    await sheet().getByText("Total 100%").waitFor();
    await inSheet("Save").click();
    await noSheet();
    await see("$60,000 pot, split 70 / 30");
    await seeRows(0, ["1 Dani $42,000", "2 Ana $18,000"]);

    await button("Close tourney").click();
    await heading("Ana pays out");
    await see("$0 of $42,000 sent");
    await box(/^Dani/).click();
    await see("$42,000 of $42,000 sent");
    await see("Ana keeps");

    // It counts for everyone, but in no cash tourney.
    await send({ CreateCashTourney: { id: randomUUID(), name: "Summer" } });
    await page.goto(HOME);
    await link(/^Christmas.*elimination.*Dani won/s).waitFor();
    await goTo("Players");
    await link(/^1 Dani 1 game/).waitFor();
    await see("+$32,000");
    await goTo("Tourneys");
    await link(/^Christmas/).waitFor();
    await link(/^Summer/).click();
    await see("No games here yet");
  },

  async editBeforeStart() {
    await makeEvent({ paid: ["Ana", "Beto", "Caro"], started: false });
    await openEvent();
    await see("$10,000 each, 3 of 6 paid");
    await button("Edit").click();
    await heading("Edit tourney");
    assert.equal(await field("Name").inputValue(), "Christmas");
    // The players change, the ticks of those who stay don't.
    await field("Name").fill("New Year");
    await box("Fede").uncheck();
    await box("Ana").uncheck();
    await button("Save changes").click();
    await heading("New Year");
    await see("$10,000 each, 2 of 4 paid");
    await see("$40,000");

    // A new buy-in clears them, and says so first.
    await button("Edit").click();
    await missing("Saving a new buy-in clears the paid ticks.");
    await field("Buy-in").fill("20000");
    await see("Saving a new buy-in clears the paid ticks.");
    await button("Save changes").click();
    await see("$20,000 each, 0 of 4 paid");
    // Back goes to the list, not to the form.
    await page.goBack();
    await heading("Games");
  },

  async badSetup() {
    await newEvent();
    await button("Create tourney").click();
    await see("Choose who holds the money.");
    await field("Bank").selectOption({ label: "Ana" });
    await button("Create tourney").click();
    await page.getByRole("alert").getByText("Type a name of 1 to 30 characters.").waitFor();
    await field("Name").fill("Christmas");

    // The levels open if they are what needs fixing.
    const summary = page.getByRole("button", { name: /^Blind levels/ });
    await summary.click();
    await field("Level 8 big blind").fill("10");
    await page.getByRole("button", { name: "Blind levels Some levels need fixing" }).click();
    await button("Create tourney").click();
    await page.getByRole("alert").getByText("Check the blinds and starting chips.").waitFor();
    assert.equal(await field("Level 8 big blind").getAttribute("aria-invalid"), "true");
    await field("Level 8 big blind").fill("2000");
    await field("Level 2 minutes").fill("20");
    await button("Blind levels 8 levels, 15 to 20 minutes each").waitFor();

    // A new one goes on from the last.
    await button("Add a level").click();
    assert.equal(await field("Level 9 small blind").inputValue(), "1500");
    assert.equal(await field("Level 9 big blind").inputValue(), "3000");
    assert.equal(await field("Level 9 minutes").inputValue(), "15");
    await button("Remove level 1").click();
    assert.equal(await field("Level 1 small blind").inputValue(), "50");

    await field("Starting chips").fill("");
    await button("Create tourney").click();
    await until("starting chips marked", async () =>
      (await field("Starting chips").getAttribute("aria-invalid")) === "true");
    await field("Starting chips").fill("8000");
    // Someone new, without leaving the form.
    await button("New player").click();
    await sheet().getByLabel("Name").fill("Gabi");
    await inSheet("Add").click();
    await sheet().getByText("Gabi added", { exact: false }).waitFor();
    await inSheet("Close").click();
    assert.ok(await box("Gabi").isChecked());
    await button("Create tourney").click();
    await heading("Christmas");
    const { levels, starting_chips, entrants } = await event();
    assert.equal(levels.length, 8);
    assert.equal(starting_chips, 8_000);
    assert.equal(entrants.length, 1);
    await see("Add at least two players first.");
    assert.ok(await button("Start tourney").isDisabled());
  },

  async split() {
    await newEvent();
    await field("Name").fill("Christmas");
    await field("Bank").selectOption({ label: "Ana" });
    const shares = () =>
      page.getByLabel(/place, %$/).evaluateAll((all) => all.map((input) => input.value));
    // It follows the players.
    assert.deepEqual(await shares(), ["100"]);
    for (const name of ["Ana", "Beto", "Caro"]) await box(name).check();
    assert.deepEqual(await shares(), ["50", "30", "20"]);
    await box("Caro").uncheck();
    assert.deepEqual(await shares(), ["100"]);
    await box("Caro").check();
    // Until someone edits it.
    await field("2nd place, %").fill("25");
    await see("Total 95%, but it must be 100%.");
    await button("Create tourney").click();
    await page.getByRole("alert").getByText("Check the prizes.", { exact: false }).waitFor();
    assert.equal((await load()).eliminations.length, 0);
    await field("3rd place, %").fill("25");
    await see("Total 100%");
    await box("Caro").uncheck();
    assert.deepEqual(await shares(), ["50", "25", "25"]);
    await see("This pays 3 places, but only 2 people play.");

    // More players may still come, so it is saved, but can't start.
    await button("Create tourney").click();
    await heading("Christmas");
    for (const name of ["Ana", "Beto"]) await box(new RegExp(`^${name}`)).click();
    await see(
      "The split pays 3 places, but only 2 people play. Edit the tourney to add players or " +
        "remove places.",
    );
    assert.ok(await button("Start tourney").isDisabled());
    await button("Edit").click();
    assert.deepEqual(await shares(), ["50", "25", "25"]);
    await button("Remove 3rd place").click();
    await field("1st place, %").fill("75");
    await button("Save changes").click();
    await button("Start tourney").click();
    await see("Level 1");

    // While playing it can't pay more places than there are players.
    await button("Edit").click();
    await inSheet("Prize split").click();
    assert.ok(await inSheet("Add 3rd place").isDisabled());
    await sheet().getByLabel("1st place, %").fill("60");
    await inSheet("Save").click();
    await sheet().getByRole("alert").getByText("Check the prizes.", { exact: false }).waitFor();
    assert.deepEqual((await event()).split, [75, 25]);
    await sheet().getByLabel("2nd place, %").fill("40");
    await inSheet("Save").click();
    await noSheet();
    assert.deepEqual((await event()).split, [60, 40]);
  },

  async splitKeepsWhatWasChosen() {
    const shares = () =>
      page.getByLabel(/place, %$/).evaluateAll((all) => all.map((input) => input.value));
    const usual = button("Use 50 / 30 / 20");
    // Chosen on purpose, though it is also the usual one for two.
    await newEvent();
    await field("Name").fill("Christmas");
    await field("Bank").selectOption({ label: "Ana" });
    for (const name of ["Ana", "Beto"]) await box(name).check();
    await field("1st place, %").fill("90");
    await field("1st place, %").fill("100");
    await box("Caro").check();
    assert.deepEqual(await shares(), ["100"]);
    await box("Caro").uncheck();
    await button("Create tourney").click();
    await heading("Christmas");

    // A saved one never changes by itself.
    await button("Edit").click();
    await heading("Edit tourney");
    assert.equal(await usual.count(), 0);
    await box("Caro").check();
    assert.deepEqual(await shares(), ["100"]);
    await usual.waitFor();
    await box("Caro").uncheck();
    await usual.waitFor({ state: "detached" });
    await box("Caro").check();
    await button("Save changes").click();
    await see("$10,000 each, 0 of 3 paid");
    assert.deepEqual((await event()).split, [100]);

    await button("Edit").click();
    await heading("Edit tourney");
    assert.equal(await usual.count(), 0, "as many players as were saved");
    await box("Dani").check();
    // One tap takes it, and a second one presses nothing else.
    await usual.scrollIntoViewIfNeeded();
    await doubleTap(page, usual);
    await usual.waitFor({ state: "detached" });
    assert.deepEqual(await shares(), ["50", "30", "20"]);
    // Back to as many as were saved, with a split that isn't the saved one.
    for (const name of ["Beto", "Caro", "Dani"]) await box(name).uncheck();
    await button("Use 100").waitFor();
    await box("Beto").check();
    await box("Caro").check();
    assert.equal(await button("Use 100").count(), 0, "the usual one again");
    await button("Remove 3rd place").click();
    await usual.waitFor();
    await button("Remove 2nd place").click();
    await field("1st place, %").fill("100");
    await usual.waitFor({ state: "detached" });
    await box("Dani").check();
    await usual.click();
    await button("Save changes").click();
    await see("$10,000 each, 0 of 4 paid");
    assert.deepEqual((await event()).split, [50, 30, 20]);

    // The reviewer's way there.
    await button("Edit").click();
    await heading("Edit tourney");
    for (const name of ["Caro", "Dani"]) await box(name).uncheck();
    await button("Use 100").click();
    await button("Save changes").click();
    await see("$10,000 each, 0 of 2 paid");
    await button("Edit").click();
    await heading("Edit tourney");
    for (const name of ["Caro", "Dani"]) await box(name).check();
    await usual.click();
    for (const name of ["Caro", "Dani"]) await box(name).uncheck();
    await see("This pays 3 places, but only 2 people play.");
    await button("Use 100").click();
    assert.deepEqual(await shares(), ["100"]);
  },

  async doubleTapOnKnockOut() {
    await makeEvent({ started: false });
    await openEvent();
    // "Pause timer" takes the place of "Start tourney".
    await doubleTap(page, button("Start tourney"));
    await see("6 of 6 still in");
    await settle();
    await button("Pause timer").waitFor();
    // The next player moves up under the finger.
    await doubleTap(page, button("Knock out Ana"));
    await see("5 of 6 still in");
    await settle();
    assert.deepEqual(await out(), ["Ana"]);
    // Slower than the app's usual guard, but still before anyone could look.
    await doubleTap(page, button("Knock out Beto"), { gap: 420 });
    await see("4 of 6 still in");
    await settle();
    assert.deepEqual(await out(), ["Ana", "Beto"]);
    // Undo moves up too, to the one out before.
    await doubleTap(page, button("Undo"), { gap: 420 });
    await see("5 of 6 still in");
    await settle();
    assert.deepEqual(await out(), ["Ana"]);
    // A slow save doesn't change that.
    await changeSaves(page, { delay: 600 });
    await doubleTap(page, button("Knock out Caro"), { gap: 300 });
    await see("4 of 6 still in");
    await page.waitForTimeout(1_000);
    assert.deepEqual(await out(), ["Ana", "Caro"]);
    // On purpose, one after the other.
    await changeSaves(page, {});
    await doubleTap(page, button("Knock out Beto"), { gap: 900 });
    await until("two more", async () => (await out()).length === 4);
  },

  // Only at level 7 do the default blinds need a second line at this width.
  async tapAsTheLevelChanges() {
    const event = await makeEvent({ blinds: DEFAULT_LEVELS });
    await onPhone({ width: 360 }, async () => {
      // Its edge nearest to the one the list would move under the finger.
      for (const [level, edge] of [[6, 0.05], [7, 0.95]]) {
        await send({ SetLevel: { event, level: level - 1 } });
        await openEvent();
        await see(`Level ${level}`);
        await settle();
        await moveClock(((await clock()) - 2) * 1_000);
        const beto = await spot(button("Knock out Beto"), edge);
        await levelShown(level + 1);
        await page.mouse.click(...beto);
        await settle();
        assert.deepEqual(await out(), [], `from level ${level}: too soon to have looked`);
        await page.waitForTimeout(200);
        await page.mouse.click(...beto);
        await see("5 of 6 still in");
        assert.deepEqual(await out(), ["Beto"], `from level ${level}: the list has not moved`);
        await button("Undo").click();
        await see("6 of 6 still in");
      }
    });
  },

  async listKeepsStill() {
    const more = ["Gabi", "Hugo", "Ines", "Juan", "Kike", "Lola"];
    for (const name of more) await send({ AddPlayer: { id: randomUUID(), name } });
    const LARGE = withBlinds([5, 1_000, 250_000, 1_000_000, 100_000_000, 2_000_000_000]);
    for (let [phone, blinds] of [
      [{ width: 360 }, DEFAULT_LEVELS],
      [{ width: 411 }, DEFAULT_LEVELS],
      [{ width: 360 }, LARGE],
      [{ width: 411, text: 1.3 }, DEFAULT_LEVELS],
      [{ width: 360, text: 1.3 }, LARGE],
      [{ width: 360, text: 2 }, LARGE],
    ]) {
      // The first level goes from three digits of minutes to two.
      blinds = blinds.map((level, at) => (at === 0 ? { ...level, minutes: 101 } : level));
      const event = await makeEvent({ players: [...SIX, ...more], blinds });
      await onPhone(phone, async () => {
        await openEvent();
        await see("Level 1");
        await settle();
        const tops = { opened: await listTop() };
        await moveClock(5 * MINUTE);
        await until("two digits", async () => (await clock()) < 6_000);
        tops["two digits"] = await listTop();
        for (let level = 2; level <= blinds.length; level++) {
          await moveClock((101 + 15 * (level - 2) + 1) * MINUTE);
          await levelShown(level);
          tops[`level ${level}`] = await listTop();
        }
        await moveClock(1_000 * MINUTE);
        await until("time is up", async () => (await clock()) === 0);
        tops["time is up"] = await listTop();
        await button("Pause timer").click();
        await see("Paused");
        tops.paused = await listTop();
        for (const name of ["Ana", "Beto", "Caro"]) await knockOut(name);
        await see("9 of 12 still in");
        tops["one digit still in"] = await listTop();
        const still = Object.fromEntries(Object.keys(tops).map((when) => [when, tops.opened]));
        assert.deepEqual(tops, still, JSON.stringify(phone));
      });
      await send({ DeleteElimination: { event } });
    }
  },

  // On its side the page's height limits the clock. Whether its size settles once
  // depended on the exact height and text size, so this goes over many.
  async clockSettles() {
    const event = await makeEvent();
    const found = {};
    for (const text of [0.85, 1.15, 1.3, 1.5]) {
      await onPhone({ onItsSide: true, text }, async () => {
        await openEvent();
        await see("Level 1");
        const real = await page.evaluate(() => innerHeight);
        const problems = await page.evaluate(sweepHeights);
        // At a height that went wrong, if there is one, or at the phone's own.
        const height = problems.changing[0] ?? real;
        await page.evaluate((height) => setHeight(height, 20), height);
        await settle();
        const works = async (press, shown) => {
          await page.mouse.click(...(await spot(press)));
          const seen = page.getByText(shown, { exact: true }).first();
          return seen.waitFor({ timeout: 2_000 }).then(() => true, () => false);
        };
        const pauses = await works(button("Pause timer"), "Paused");
        // The players' buttons take longer.
        await page.waitForTimeout(600);
        const knocksOut = await works(button("Knock out Ana"), "5 of 6 still in");
        found[text] = { ...problems, pauses, knocksOut };
      });
      await send({ SetLevel: { event, level: 0 } });
      if ((await out()).length) await send({ UndoKnockOut: { event } });
      const { timer } = (await load()).eliminations[0];
      if (timer.running_since === null) await send({ ResumeTimer: { event } });
    }
    const fine = { changing: [], misfits: [], pauses: true, knocksOut: true };
    const expected = Object.fromEntries(Object.keys(found).map((text) => [text, fine]));
    assert.deepEqual(found, expected);
  },

  // Only the height changes, as when the keyboard opens or the app shares the
  // screen. The clock follows, and presses wait until that has been seen.
  async clockFollowsTheHeight() {
    await makeEvent();
    await onPhone({ onItsSide: true }, async () => {
      await openEvent();
      await see("Level 1");
      await settle();
      const size = () =>
        page.evaluate(() => document.querySelector(".clock").getBoundingClientRect().height);
      const before = await size();
      const ana = await spot(button("Knock out Ana"));
      await page.evaluate(() => {
        const height = Math.round(innerHeight * 0.7);
        Object.defineProperty(window, "innerHeight", { configurable: true, value: height });
        window.dispatchEvent(new Event("resize"));
      });
      await page.mouse.click(...ana);
      await settle();
      const share = (await size()) / before;
      assert.ok(share > 0.65 && share < 0.75, `the clock has ${share} of its height`);
      assert.deepEqual(await out(), [], "too soon to have looked");
      await page.waitForTimeout(200);
      await page.mouse.click(...ana);
      await see("5 of 6 still in");
    });
  },

  // What else can move the list: a tick of another event that fails late, and
  // a failed save whose reason is shorter than the one before.
  async tapAsMessagesComeAndGo() {
    const more = ["Gabi", "Hugo", "Ines", "Juan", "Kike", "Lola"];
    for (const name of more) await send({ AddPlayer: { id: randomUUID(), name } });
    await makeEvent({ name: "Easter", started: false });
    await makeEvent({ players: [...SIX, ...more] });
    await openEvent("Easter");
    await changeSaves(page, { delay: 4_000, error: FULL, failures: 1 });
    await box(/^Beto/).click();
    await page.goBack();
    await link(/^Christmas/).click();
    await see("Level 1");
    await settle();
    const caro = await spot(button("Knock out Caro"));
    assert.equal(await notice().count(), 0, "not failed yet");
    await once(() => document.querySelector(".notice"));
    await page.mouse.click(...caro);
    await settle();
    assert.deepEqual(await out(), []);
    await button("Dismiss message").click();
    await settle();

    await changeSaves(page, { error: { Storage: "damaged" }, failures: 1 });
    await knockOut("Ana");
    await page.getByRole("alert").getByText("Ask for help", { exact: false }).waitFor();
    await page.evaluate(() => document.querySelector("main").scrollTo(0, 1e6));
    await settle();
    await changeSaves(page, { delay: 500, error: { Rule: "NotFound" }, failures: 1 });
    const [juan, pause] = [await spot(button("Knock out Juan")), await spot(button("Pause timer"))];
    await page.mouse.click(...pause);
    await once(() => document.querySelector(".note").innerText.startsWith("This is no longer here"));
    await page.mouse.click(...juan);
    await page.waitForTimeout(2_000);
    assert.deepEqual(await out(), []);
  },

  async levels() {
    await makeEvent({ count: 3 });
    await openEvent();
    await see("Level 1");
    await listen();
    const back = button("Level back");
    const forward = button("Level forward");
    assert.ok(await back.isDisabled());
    await moveClock(5 * MINUTE);
    await until("ten minutes left", async () => (await clock()) <= 600);
    await moveClock(0);
    await forward.click();
    await see("Level 2");
    await between(895, 900);
    await see("Next 75 / 150");
    // One tap, one level.
    await doubleTap(page, back);
    await see("Level 1");
    await doubleTap(page, forward);
    await settle();
    await see("Level 2");

    // Paused it stays paused, also when tapped twice: "Resume timer" takes the
    // place of the button.
    await doubleTap(page, button("Pause timer"));
    await settle();
    await button("Resume timer").waitFor();
    await see("Paused");
    await forward.click();
    await see("Level 3");
    await see("Last level");
    assert.ok(await forward.isDisabled());
    assert.equal(await clock(), 900);
    await page.waitForTimeout(1_200);
    assert.equal(await clock(), 900);
    await button("Resume timer").click();
    await missing("Paused");
    assert.equal(await tones(), 0, "no sound for a level moved by hand");
    await moveClock(20 * MINUTE);
    await until("time is up", async () => (await clock()) === 0);
    await see("Last level");
    await see("Level 3");
  },

  async sound() {
    await makeEvent({ count: 8, minutes: 10 });
    await openEvent();
    await see("Level 1");
    await listen();
    const level = () => page.locator("main [role=status].unseen").innerText();
    const announced = await level();
    await page.waitForTimeout(1_500);
    assert.equal(await level(), announced, "not every second");
    await moveClock(10 * MINUTE);
    await see("Level 2");
    assert.equal(await level(), "Level 2, blinds 50 / 100");
    await page.waitForTimeout(1_000);
    assert.deepEqual(await page.evaluate(() => window.tones), ["running"]);
    const loudest = await page.evaluate(() => window.loudest);
    assert.ok(loudest > 0.3, `heard ${loudest}`);
    // Several at once.
    await moveClock(40 * MINUTE);
    await see("Level 5");
    await page.waitForTimeout(1_000);
    assert.equal(await tones(), 2);

    // Away: nothing until it is back, then once and at once.
    await setHidden(true);
    await moveClock(60 * MINUTE);
    await page.waitForTimeout(1_500);
    assert.equal(await tones(), 2);
    await setHidden(false);
    await see("Level 7");
    await page.waitForTimeout(500);
    assert.equal(await tones(), 3);

    // Not on opening, even if levels passed.
    await page.goBack();
    await heading("Games");
    await moveClock(70 * MINUTE);
    await link(/^Christmas/).click();
    await see("Level 8");
    await page.waitForTimeout(1_000);
    assert.equal(await tones(), 3);
  },

  async screenStaysOn() {
    // What the page asks for.
    await makeEvent({ out: ["Fede", "Eli", "Beto"] });
    await page.goto(HOME);
    await heading("Games");
    await page.evaluate(() => {
      const real = window.AndroidScreen;
      const keepOn = (on) => {
        window.keptOn = on;
        real.keepOn(on);
      };
      window.AndroidScreen = { keepOn };
    });
    const asks = (expected, when) =>
      until(when, async () => (await page.evaluate(() => window.keptOn)) === expected);
    await link(/^Christmas/).click();
    await asks(true, "opened");
    await button("Pause timer").click();
    await asks(false, "paused");
    await button("Resume timer").click();
    await asks(true, "resumed");
    await setHidden(true);
    await asks(false, "in the background");
    await page.evaluate(() => history.back());
    await heading("Games");
    await setHidden(false);
    await page.waitForTimeout(500);
    await asks(false, "back in front on another screen");
    await page.goForward();
    await asks(true, "on this one again");
    await knockOut("Caro");
    await knockOut("Ana");
    await heading("Dani wins");
    await asks(false, "finished");

    // What Android gets, without a page connected.
    await send({ UndoKnockOut: { event: (await event()).id } });
    await send({ ResumeTimer: { event: (await event()).id } });
    await openEvent();
    await see("Level 1");
    const { x, y, width, height } = await button("Pause timer").boundingBox();
    const scale = await page.evaluate(() => devicePixelRatio);
    const [, screenHeight] = (await device.shell("wm size")).toString().match(/x(\d+)\s*$/);
    const below = await gestureBar();
    const pageHeight = await page.evaluate(() => innerHeight * devicePixelRatio);
    const top = screenHeight - below - pageHeight;
    const pauseButton = {
      x: Math.round((x + width / 2) * scale),
      y: Math.round((y + height / 2) * scale + top),
    };
    // The page starts over with the screen kept on, and its last screen never
    // ended.
    await page.goto(HOME);
    await heading("Games");
    await settle();
    await closeApp({ device, page });
    let press;
    ({ device, press } = await connect());
    const isOn = async (expected, when) => {
      // Long enough for the change, and for the guard against double taps.
      await new Promise((resolve) => setTimeout(resolve, 1_500));
      assert.equal(await keepsScreenOn(device), expected, when);
    };
    await isOn(false, "started over");
    await disconnect(device);
    ({ device, page } = await openApp({ fresh: false }));
    await link(/^Christmas/).click();
    await see("Level 1");
    await closeApp({ device, page });
    ({ device, press } = await connect());
    await isOn(true, "running");
    await press.at(pauseButton);
    await isOn(false, "paused");
    await press.at(pauseButton);
    await isOn(true, "resumed");
    await press.home();
    await isOn(false, "in the background");
    await press.app();
    await isOn(true, "in front");
    await press.back();
    await isOn(false, "left");
    await disconnect(device);
    ({ device, page } = await openApp({ fresh: false }));
  },

  async undoFromResults() {
    await makeEvent({ out: ORDER });
    await openEvent();
    await heading("Dani wins");
    await button("Undo last knockout").click();
    await see("2 of 6 still in");
    assert.match(await path(), /^\/elimination\/[^/]+$/);
    await see("Paused");
    await button("Resume timer").click();
    await missing("Paused");
    await knockOut("Dani");
    await heading("Ana wins");
    await seeRows(0, ["1 Ana $30,000", "2 Dani $18,000", "3 Caro $12,000"]);
    // However often they swap places, Back leads to the list.
    await page.goBack();
    await heading("Games");
    await link(/^Christmas.*Ana won, not closed yet/s).waitFor();
  },

  async closeAndReopen() {
    await makeEvent({ out: ORDER });
    await openEvent();
    await button("Close tourney").click();
    await box(/^Ana/).waitFor({ state: "detached" });
    await box(/^Caro/).click();
    await see("$12,000 of $42,000 sent");
    await see("Ana keeps");

    // Name and date can still change.
    await button("Edit").click();
    assert.equal(await inSheet("Prize split").count(), 0);
    await inSheet("Name and date").click();
    await sheet().getByLabel("Name").fill("New Year");
    await sheet().getByLabel("Date").fill(`${YEAR}-01-01`);
    await inSheet("Save").click();
    await noSheet();
    await see("New Year, 1 Jan");

    await button("Reopen tourney").click();
    await inSheet("Reopen tourney").click();
    await button("Close tourney").waitFor();
    await missing("Ana pays out");
    // Dani's prize changes and Caro's doesn't, so only that tick stays.
    await button("Change split").click();
    await sheet().getByLabel("1st place, %").fill("40");
    await sheet().getByLabel("2nd place, %").fill("40");
    await inSheet("Save").click();
    await noSheet();
    await button("Close tourney").click();
    await see("$12,000 of $36,000 sent");
    assert.ok(await box(/^Caro/).isChecked());

    // Dani got the $24,000, and then the split is put back.
    await box(/^Dani/).click();
    await see("$36,000 of $36,000 sent");
    await button("Reopen tourney").click();
    await sheet().getByText("remembers the prizes you marked as sent").waitFor();
    await inSheet("Reopen tourney").click();
    await button("Change split").click();
    await sheet().getByLabel("1st place, %").fill("50");
    await sheet().getByLabel("2nd place, %").fill("40");
    await sheet().getByLabel("3rd place, %").fill("10");
    await inSheet("Save").click();
    await noSheet();
    await button("Close tourney").click();
    await see("$24,000 sent before. Send $6,000 more.");
    await see("$12,000 sent before. Ask for $6,000 back.");
    await see("$36,000 marked as sent. The payouts are $36,000 in all. Still to send: $6,000. To get back: $6,000.");
    for (const name of [/^Dani/, /^Caro/]) {
      assert.ok(!(await box(name).isChecked()));
      await box(name).click();
      await box(name).and(page.locator(":checked")).waitFor();
    }
    await see("$36,000 of $36,000 sent");
    assert.equal(await page.getByText(/Send .* more|Ask for .* back/).count(), 0, "all is settled");
    // That less counts as sent now is no secret.
    await see("$12,000 was sent before, and part of it came back.");

    // Without a third prize, what Caro got has to come back.
    await button("Reopen tourney").click();
    await inSheet("Reopen tourney").click();
    await button("Change split").click();
    await sheet().getByLabel("2nd place, %").fill("50");
    await inSheet("Remove 3rd place").click();
    await inSheet("Save").click();
    await noSheet();
    await button("Close tourney").click();
    const owes = "$12,000 was sent before, and part of it came back. Now $6,000 counts as sent. Ask for $6,000 back.";
    await see(owes);
    await box(/^Caro/).click();
    await see("$30,000 of $30,000 sent");
    await see("$12,000 was sent before and came back.");
    assert.ok(await box(/^Caro/).isChecked(), "it can still be unticked");
    await box(/^Caro/).click();
    await see(owes);

    // Undoing what is no longer ticked is a button of its own, and asks first.
    await button("Undo: money came back").click();
    await heading("Undo that Caro's money came back?");
    await sheet().getByText("Then $12,000 counts as sent to Caro, as before.").waitFor();
    await inSheet("Cancel").click();
    await noSheet();
    const marks = async () =>
      (await load()).eliminations[0].entrants.map((entrant) => entrant.prize_sent.length);
    assert.equal(Math.max(...(await marks())), 2);
    await doubleTap(page, button("Undo: money came back"));
    await page.waitForTimeout(600);
    assert.equal(Math.max(...(await marks())), 2, "a double tap only asks");
    await inSheet("Undo").click();
    await noSheet();
    await see("$12,000 sent before. Ask for $12,000 back.");

    await button("Edit").click();
    await inSheet("Delete tourney").click();
    await sheet().getByRole("heading", { name: "Delete New Year?" }).waitFor();
    await inSheet("Delete tourney").click();
    await heading("Games");
    assert.equal((await load()).eliminations.length, 0);
  },

  async bankThatDoesNotPlay() {
    await makeEvent({ players: SIX.slice(1), out: ["Fede", "Eli", "Beto", "Caro"] });
    await openEvent();
    await heading("Dani wins");
    await see("$50,000 pot, split 50 / 30 / 20");
    await button("Close tourney").click();
    await heading("Ana pays out");
    await see("$0 of $50,000 sent");
    await missing("Ana keeps");
    for (const name of ["Dani", "Caro", "Beto"]) await box(new RegExp(`^${name}`)).click();
    await see("$50,000 of $50,000 sent");
  },

  async slowAndFailedTicks() {
    await makeEvent({ paid: [], started: false });
    await openEvent();
    // Quick ones are all saved, and starting waits for them.
    await changeSaves(page, { delay: 500 });
    await settle();
    await page.evaluate(() => {
      for (const box of document.querySelectorAll("main input")) box.click();
    });
    await see("$10,000 each, 6 of 6 paid");
    await changeSaves(page, { error: FULL, failures: 1 });
    await box(/^Beto/).click();
    await notice().getByText("Beto's buy-in couldn't be unmarked as paid").waitFor();
    await notice().getByText("Christmas, 5 Jun").waitFor();
    await box(/^Beto/).click();
    await see("$10,000 each, 5 of 6 paid");
    await notice().waitFor({ state: "detached" });
    await box(/^Beto/).click();
    await see("$10,000 each, 6 of 6 paid");

    // Starting right after an untick that fails doesn't start it.
    await changeSaves(page, { delay: 1_200, error: FULL, failures: 1 });
    await box(/^Beto/).click();
    await button("Start tourney").click();
    await notice().getByText("Beto's buy-in couldn't be unmarked as paid").waitFor();
    await see("This wasn't done, because the change before it couldn't be saved. Try again.");
    assert.equal((await event()).stage, "Setup");
    await button("Dismiss message").click();

    await page.goto(HOME);
    await makeEvent({ name: "Easter", out: ORDER, closed: true });
    await openEvent("Easter");
    await changeSaves(page, { delay: 300, error: FULL, failures: 1 });
    await settle();
    await page.evaluate(() => {
      for (const box of document.querySelectorAll("main input")) box.click();
    });
    await notice().getByText("Dani's prize couldn't be marked as sent").waitFor();
    await notice().getByText("Easter, 5 Jun").waitFor();
    await see("$12,000 of $42,000 sent");
    await box(/^Dani/).click();
    await see("$42,000 of $42,000 sent");
    await notice().waitFor({ state: "detached" });
  },

  async failedKnockOut() {
    await makeEvent();
    await openEvent();
    await changeSaves(page, { error: FULL, failures: 1 });
    await knockOut("Fede");
    await page.getByRole("alert").getByText("The phone is full", { exact: false }).waitFor();
    await see("6 of 6 still in");
    await knockOut("Fede");
    await see("5 of 6 still in");
    // Leaving before the last knockout is saved doesn't bring anyone back.
    for (const name of ["Eli", "Beto", "Caro"]) await knockOut(name);
    await changeSaves(page, { delay: 1_500 });
    await knockOut("Ana");
    await page.goBack();
    await heading("Games");
    await page.waitForTimeout(2_000);
    assert.equal(await path(), "/games");
    await link(/^Christmas.*Dani won, not closed yet/s).waitFor();
  },

  async lists() {
    await makeEvent({ name: "Winter cup", day: "01-05", out: ORDER, closed: true });
    await makeEvent({ name: "Autumn cup", day: "09-05", out: ["Fede"] });
    await makeEvent({ name: "Spring cup", day: "04-05", started: false });
    const { players, settings } = await load();
    for (const [name, day] of [["Friday", "06-05"], ["Monday", "10-05"]]) {
      await send({
        CreateCashGame: {
          id: randomUUID(),
          date: `${YEAR}-${day}`,
          name,
          bank: players[0].id,
          tourney: null,
          chip_set: settings.chip_set,
          usual_buy_in: TEN,
          players: [],
        },
      });
    }
    await send({ CreateCashTourney: { id: randomUUID(), name: "Summer" } });
    await page.goto(HOME);
    await heading("Games");
    const cards = async () => {
      const texts = await page.locator("main .card").allInnerTexts();
      return texts.map((text) => text.replace(/\s+/g, " ").trim());
    };
    await until("five cards", async () => (await cards()).length === 5);
    assert.deepEqual(await cards(), [
      "Monday 0 players, open $0",
      "Autumn cup Elimination, 5 of 6 still in $60,000",
      "Friday 0 players, open $0",
      "Spring cup Elimination, not started $60,000",
      "Winter cup 5 Jan, elimination Dani won",
    ]);
    await goTo("Tourneys");
    await heading("Cash tourneys");
    await heading("Elimination tourneys");
    await until("four cards", async () => (await cards()).length === 4);
    assert.deepEqual(await cards(), [
      "Summer 0 games No results yet",
      "Autumn cup 5 Sep, 5 of 6 still in $60,000",
      "Spring cup 5 Apr, not started $60,000",
      "Winter cup 5 Jan Dani won",
    ]);
    await button("New tourney").click();
    await inSheet("Elimination tourney").click();
    await heading("New elimination tourney");
    await page.goBack();
    await heading("Tourneys");

    // The history of a player leads there.
    await goTo("Players");
    await link(/^1 Dani/).click();
    await link(/^Winter cup/).click();
    await heading("Dani wins");
    await page.goBack();
    await heading("Dani");
  },

  async deleted() {
    const id = await makeEvent({ paid: [], started: false });
    await openEvent();
    await button("Delete tourney").click();
    await inSheet("Cancel").click();
    await noSheet();
    await button("Delete tourney").click();
    await inSheet("Delete tourney").click();
    await heading("Games");
    for (const path of [`/elimination/${id}`, `/elimination/${id}/results`, `/elimination/${id}/edit`]) {
      await settle();
      await page.evaluate((path) => {
        const away = document.createElement("a");
        away.href = path;
        document.body.append(away);
        away.click();
        away.remove();
      }, path);
      await see("This tourney isn't here");
      await button("Go to Games").click();
      await heading("Games");
    }
    // While it runs, from its own sheet.
    await makeEvent();
    await openEvent();
    await button("Edit").click();
    await inSheet("Delete tourney").click();
    await inSheet("Delete tourney").click();
    await heading("Games");
    assert.equal((await load()).eliminations.length, 0);
  },
};

/** Kills the app while it is in use. */
async function disconnectAndStop() {
  await forceStop(device);
  await disconnect(device);
}

const chosen = process.argv.slice(2);
try {
  for (const name of chosen.length ? chosen : Object.keys(cases)) {
    const { players, cash_games, cash_tourneys, eliminations } = await load();
    for (const { id } of cash_games) await send({ DeleteCashGame: { game: id } });
    for (const { id } of cash_tourneys) await send({ DeleteCashTourney: { id } });
    for (const { id } of eliminations) await send({ DeleteElimination: { event: id } });
    for (const { id } of players) await send({ DeletePlayer: { id } });
    for (const name of SIX) await send({ AddPlayer: { id: randomUUID(), name } });
    await page.goto(HOME);
    await heading("Games");
    await cases[name]();
    console.log(`elimination: ${name} passed`);
  }
  await closeApp({ device, page });
  console.log("elimination: passed");
} catch (error) {
  // First, since disconnecting can hang.
  console.error(error);
  process.exitCode = 1;
  await disconnect(device);
}
