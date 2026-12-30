// Cash games: a whole night through the screens, then what can go wrong at the
// table. Give the names of cases to run only those.
import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";

import {
  changeSaves,
  closeApp,
  disconnect,
  doubleTap,
  forceStop,
  keyboardIsOpen,
  openApp,
} from "./device.mjs";

const HOME = "http://tauri.localhost/";
const SLOW = 1_000;
/** Presses are ignored for a moment after something opens or closes. */
const SETTLE = 400;
/** Dates of this year are shown without it. */
const YEAR = new Date().getFullYear();
let { device, page } = await openApp({ fresh: true });

const sheet = () => page.getByRole("dialog");
const button = (name) => page.getByRole("button", { name, exact: true });
const inSheet = (name) => sheet().getByRole("button", { name, exact: true });
const link = (name) => page.getByRole("link", { name });
const heading = (name) => page.getByRole("heading", { name, exact: true }).waitFor();
const see = (text, exact = true) => page.getByText(text, { exact }).first().waitFor();
const noSheet = () => sheet().waitFor({ state: "detached" });
const amount = () => sheet().getByLabel("Money received");
const chips = (color) => page.getByLabel(`${color} chips`);
const field = (label) => page.getByLabel(label, { exact: true });
const money = (cents) => `$${(cents / 100).toLocaleString("en-US")}`;

const load = () =>
  page.evaluate(() => (window.realInvoke ?? window.__TAURI__.core.invoke)("load"));

const send = (action) =>
  page.evaluate(
    (action) => (window.realInvoke ?? window.__TAURI__.core.invoke)("apply", { action }),
    action,
  );

async function game() {
  return (await load()).cash_games[0];
}

/** What each player has put in, in cents, by name. */
async function buyIns() {
  const { players, cash_games } = await load();
  const name = (id) => players.find((player) => player.id === id).name;
  return Object.fromEntries(
    cash_games[0].seats.map((seat) => [name(seat.player), seat.buy_ins.map((b) => b.amount)]),
  );
}

async function restart() {
  await forceStop(device);
  await disconnect(device);
  ({ device, page } = await openApp({ fresh: false }));
}

/** Records `typed`, or the usual amount, for a player on the game screen. */
async function addMoney(name, typed, shown = "$10,000") {
  await button(`Add money for ${name}`).click();
  if (typed) await amount().fill(typed);
  await inSheet(`Add ${shown}`).click();
  await noSheet();
}

/** Counts one player from the overview, which comes back. */
async function count(name, counts) {
  await link(new RegExp(`^${name}`)).click();
  await heading(`${name}'s chips`);
  for (const [color, number] of Object.entries(counts)) await chips(color).fill(String(number));
  await button("Save count").click();
  await heading("Count the chips");
}

/** A game made without the screens, open on its own screen. */
async function startGame({ name = "Friday night", bank = "Ana", seats, counts = {} }) {
  const { players, settings } = await load();
  const id = (name) => players.find((player) => player.name === name).id;
  const game = randomUUID();
  await send({
    CreateCashGame: {
      id: game,
      date: `${YEAR}-12-25`,
      name,
      bank: id(bank),
      tourney: null,
      chip_set: settings.chip_set,
      usual_buy_in: settings.usual_buy_in,
      players: Object.keys(seats).map(id),
    },
  });
  for (const [name, amounts] of Object.entries(seats)) {
    for (const amount of amounts) {
      await send({ AddBuyIn: { game, player: id(name), buy_in: randomUUID(), amount } });
    }
  }
  for (const [name, count] of Object.entries(counts)) {
    await send({ SetCount: { game, player: id(name), counts: count } });
  }
  await page.goto(HOME);
  await link(new RegExp(name)).click();
  await heading(name);
}

/** Adds players until there are twelve. Returns all their names. */
async function seatMany() {
  for (const name of ["Eva", "Fede", "Gabi", "Hugo", "Ines", "Juan", "Kari", "Lola"]) {
    await send({ AddPlayer: { id: randomUUID(), name } });
  }
  return (await load()).players.map((player) => player.name);
}

const settle = () => page.waitForTimeout(SETTLE);

const FULL = { Storage: "disk_full" };
const STOPPED = "This wasn't done, because the change before it couldn't be saved. Try again.";

/** What says that ticks were not saved. */
const notice = (where = page) => where.getByRole("alert").filter({ hasText: "payment" });

/** Waits for the notice, in the sheet if given, to have these lines and no others. */
async function seeNotice(lines, where = page) {
  await notice(where).getByText(lines.at(-1)).waitFor();
  assert.deepEqual(await notice(where).locator("b").allInnerTexts(), lines);
  assert.ok(await notice(where).isVisible());
}

/** Asserts that all of these can be seen, and are not under the notice. */
async function clearOfNotice(...elements) {
  // The one of an open sheet comes last.
  const shown = notice().last();
  const box = await shown.boundingBox();
  const visible = await page.evaluate(() => innerHeight);
  for (const element of elements) {
    const { y, height } = await element.boundingBox();
    assert.ok(y >= box.y + box.height && y + height <= visible, `${element}`);
  }
}

/** A closed game on its payouts page, with both ticks being saved. */
async function closedWithTicks(saves) {
  const each = [0, 0, 0, 2];
  const seats = { Ana: [TEN], Beto: [TEN], Caro: [TEN] };
  await startGame({ seats, counts: { Ana: each, Beto: each, Caro: each } });
  await send({ CloseCashGame: { game: (await game()).id } });
  await page.reload();
  await heading("Ana pays out");
  await changeSaves(page, saves);
  await settle();
  await page.evaluate(() => {
    for (const row of document.querySelectorAll("label.tick")) row.click();
  });
}

const box = (name) => page.getByRole("checkbox", { name: new RegExp(`^${name}`) });
/** The lines of the payouts. */
const rows = async () => {
  const rows = await page.locator("main .card").first().locator(".row").allInnerTexts();
  return rows.map((row) => row.replace(/\s+/g, " ").trim());
};
/** What the payouts say once some of what was sent is no longer right. */
const corrected = (sent, payouts, more, back) =>
  `${sent} marked as sent. The payouts are ${payouts} in all. Still to send: ${more}. To get back: ${back}.`;

const TEN = 1_000_000;
const ALL_IN = { Ana: [TEN], Beto: [TEN, TEN], Caro: [TEN], Dani: [TEN] };

/** Every case starts on Games, with Ana, Beto, Caro and Dani and no games. */
const cases = {
  async friday() {
    await button("New game").click();
    await inSheet("Cash game").click();
    await heading("New cash game");
    const today = await page.evaluate(() => {
      const now = new Date();
      const two = (number) => String(number).padStart(2, "0");
      return `${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}`;
    });
    assert.equal(await field("Date").inputValue(), today);
    await field("Date").fill(`${YEAR}-12-25`);
    await field("Name (optional)").fill("Friday night");
    for (const name of ["Ana", "Beto", "Caro"]) await page.getByRole("checkbox", { name }).check();

    // Someone new, without leaving the form.
    await button("New player").click();
    await sheet().getByLabel("Name").fill("Eva");
    await inSheet("Add").click();
    await sheet().getByText("Eva added").waitFor();
    await inSheet("Close").click();
    await noSheet();
    assert.ok(await page.getByRole("checkbox", { name: "Eva" }).isChecked());
    assert.equal(await field("Name (optional)").inputValue(), "Friday night");
    await page.getByRole("checkbox", { name: "Eva" }).uncheck();

    // The bank is required.
    await button("Start game").click();
    await see("Choose who holds the money.");
    await field("Bank").selectOption({ label: "Ana" });
    assert.equal(await page.getByText("Choose who holds the money.").count(), 0);
    await button("Start game").click();
    await heading("Friday night");
    await see("Ana is the bank");

    // Dani arrives late.
    await button("Add player").click();
    await inSheet("Dani").click();
    await noSheet();

    await button("Add money for Ana").click();
    await amount().fill("10.000");
    await sheet().getByText("Hand over chips worth $10,000").waitFor();
    await inSheet("Add $10,000").click();
    await noSheet();
    for (const name of ["Beto", "Caro", "Dani"]) await addMoney(name);
    await see("$40,000");

    // A repeat buy-in: two taps, and no keyboard on the way.
    await button("Add money for Beto").click();
    await page.waitForTimeout(SETTLE);
    assert.equal(await keyboardIsOpen(device), false, "no keyboard");
    await inSheet("Add $10,000").click();
    await noSheet();
    await see("$50,000");
    await see("$20,000 in, 1 rebuy");

    // The app dies midway.
    await restart();
    await see("4 players, open");
    await link(/Friday night/).click();
    await see("$50,000");
    assert.deepEqual(await buyIns(), ALL_IN);

    await button("Count chips").click();
    await see("$50,000 is in the bank");
    await see("Not finished");
    assert.ok(await button("Close game").isDisabled());
    await count("Ana", { Blue: 2, Black: 2 });
    await count("Beto", {});
    await count("Caro", { Blue: 1, Black: 5 });
    await see("Not finished");
    await see("Count everyone before closing.");
    await count("Dani", { White: 10, Red: 4, Blue: 3, Black: 1 });
    await see("$1,000 missing");
    await see("$49,000 counted.");
    assert.ok(await button("Close game").isDisabled());

    await link(/^Dani/).click();
    await heading("Dani's chips");
    await see("$11,000");
    assert.equal(await chips("White").inputValue(), "10");
    await chips("Red").fill("1.5");
    await see("Whole numbers only");
    assert.equal(await chips("Red").getAttribute("aria-invalid"), "true");
    await button("Save count").click();
    await page.getByRole("alert").waitFor();
    await chips("Red").fill("6");
    // The keyboard's "next" key.
    await chips("Red").press("Enter");
    assert.ok(await chips("Blue").evaluate((field) => field === document.activeElement));
    await see("$12,000");
    await button("Save count").click();
    await see("All $50,000 match");
    await button("Close game").click();

    await heading("Ana pays out");
    await see("Friday night, 25 Dec");
    await see("$0 of $38,000 sent");
    const card = await page.locator("main .card").allInnerTexts();
    const words = (text) => text.replace(/\s+/g, " ").trim();
    assert.equal(words(card[0]), "Caro $26,000 Dani $12,000 Ana keeps $12,000");
    assert.equal(words(card[1]), "Caro +$16,000 Ana +$2,000 Dani +$2,000 Beto −$20,000");
    await page.getByRole("checkbox", { name: /Caro/ }).click();
    await see("$26,000 of $38,000 sent");

    // Reopen and close: Caro is still ticked.
    await button("Reopen game").click();
    await sheet().getByText("leaves the results").waitFor();
    await inSheet("Reopen game").click();
    await see("Ana is the bank");
    await see("$10,000 in, counted $26,000");
    await button("Count chips").click();
    await button("Close game").click();
    await see("$26,000 of $38,000 sent");
    assert.ok(await page.getByRole("checkbox", { name: /Caro/ }).isChecked());
    assert.ok(!(await page.getByRole("checkbox", { name: /Dani/ }).isChecked()));

    // Back goes to Games, not through the count again.
    await page.goBack();
    await heading("Games");
    await see("25 Dec, cash game");
    await see("Caro +$16,000");
  },

  async doubleTapOnAddMoney() {
    await startGame({ seats: ALL_IN });
    for (const gap of [60, 120, 200]) {
      for (const name of ["Ana", "Dani"]) {
        await doubleTap(page, button(`Add money for ${name}`), { gap });
        await sheet().waitFor();
        await page.waitForTimeout(400);
        await inSheet("Close").click();
        await noSheet();
      }
    }
    // The confirm button itself, had it appeared right under the finger. From
    // inside the page, since from here a click takes too long to arrive.
    const addTwice = (wait) =>
      page.evaluate(async (wait) => {
        document.querySelector('button[aria-label="Add money for Beto"]').click();
        await new Promise(requestAnimationFrame);
        await new Promise((resolve) => setTimeout(resolve, wait));
        document.querySelector("dialog .actions button").click();
      }, wait);
    for (const wait of [0, 100, 200, 250]) {
      await page.waitForTimeout(SETTLE);
      await addTwice(wait);
      await page.waitForTimeout(200);
      await sheet().waitFor();
      await inSheet("Close").click();
      await noSheet();
    }
    assert.deepEqual(await buyIns(), ALL_IN, "nothing recorded");
    await page.waitForTimeout(SETTLE);
    await addTwice(350);
    await noSheet();
    assert.equal((await buyIns()).Beto.length, 3, "a second tap that is meant counts");
  },

  async doubleTapOnEveryRow() {
    const names = await seatMany();
    for (const height of [840, 740, 640]) {
      await page.setViewportSize({ width: await page.evaluate(() => innerWidth), height });
      await startGame({ seats: Object.fromEntries(names.map((name) => [name, []])) });
      for (const name of names) {
        await doubleTap(page, button(`Add money for ${name}`), { gap: 150 });
        await sheet().waitFor();
        await page.waitForTimeout(SETTLE);
        const about = `${name}, ${height}px high`;
        assert.equal(await amount().inputValue(), "10,000", about);
        assert.ok(!(await amount().evaluate((f) => f === document.activeElement)), about);
        await inSheet("Add $10,000").click();
        await noSheet();
      }
      const expected = Object.fromEntries(names.map((name) => [name, [TEN]]));
      assert.deepEqual(await buyIns(), expected, `${height}px high`);
      await send({ DeleteCashGame: { game: (await game()).id } });
    }
  },

  async doubleTapOnAddPlayer() {
    const names = await seatMany();
    // The rest is on the list, over the rows of those who play.
    const seated = names.slice(0, 7);
    await startGame({ seats: Object.fromEntries(seated.map((name) => [name, []])) });
    for (const [at, name] of names.slice(7).entries()) {
      await doubleTap(page, button("Add player"), { gap: 150 });
      await page.waitForTimeout(SETTLE);
      await inSheet("New player").waitFor();
      assert.equal(await sheet().getByLabel("Name").count(), 0, "not the form");
      await doubleTap(page, inSheet(name), { gap: 150, across: 0.2 });
      await noSheet();
      await page.waitForTimeout(SETTLE);
      assert.equal(await sheet().count(), 0, `nothing opens after ${name}`);
      assert.equal((await game()).seats.length, seated.length + at + 1);
    }
  },

  async doubleTapOnConfirm() {
    await startGame({ seats: { Ana: [], Beto: [] } });
    for (const [name, delay, gap] of [["Ana", 0, 120], ["Beto", SLOW, 120], ["Beto", SLOW, 400]]) {
      await changeSaves(page, { delay });
      const before = (await buyIns())[name].length;
      await button(`Add money for ${name}`).click();
      // On the right, where "Count chips" is once the sheet has closed.
      await doubleTap(page, inSheet("Add $10,000"), { gap, across: 0.75 });
      await noSheet();
      await page.waitForTimeout(SLOW + 300);
      assert.equal((await buyIns())[name].length, before + 1, `${name}, ${delay} ms`);
      assert.equal(await sheet().count(), 0, "the second tap opens nothing");
      await heading("Friday night");
    }
  },

  async failedBuyIn() {
    await startGame({ seats: { Ana: [] } });
    await changeSaves(page, { error: { Storage: "disk_full" } });
    await button("Add money for Ana").click();
    await amount().fill("7000");
    await inSheet("Add $7,000").click();
    await sheet().getByText("The phone is full").waitFor();
    assert.equal(await amount().inputValue(), "7000", "what was typed stays");
    await changeSaves(page, {});
    await inSheet("Add $7,000").click();
    await noSheet();
    assert.deepEqual(await buyIns(), { Ana: [700_000] });
  },

  async amounts() {
    await startGame({ seats: { Ana: [] } });
    await button("Add money for Ana").click();
    await inSheet("$5,000").click();
    await inSheet("Add $5,000").waitFor();
    await inSheet("$20,000").click();
    await sheet().getByText("Hand over chips worth $20,000").waitFor();
    // Tapping the field selects what is there.
    await amount().click();
    await page.waitForTimeout(300);
    await page.keyboard.type("150");
    assert.equal(await amount().inputValue(), "150");
    await sheet().getByText("Must be a multiple of $100, the smallest chip.").waitFor();
    await inSheet("Add money").click();
    await sheet().getByRole("alert").waitFor();
    await amount().fill("");
    await inSheet("Add money").click();
    await page.waitForTimeout(300);
    assert.equal(await amount().getAttribute("aria-invalid"), "true");
    assert.deepEqual(await buyIns(), { Ana: [] });
  },

  async stopRightAfterBuyIn() {
    await startGame({ seats: { Ana: [], Beto: [] } });
    await addMoney("Beto");
    await restart();
    assert.deepEqual(await buyIns(), { Ana: [], Beto: [TEN] });
    await see("2 players, open");
  },

  async earlyCashOut() {
    await startGame({ seats: ALL_IN });
    const beto = async () => (await game()).seats[1];
    await button("Beto $20,000 in, 1 rebuy").click();
    // A double tap must not have Beto leave with nothing on the next screen.
    await doubleTap(page, inSheet("Cash out"));
    await heading("Beto cashes out");
    await page.waitForTimeout(SETTLE);
    assert.equal(await sheet().count(), 0);
    assert.deepEqual((await beto()).cash_outs, []);
    await chips("Black").fill("3");
    // Neither may one on that screen's button do anything on the game.
    await doubleTap(page, button("Cash out"));
    await heading("Friday night");
    await see("$20,000 in, $15,000 out");
    await page.waitForTimeout(SETTLE);
    assert.equal(await sheet().count(), 0);
    assert.equal((await beto()).cash_outs.length, 1);
  },

  /** Counted at the table, and then they want to go on. */
  async rebuyAfterCount() {
    await startGame({ seats: ALL_IN, counts: { Beto: [0, 0, 0, 3] } });
    await see("$20,000 in, counted $15,000");
    // No rebuy until the count is cleared. Then it goes on to the rebuy.
    await button("Add money for Beto").click();
    await sheet().getByRole("heading", { name: "Beto is already counted" }).waitFor();
    await inSheet("Clear count").click();
    await sheet().getByRole("heading", { name: "Beto adds money" }).waitFor();
    await inSheet("Add $10,000").click();
    await noSheet();
    await see("$30,000 in, 2 rebuys");
    assert.equal((await game()).seats[1].count, null);
  },

  async clearCount() {
    await startGame({ seats: ALL_IN, counts: { Dani: [0, 0, 0, 1] } });
    await button("Dani $10,000 in, counted $5,000").click();
    assert.equal(await sheet().getByRole("button", { name: /^Delete/ }).count(), 0);
    await inSheet("Clear count").click();
    await inSheet("Clear count").click();
    await noSheet();
    assert.equal((await game()).seats[3].count, null);
  },

  async deleteBuyIn() {
    await startGame({ seats: ALL_IN });
    await button("Dani $10,000 in").click();
    assert.equal(await inSheet("Remove from game").count(), 0);
    await sheet().getByRole("button", { name: /^Delete \$10,000/ }).click();
    await sheet().getByRole("heading", { name: "Delete $10,000 from Dani?" }).waitFor();
    await inSheet("Delete buy-in").click();
    await noSheet();
    await see("$40,000");
    assert.deepEqual((await buyIns()).Dani, []);

    await button("Dani No money in yet").click();
    await inSheet("Remove from game").click();
    await noSheet();
    assert.deepEqual(Object.keys(await buyIns()), ["Ana", "Beto", "Caro"]);
  },

  async closingByMistake() {
    // Everyone but Dani is counted, and Dani's count will make it match.
    const counts = { Ana: [0, 0, 2, 2], Beto: [0, 0, 0, 0], Caro: [0, 0, 1, 5] };
    await startGame({ seats: ALL_IN, counts });
    await button("Count chips").click();
    await link(/^Dani/).click();
    await chips("Blue").fill("2");
    await chips("Black").fill("2");
    await doubleTap(page, button("Save count"));
    await see("All $50,000 match");
    await page.waitForTimeout(SETTLE);
    assert.equal((await game()).closed, false);
    await page.goBack();
    await heading("Friday night");
    await doubleTap(page, button("Count chips"));
    await page.waitForTimeout(SETTLE);
    assert.equal((await game()).closed, false);
    await see("All $50,000 match");
    await doubleTap(page, button("Close game"));
    await heading("Ana pays out");
    await page.waitForTimeout(SETTLE);
    assert.equal(await sheet().count(), 0);
  },

  async leavingDuringASave() {
    await startGame({ seats: ALL_IN });
    await button("Count chips").click();
    await link(/^Dani/).click();
    await chips("Black").fill("2");
    await changeSaves(page, { delay: SLOW });
    await button("Save count").click();
    await page.goBack();
    await heading("Count the chips");
    await page.waitForTimeout(SLOW + 300);
    await heading("Count the chips");
    await see("$10,000 counted so far.", false);
  },

  async nextToCount() {
    // Low enough for the list not to fit.
    await page.setViewportSize({ width: await page.evaluate(() => innerWidth), height: 640 });
    const names = await seatMany();
    await startGame({ seats: Object.fromEntries(names.map((name) => [name, [TEN]])) });
    const player = Object.fromEntries((await load()).players.map(({ id, name }) => [name, id]));
    const { id } = await game();
    const setCount = (name) =>
      send({ SetCount: { game: id, player: player[name], counts: [0, 0, 0, 2] } });
    const inView = (locator) =>
      locator.evaluate((element) => {
        const { top, bottom } = element.getBoundingClientRect();
        return top >= 0 && bottom <= document.querySelector(".actions").getBoundingClientRect().top;
      });
    const isTyping = () => page.evaluate(() => document.activeElement.matches("input"));

    await button("Count chips").click();
    await count(names[8], { Black: 2 });
    await page.waitForTimeout(SETTLE);
    assert.ok(await inView(link(new RegExp(`^${names[9]}`))), "the next one");
    assert.equal(await isTyping(), false);
    assert.equal(await keyboardIsOpen(device), false);

    // After the last one, back to those skipped before.
    for (const name of [...names.slice(1, 8), names[9], names[10]]) await setCount(name);
    await page.reload();
    await count(names[11], { Black: 2 });
    await page.waitForTimeout(SETTLE);
    assert.ok(await inView(link(new RegExp(`^${names[0]}`))), "the first one");
    await count(names[0], { Black: 2 });
    await page.waitForTimeout(SETTLE);
    assert.ok(await inView(page.getByText("All $120,000 match")), "the result");
    assert.equal(await isTyping(), false);
  },

  async tooMuch() {
    const counts = { Ana: [0, 0, 2, 2], Beto: [0, 0, 0, 0], Caro: [0, 0, 1, 5] };
    await startGame({ seats: ALL_IN, counts: { ...counts, Dani: [10, 6, 4, 1] } });
    await button("Count chips").click();
    await see("$1,000 too much");
    await see("$51,000 counted.");
    await see("Recount before closing.");
    assert.ok(await button("Close game").isDisabled());
  },

  async nobodyBoughtIn() {
    await startGame({ seats: { Ana: [], Beto: [] } });
    await button("Count chips").click();
    await see("Nobody has bought in yet.");
    assert.equal(await page.getByText(/still to count|counted so far|Not finished/).count(), 0);
    assert.ok(await button("Close game").isDisabled());
  },

  async quickTicks() {
    const each = [0, 0, 0, 2];
    const seats = { Ana: [TEN], Beto: [TEN], Caro: [TEN], Dani: [TEN] };
    await startGame({ seats, counts: { Ana: each, Beto: each, Caro: each, Dani: each } });
    await send({ CloseCashGame: { game: (await game()).id } });
    await page.reload();
    await heading("Ana pays out");
    const box = (name) => page.getByRole("checkbox", { name: new RegExp(name) });
    const paid = async () => (await game()).seats.map((seat) => seat.sent.length > 0);
    const tick = (...names) =>
      page.evaluate(async (names) => {
        const rows = [...document.querySelectorAll("label.tick")];
        for (const name of names) {
          rows.find((row) => row.textContent.includes(name)).click();
          await new Promise((resolve) => setTimeout(resolve, 100));
        }
      }, names);

    await changeSaves(page, { delay: SLOW });
    await page.waitForTimeout(SETTLE);
    await tick("Dani", "Beto", "Caro");
    assert.equal(await box("Dani").isChecked(), false, "not before it is saved");
    await see("$30,000 of $30,000 sent");
    assert.deepEqual(await paid(), [false, true, true, true]);
    const { players } = await load();
    const sent = await page.evaluate(() => window.saves.map((save) => save.MarkPayoutPaid.player));
    assert.deepEqual(
      sent.map((id) => players.find((player) => player.id === id).name),
      ["Dani", "Beto", "Caro"],
    );

    // One that fails takes nothing with it, and says so to the end.
    await changeSaves(page, { delay: SLOW, error: { Storage: "disk_full" }, failures: 1 });
    await tick("Beto", "Caro");
    await see("$20,000 of $30,000 sent");
    await page.waitForTimeout(SETTLE);
    await page.getByRole("alert").getByText("The phone is full").waitFor();
    assert.ok(await box("Beto").isChecked(), "still as saved");
    assert.deepEqual(await paid(), [false, true, false, true]);
    await tick("Beto");
    await see("$10,000 of $30,000 sent");
    assert.equal(await page.getByRole("alert").count(), 0);
  },

  async reopenWhileTicking() {
    await closedWithTicks({ delay: 1_500 });
    await button("Reopen game").click();
    // Twice, but it counts once.
    await doubleTap(page, inSheet("Reopen game"), { gap: 100 });
    await heading("Friday night");
    const { closed, seats: after } = await game();
    assert.equal(closed, false);
    assert.deepEqual(after.map((seat) => seat.sent), [[], [TEN], [TEN]], "no tick is lost");
    const sent = await page.evaluate(() => window.saves.map((save) => Object.keys(save)[0]));
    assert.deepEqual(sent, ["MarkPayoutPaid", "MarkPayoutPaid", "ReopenCashGame"]);
    assert.equal(await page.getByRole("alert").count(), 0);
  },

  async failedTickStopsReopen() {
    await closedWithTicks({ delay: 2_500, error: FULL, failures: 1 });
    await button("Reopen game").click();
    await inSheet("Reopen game").click();
    // Each says something of its own.
    await seeNotice(["Beto's payment couldn't be marked as sent"], sheet());
    await sheet().getByText(STOPPED).waitFor();
    assert.equal(await sheet().getByText("The phone is full").count(), 1);
    // The other tick is still saved.
    await page.getByText("$10,000 of $20,000 sent").waitFor();
    await settle();
    assert.equal((await game()).closed, true, "not reopened");
    await inSheet("Cancel").click();
    await noSheet();
    await seeNotice(["Beto's payment couldn't be marked as sent"]);
    await button("Reopen game").click();
    await inSheet("Reopen game").click();
    await heading("Friday night");
    await seeNotice(["Beto's payment couldn't be marked as sent"]);
    assert.deepEqual((await game()).seats.map((seat) => seat.sent), [[], [], [TEN]]);
  },

  async failedTickStopsNewGame() {
    await closedWithTicks({ delay: 3_000, error: FULL, failures: 1 });
    await page.goBack();
    await button("New game").click();
    await inSheet("Cash game").click();
    await field("Bank").selectOption({ label: "Ana" });
    await button("Start game").click();
    await page.getByText(STOPPED).waitFor();
    await heading("New cash game");
    // Longer than the other tick and the new game would take.
    await page.waitForTimeout(8_000);
    assert.equal((await load()).cash_games.length, 1, "not started");
    await seeNotice(["Beto's payment couldn't be marked as sent"]);
    await button("Start game").click();
    await see("Ana is the bank");
    assert.equal(await page.getByText(STOPPED).count(), 0);
    assert.equal((await load()).cash_games.length, 2);
  },

  async failedTickBesideFormError() {
    await closedWithTicks({ delay: 3_000, error: FULL, failures: 1 });
    await page.goBack();
    await button("New game").click();
    await inSheet("Cash game").click();
    await field("Bank").selectOption({ label: "Ana" });
    await field("Usual buy-in").fill("");
    await button("Start game").click();
    await page.getByRole("alert").getByText("Check the amounts.").waitFor();
    await page.getByRole("alert").getByText("The phone is full").waitFor();
    await page.getByRole("alert").getByText("Check the amounts.").waitFor();
    await page.waitForTimeout(3_500);
    await field("Usual buy-in").fill("10,000");
    await button("Start game").click();
    await see("Ana is the bank");
    await settle();
    await seeNotice(["Beto's payment couldn't be marked as sent"]);
    assert.deepEqual((await load()).cash_games[0].seats[1].sent, []);
  },

  async failedTickBesideSheetError() {
    await closedWithTicks({ delay: 4_000, error: FULL, failures: 1 });
    await page.goBack();
    await page.getByRole("link", { name: "Tourneys", exact: true }).click();
    await button("New tourney").click();
    await inSheet("Cash tourney").click();
    await inSheet("Create tourney").click();
    await sheet().getByRole("alert").getByText("The phone is full").waitFor();
    // Once the other tick is saved too, the sheet gets an error of its own.
    await page.waitForTimeout(4_500);
    await inSheet("Create tourney").click();
    await sheet().getByText("Type a name of 1 to 30 characters.").waitFor();
    assert.equal(await sheet().getByText("The phone is full").count(), 1);
    await sheet().getByLabel("Name").fill("Summer");
    await inSheet("Create tourney").click();
    await heading("Summer");
    await settle();
    await seeNotice(["Beto's payment couldn't be marked as sent"]);
  },

  async noticeStaysUntilDismissed() {
    await closedWithTicks({ delay: 0, error: FULL, failures: 2 });
    const both = [
      "Beto's payment couldn't be marked as sent",
      "Caro's payment couldn't be marked as sent",
    ];
    await seeNotice(both);
    assert.equal(await notice().getByText("The phone is full").count(), 1, "one reason for both");
    assert.equal(await notice().getByText("Friday night, 25 Dec").count(), 1);

    // Other screens, a sheet and another save leave it alone.
    await page.goBack();
    await heading("Games");
    await page.getByRole("link", { name: "Players", exact: true }).click();
    await heading("Players");
    await seeNotice(both);
    await button("Edit Dani").click();
    await sheet().waitFor();
    await seeNotice(both, sheet());
    await sheet().getByLabel("Name").fill("Daniela");
    await clearOfNotice(sheet().getByLabel("Name"), inSheet("Save name"));
    await inSheet("Save name").click();
    await noSheet();
    await button("Edit Daniela").waitFor();
    await seeNotice(both);
    await clearOfNotice(button("Add player"));

    // Saving one of them only takes that one away.
    await page.getByRole("link", { name: "Games", exact: true }).click();
    await link(/^Friday night/).click();
    await page.getByRole("checkbox", { name: /Caro/ }).click();
    await see("$10,000 of $20,000 sent");
    await seeNotice(both.slice(0, 1));

    // From inside a sheet, which stays open.
    await button("Reopen game").click();
    const dismiss = inSheet("Dismiss message");
    const { width, height } = await dismiss.boundingBox();
    assert.ok(Math.round(width) >= 48 && Math.round(height) >= 48, `${width} x ${height}`);
    await dismiss.click();
    await notice().waitFor({ state: "detached" });
    await sheet().getByText("Reopen this game?").waitFor();
    await inSheet("Cancel").click();
    await noSheet();
    assert.equal(await notice().count(), 0);
  },

  async noticeMovesActions() {
    const all = await seatMany();
    const seats = Object.fromEntries(all.map((name) => [name, [TEN]]));
    const counts = Object.fromEntries(all.map((name) => [name, [0, 0, 0, 2]]));
    await startGame({ seats, counts });
    await send({ CloseCashGame: { game: (await game()).id } });
    await page.reload();
    await heading("Ana pays out");
    await changeSaves(page, { delay: 0, error: FULL, failures: 2 });
    await settle();
    const main = page.locator("main");
    assert.ok(await main.evaluate((main) => main.scrollHeight > main.clientHeight + 100));
    // The first one appears, a second makes the notice taller.
    for (const name of ["Beto", "Caro"]) {
      await page.getByRole("checkbox", { name: new RegExp(name) }).evaluate((box) => box.click());
      await notice().getByText(`${name}'s payment couldn't be marked as sent`).waitFor();
      await settle();
      await clearOfNotice(button("Reopen game"));
    }
    await button("Dismiss message").click();
    await notice().waitFor({ state: "detached" });
    await settle();
    const { y, height } = await button("Reopen game").boundingBox();
    const visible = await page.evaluate(() => innerHeight);
    assert.ok(y + height <= visible && y + height > visible - 100, "at the bottom again");
  },

  async noticeOfTwoAtOnce() {
    const all = await seatMany();
    const seats = Object.fromEntries(all.map((name) => [name, [TEN]]));
    const counts = Object.fromEntries(all.map((name) => [name, [0, 0, 0, 2]]));
    await startGame({ seats, counts });
    await send({ CloseCashGame: { game: (await game()).id } });
    await page.reload();
    await heading("Ana pays out");
    await changeSaves(page, { error: FULL });
    await settle();
    // Both fail before the next frame.
    await page.evaluate(() => {
      const fail = async () => {
        throw { Storage: "disk_full" };
      };
      Object.defineProperty(window, "__TAURI__", { configurable: true, value: { core: { invoke: fail } } });
      for (const box of [...document.querySelectorAll("main input")].slice(0, 2)) box.click();
    });
    await notice().getByText("Caro's payment couldn't be marked as sent").waitFor();
    await settle();
    await clearOfNotice(button("Reopen game"));
  },

  async failedUntick() {
    await closedWithTicks({});
    await see("$20,000 of $20,000 sent");
    await changeSaves(page, { error: FULL, failures: 1 });
    await page.getByRole("checkbox", { name: /Caro/ }).click();
    await seeNotice(["Caro's payment couldn't be unmarked as sent"]);
    // The same one again: still one line, and gone once it is saved.
    await changeSaves(page, { error: FULL, failures: 1 });
    await page.getByRole("checkbox", { name: /Caro/ }).click();
    await page.waitForTimeout(500);
    await seeNotice(["Caro's payment couldn't be unmarked as sent"]);
    await page.getByRole("checkbox", { name: /Caro/ }).click();
    await see("$10,000 of $20,000 sent");
    await notice().waitFor({ state: "detached" });
  },

  /** Money marked as sent is never forgotten, however the payouts change. */
  async correctedPayouts() {
    // The bank holds $10,000 of each.
    await startGame({
      seats: { Ana: [TEN], Beto: [TEN], Caro: [TEN] },
      counts: { Ana: [0, 0, 0, 2], Beto: [0, 0, 3, 1], Caro: [0, 0, 2, 2] },
    });
    await button("Count chips").click();
    await button("Close game").click();
    await heading("Ana pays out");
    for (const name of ["Beto", "Caro"]) await box(name).click();
    await see("$20,000 of $20,000 sent");

    await button("Reopen game").click();
    await sheet().getByText("remembers the money you marked as sent").waitFor();
    await inSheet("Reopen game").click();
    await heading("Friday night");
    await button("Beto $10,000 in, counted $8,000").click();
    await sheet().getByText("$8,000 was marked as sent to this player").waitFor();
    await inSheet("Close").click();
    await noSheet();
    await button("Count chips").click();
    await count("Beto", { Blue: 4 });
    await count("Caro", { Blue: 1 });
    await button("Close game").click();
    await see(corrected("$20,000", "$20,000", "$1,000", "$1,000"));
    assert.deepEqual(await rows(), [
      "Beto $8,000 sent before. Send $1,000 more. $9,000",
      "Caro $12,000 sent before. Ask for $1,000 back. $11,000",
      "Ana keeps $10,000",
    ]);
    const sent = async () =>
      (await game()).seats.map((seat) => seat.sent.map((amount) => amount / 100));
    for (const name of ["Beto", "Caro"]) assert.ok(!(await box(name).isChecked()), name);

    // One that fails says so, and can be tried again.
    await changeSaves(page, { error: FULL, failures: 1 });
    await box("Beto").click();
    await seeNotice(["Beto's payment couldn't be marked as sent"]);
    assert.ok(!(await box("Beto").isChecked()));
    assert.deepEqual(await sent(), [[], [8_000], [12_000]]);
    // A double tap counts once: the second one must not undo it.
    await doubleTap(page, box("Beto"));
    await settle();
    await notice().waitFor({ state: "detached" });
    assert.ok(await box("Beto").isChecked());
    assert.deepEqual(await sent(), [[], [8_000, 9_000], [12_000]]);
    // Unticking brings back what was sent before.
    await box("Beto").click();
    await see("$8,000 sent before. Send $1,000 more.");
    assert.deepEqual(await sent(), [[], [8_000], [12_000]]);
    await box("Beto").click();
    await see(corrected("$21,000", "$20,000", "$0", "$1,000"));
    // Or the bank would send it again.
    assert.deepEqual(await rows(), [
      "Beto $9,000",
      "Caro $12,000 sent before. Ask for $1,000 back. $11,000",
      "Ana keeps $10,000",
    ]);

    // Caro's payout goes to zero, and Beto, who was paid, becomes the bank.
    const { id, seats } = await game();
    const [ana, beto, caro] = seats.map((seat) => seat.player);
    const change = async (...actions) => {
      for (const action of [{ ReopenCashGame: { game: id } }, ...actions, { CloseCashGame: { game: id } }]) {
        await send(action);
      }
      await page.reload();
    };
    await change(
      { SetCashBank: { game: id, bank: beto } },
      { SetCount: { game: id, player: ana, counts: [0, 0, 1, 4] } },
      { SetCount: { game: id, player: caro, counts: [0, 0, 0, 0] } },
    );
    await heading("Beto pays out");
    await see(corrected("$21,000", "$21,000", "$21,000", "$21,000"));
    assert.deepEqual(await rows(), [
      "Ana $21,000",
      "Beto $9,000 sent before. This player is the bank now, so it goes back to the bank's money. $0",
      "Caro $12,000 sent before. Ask for $12,000 back. $0",
      "Beto keeps $9,000",
    ]);
    // With the old bank and counts, everything is as it was.
    await change(
      { SetCashBank: { game: id, bank: ana } },
      { SetCount: { game: id, player: ana, counts: [0, 0, 0, 2] } },
      { SetCount: { game: id, player: caro, counts: [0, 0, 2, 2] } },
      { SetCount: { game: id, player: beto, counts: [0, 0, 3, 1] } },
    );
    await heading("Ana pays out");
    assert.ok(await box("Caro").isChecked(), "at the payout that was sent");
    await see(corrected("$21,000", "$20,000", "$0", "$1,000"));

    // A row with nothing to pay stays once it is settled, to undo a mistake.
    await change(
      { SetCount: { game: id, player: ana, counts: [0, 0, 2, 4] } },
      { SetCount: { game: id, player: caro, counts: [0, 0, 0, 0] } },
    );
    await box("Caro").click();
    await see("$12,000 was sent before and came back.");
    await settle();
    await box("Beto").click();
    await see("$8,000 of $8,000 sent");
    assert.deepEqual(await sent(), [[], [8_000, 9_000, 8_000], [12_000, 0]]);
    assert.deepEqual(await rows(), [
      "Beto $9,000 was sent before, and part of it came back. $8,000",
      "Caro $12,000 was sent before and came back. $0",
      "Ana keeps $22,000",
    ]);
    // Unticking never forgets the earlier amount.
    await box("Beto").click();
    await see(corrected("$9,000", "$8,000", "$0", "$1,000"));
    assert.deepEqual(await sent(), [[], [8_000, 9_000], [12_000, 0]]);
  },

  /** Someone with money marked as sent can't leave the game unnoticed. */
  async removingSomeonePaid() {
    await startGame({
      seats: { Ana: [TEN], Beto: [TEN] },
      counts: { Ana: [0, 0, 0, 2], Beto: [0, 0, 0, 2] },
    });
    const { id, seats } = await game();
    const beto = seats[1].player;
    await send({ CloseCashGame: { game: id } });
    await send({ MarkPayoutPaid: { game: id, player: beto } });
    await send({ ReopenCashGame: { game: id } });
    await send({ SetCount: { game: id, player: beto, counts: null } });
    await send({ DeleteBuyIn: { game: id, buy_in: seats[1].buy_ins[0].id } });
    await page.reload();
    await button("Beto No money in yet").click();
    await sheet().getByText("$10,000 was marked as sent").waitFor();
    await sheet().getByText("If it came back, tick that in the game before").waitFor();
    assert.equal(await inSheet("Remove from game").count(), 0);
    await inSheet("Close").click();
    await noSheet();
    await see("$10,000 sent before. Ask for $10,000 back.");
    await page.getByRole("checkbox", { name: /^Beto sends Ana.*\$10,000$/ }).click();
    await page.getByRole("checkbox", { name: /^Nothing to send to Beto/ }).waitFor();
    await button("Beto No money in yet").click();
    await inSheet("Remove from game").click();
    await noSheet();
    assert.equal((await game()).seats.length, 1);
  },

  /** Amounts that can be read but not saved are refused at the field. */
  async hugeAmounts() {
    const huge = "10,000,000,000,000,000";
    const most = "$10,000,000,000 at most";
    const isMarked = async (field) => assert.equal(await field.getAttribute("aria-invalid"), "true");
    await startGame({ seats: { Ana: [] } });
    await changeSaves(page, {});
    const saves = () => page.evaluate(() => window.saves.length);
    await button("Add money for Ana").click();
    for (const typed of [huge, "10,000,000,100", "0"]) {
      await amount().fill(typed);
      await isMarked(amount());
      await inSheet("Add money").click();
      await sheet().getByRole("alert").getByText("Check the amounts").waitFor();
    }
    await inSheet("Close").click();
    await noSheet();
    await button("Edit").click();
    await field("Usual buy-in").fill(huge);
    await see(most, false);
    await button("Save changes").click();
    await page.getByRole("alert").getByText("Check the amounts").waitFor();
    await field("Usual buy-in").fill("10,000");
    await page.getByLabel("Black value").fill(huge);
    await see("$100,000,000 at most", false);
    await button("Save changes").click();
    await page.getByRole("alert").getByText("Check the chips").waitFor();
    assert.equal(await saves(), 0);

    await page.goto(HOME);
    await changeSaves(page, {});
    await settle();
    await page.getByRole("link", { name: "Settings", exact: true }).click();
    await field("Usual buy-in").fill(huge);
    await button("Save settings").click();
    await page.getByRole("alert").getByText("Check the amounts").waitFor();
    await page.getByRole("link", { name: "Games", exact: true }).click();
    await button("New game").click();
    await inSheet("Cash game").click();
    await field("Bank").selectOption({ label: "Ana" });
    await field("Usual buy-in").fill(huge);
    await button("Start game").click();
    await page.getByRole("alert").getByText("Check the amounts").waitFor();
    await page.goBack();
    await button("New game").click();
    await inSheet("Elimination tourney").click();
    await field("Name").fill("Christmas");
    await field("Bank").selectOption({ label: "Ana" });
    await field("Buy-in").fill(huge);
    await button("Create tourney").click();
    await page.getByRole("alert").getByText("Check the amounts").waitFor();
    assert.equal(await saves(), 0);
  },

  async cancelledReopen() {
    await closedWithTicks({ delay: 2_500 });
    await button("Reopen game").click();
    await inSheet("Reopen game").click();
    await inSheet("Cancel").click();
    await noSheet();
    await see("$20,000 of $20,000 sent");
    await page.waitForTimeout(3_000);
    assert.equal((await game()).closed, true, "it was still waiting");
    const sent = () => page.evaluate(() => window.saves.map((save) => Object.keys(save)[0]));
    assert.deepEqual(await sent(), ["MarkPayoutPaid", "MarkPayoutPaid"]);

    // One that was cancelled is not in the way of the next.
    await page.evaluate(() => {
      for (const row of document.querySelectorAll("label.tick")) row.click();
    });
    await button("Reopen game").click();
    await inSheet("Reopen game").click();
    await page.keyboard.press("Escape");
    await noSheet();
    await button("Reopen game").click();
    await inSheet("Reopen game").click();
    await heading("Friday night");

    // One that already runs is not stopped.
    await send({ CloseCashGame: { game: (await game()).id } });
    await page.reload();
    await heading("Ana pays out");
    await changeSaves(page, { delay: SLOW });
    await button("Reopen game").click();
    await inSheet("Reopen game").click();
    await inSheet("Cancel").click();
    await heading("Friday night");
    assert.equal((await game()).closed, false);
  },

  async bankThatDoesNotPlay() {
    await startGame({
      name: "Pizza night",
      bank: "Ana",
      seats: { Beto: [TEN], Caro: [TEN] },
      counts: { Beto: [0, 0, 0, 0], Caro: [0, 0, 0, 4] },
    });
    await button("Count chips").click();
    await button("Close game").click();
    await heading("Ana pays out");
    await see("$0 of $20,000 sent");
    assert.equal(await page.getByText("Ana keeps").count(), 0);
    assert.equal(await page.getByRole("checkbox").count(), 1);
  },

  async editGame() {
    await startGame({ seats: { Ana: [], Beto: [] } });
    await button("Edit").click();
    await heading("Edit game");
    await button("Name and date Friday night, 25 Dec").click();
    await sheet().getByLabel("Name (optional)").fill("");
    await sheet().getByLabel("Date").fill(`${YEAR}-12-24`);
    await inSheet("Save").click();
    await noSheet();
    await button("Bank Ana").click();
    await sheet().getByText("Only to fix a wrong choice. No money moves.").waitFor();
    await sheet().getByLabel("Bank", { exact: true }).selectOption({ label: "Caro" });
    await inSheet("Save").click();
    await noSheet();
    // Neither the new chips nor the new buy-in would do without the other.
    const values = { White: 300, Red: 600, Blue: 900, Black: 1500 };
    for (const [color, value] of Object.entries(values)) {
      await page.getByLabel(`${color} value`).fill(String(value));
    }
    await see("Not saved yet.");
    await button("Save changes").click();
    await page.getByRole("alert").getByText("multiple of the smallest chip").waitFor();
    assert.equal((await game()).chip_set[0].value, 10_000, "nothing saved by halves");
    await field("Usual buy-in").fill("900");
    await button("Save changes").click();
    await see("Changes saved.");
    await page.goBack();
    await heading("24 Dec");
    await see("Caro is the bank");
    await addMoney("Ana", undefined, "$900");
    const saved = await game();
    assert.equal(saved.name, null);
    assert.equal(saved.chip_set[0].value, 30_000);
    await button("Edit").click();
    await see("Chip values can't change once someone has bought in. Delete the buy-ins first.");
    assert.equal(await page.getByLabel("White value").count(), 0);
    await field("Usual buy-in").fill("1200");
    await button("Save changes").click();
    await see("Changes saved.");
    assert.equal((await game()).usual_buy_in, 120_000);
  },

  async sameGameTwice() {
    const openAndBack = async (name) => {
      await link(new RegExp(name)).click();
      await heading(name);
      await page.waitForTimeout(100);
      // Or Back would leave from Games instead of the game.
      assert.match(await page.evaluate(() => location.pathname), /^\/cash\//);
      await page.goBack();
      await heading("Games");
    };
    // Its form was replaced by the game, and then Back led to Games.
    await button("New game").click();
    await inSheet("Cash game").click();
    await field("Name (optional)").fill("Friday night");
    await field("Bank").selectOption({ label: "Ana" });
    await button("Start game").click();
    await heading("Friday night");
    await page.goBack();
    await heading("Games");
    await openAndBack("Friday night");
    await openAndBack("Friday night");

    // Deleting a game goes back two screens at once.
    await startGame({ name: "Pizza night", seats: {} });
    await button("Edit").click();
    await button("Delete game").click();
    await inSheet("Delete game").click();
    await heading("Games");
    await openAndBack("Friday night");
    await openAndBack("Friday night");
  },

  async deleteGame() {
    await startGame({ seats: ALL_IN });
    await button("Edit").click();
    await button("Delete game").click();
    await sheet().getByRole("heading", { name: "Delete Friday night?" }).waitFor();
    await inSheet("Delete game").click();
    await heading("Games");
    await see("No games yet");
    assert.equal((await load()).cash_games.length, 0);
    // An address without a game, as only a fault could lead to.
    await page.waitForTimeout(SETTLE);
    await page.evaluate(() => {
      const away = document.createElement("a");
      away.href = "/cash/00000000-0000-0000-0000-000000000000";
      document.body.append(away);
      away.click();
      away.remove();
    });
    await see("This game isn't here");
    await button("Go to Games").click();
    await heading("Games");
  },
};

const chosen = process.argv.slice(2);
try {
  for (const name of chosen.length ? chosen : Object.keys(cases)) {
    const { players, cash_games } = await load();
    for (const { id } of cash_games) await send({ DeleteCashGame: { game: id } });
    for (const { id } of players) await send({ DeletePlayer: { id } });
    for (const name of ["Ana", "Beto", "Caro", "Dani"]) {
      await send({ AddPlayer: { id: randomUUID(), name } });
    }
    await page.goto(HOME);
    await heading("Games");
    await cases[name]();
    console.log(`cash: ${name} passed`);
  }
  await closeApp({ device, page });
  console.log("cash: passed");
} catch (error) {
  // First, since disconnecting can hang.
  console.error(error);
  process.exitCode = 1;
  await disconnect(device);
}
