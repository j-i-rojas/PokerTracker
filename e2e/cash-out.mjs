// Leaving a cash game early: players, the bank, and the money that moves then. Give the
// names of cases to run only those. It removes its file from the phone's Downloads.
import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";

import {
  changeSaves,
  closeApp,
  disconnect,
  doubleTap,
  forceStop,
  openApp,
  phone,
} from "./device.mjs";

const HOME = "http://tauri.localhost/";
const DOWNLOADS = "/sdcard/Download";
const YEAR = new Date().getFullYear();
const SLOW = 1_500;
/** Presses are ignored for a moment after something opens or closes. */
const SETTLE = 600;
const FULL = { Storage: "disk_full" };
const TEN = 1_000_000;
const ALL_IN = { Ana: [TEN], Beto: [TEN, TEN], Caro: [TEN], Dani: [TEN] };
/** Chips worth $26,000. */
const CAROS = { Blue: 1, Black: 5 };
/** Chips worth $12,000. */
const TWELVE = { Blue: 2, Black: 2 };
let { device, page } = await openApp({ fresh: true });
const android = phone(() => device);

const sheet = () => page.getByRole("dialog");
const button = (name) => page.getByRole("button", { name, exact: true });
const inSheet = (name) => sheet().getByRole("button", { name, exact: true });
const link = (name) => page.getByRole("link", { name });
const goTo = (name) => page.getByRole("link", { name, exact: true }).click();
const heading = (name) => page.getByRole("heading", { name, exact: true }).waitFor();
const see = (text) => page.getByText(text, { exact: true }).first().waitFor();
const seeIn = (text) => sheet().getByText(text).first().waitFor();
const alert = (text) => page.getByRole("alert").getByText(text).first().waitFor();
const missing = async (locator, what) => assert.equal(await locator.count(), 0, what);
const noSheet = () => sheet().waitFor({ state: "detached" });
const settle = () => page.waitForTimeout(SETTLE);
const field = (label) => page.getByLabel(label, { exact: true });
const words = (text) => text.replace(/\s+/g, " ").trim();
const step = (name) => console.log(`cash-out: ${name}`);

const invoke = (command, args) =>
  page.evaluate(
    ([command, args]) => (window.realInvoke ?? window.__TAURI__.core.invoke)(command, args),
    [command, args],
  );
const load = () => invoke("load");
const send = (action) => invoke("apply", { action });
const game = async () => (await load()).cash_games[0];
const seat = async (name) => (await game()).seats.find((seat) => seat.player === ids[name]);
/** The IDs of the players, by name. */
let ids = {};
async function readIds() {
  ids = Object.fromEntries((await load()).players.map(({ id, name }) => [name, id]));
}
const nameOf = (id) => Object.keys(ids).find((name) => ids[name] === id);

/** The tick of a payment in an open game, by what it says. */
const tick = (says) => page.getByRole("checkbox", { name: says, exact: true });
/** What the player's place in the open game says, without its buttons. */
const entry = async (name) => {
  const item = page.locator(".entry").filter({ has: page.getByText(name, { exact: true }) });
  return words((await item.first().innerText()).replace("Add money", ""));
};
/** Waits for the lines with money of the cards of sums, joined. */
async function figures(expected) {
  let shown;
  for (let tries = 0; tries < 40; tries++) {
    shown = (await page.locator("main .figures .row").allInnerTexts()).map(words);
    if (JSON.stringify(shown) === JSON.stringify(expected)) return;
    await page.waitForTimeout(100);
  }
  assert.deepEqual(shown, expected);
}
/** The rows of a card, by its place on the page. */
const rows = async (at) =>
  (await page.locator("main > .card").nth(at).locator(".row").allInnerTexts()).map(words);

async function restart() {
  await forceStop(device);
  await disconnect(device);
  ({ device, page } = await openApp({ fresh: false }));
  await heading("Games");
}

/** Shows the only game, whatever it is by now. */
async function openGame(title = "Friday night") {
  await page.goto(HOME);
  await link(/^Friday night/).click();
  await heading(title);
}

/** Makes a game without the screens, and opens it. */
async function startGame({ bank = "Ana", seats = ALL_IN } = {}) {
  await readIds();
  const { settings } = await load();
  const id = randomUUID();
  await send({
    CreateCashGame: {
      id,
      date: `${YEAR}-12-25`,
      name: "Friday night",
      bank: ids[bank],
      tourney: null,
      chip_set: settings.chip_set,
      usual_buy_in: settings.usual_buy_in,
      players: Object.keys(seats).map((name) => ids[name]),
    },
  });
  for (const [name, amounts] of Object.entries(seats)) {
    for (const amount of amounts) await buyIn(id, name, amount);
  }
  await openGame();
  return id;
}

const buyIn = (game, name, amount = TEN) =>
  send({ AddBuyIn: { game, player: ids[name], buy_in: randomUUID(), amount } });
const leaveAtOnce = (game, name, counts) =>
  send({ CashOut: { game, player: ids[name], cash_out: randomUUID(), counts } });

const setCount = (game, name, counts) =>
  send({ SetCount: { game, player: ids[name], counts } });

async function fillChips(counts) {
  for (const [color, number] of Object.entries(counts)) {
    await field(`${color} chips`).fill(String(number));
  }
}

const openPlayer = (name) =>
  page.locator("button.open").filter({ has: page.getByText(name, { exact: true }) }).click();

/** Opens the screen where a player leaves. */
async function goToCashOut(name) {
  await openPlayer(name);
  await inSheet("Cash out").click();
  await heading(`${name} cashes out`);
}

async function cashOut(name, counts) {
  await goToCashOut(name);
  await fillChips(counts);
  await button("Cash out").click();
  await heading("Friday night");
}

/** Opens the transfer of a bank that plays. */
async function goToHandOver(name) {
  await openPlayer(name);
  await inSheet("Cash out").click();
  await heading("Hand over the bank");
  await see(`${name} is the bank`);
}

const chooseBank = (name) => field("New bank").selectOption({ label: name });

/** Everything on a screen, for comparing it later. */
const shown = async () => words(await page.locator("main").innerText());

/** The whole night of the design. Everyone but Ana starts with $10,000, and so does she. */
async function night() {
  await startGame();
  step("Caro leaves");
  await goToCashOut("Caro");
  await field("Blue chips").fill("1");
  await figures(["Chips counted $1,000", "Ana sends Caro $1,000"]);
  await field("Black chips").fill("5");
  await figures(["Chips counted $26,000", "Ana sends Caro $26,000"]);
  await button("Cash out").click();
  await heading("Friday night");
  assert.equal(await entry("Caro"), "Caro Left $10,000 in, $26,000 out Ana sends Caro $26,000");
  await missing(button("Add money for Caro"));
  await tick("Ana sends Caro $26,000").click();
  await tick("Sent to Caro $26,000").waitFor();
  await see("$24,000");
  assert.deepEqual((await seat("Caro")).sent, [2_600_000]);

  step("Caro returns and leaves again");
  await openPlayer("Caro");
  await inSheet("Undo cash-out").waitFor();
  await inSheet("Buy in again").click();
  await inSheet("Add $10,000").click();
  await noSheet();
  await see("$20,000 in, $26,000 out");
  await goToCashOut("Caro");
  await field("Black chips").fill("1");
  await figures([
    "Chips counted $5,000",
    "Left with before $26,000",
    "Sent before $26,000",
    "Ana sends Caro $5,000",
  ]);
  await button("Cash out").click();
  await heading("Friday night");
  await see("$26,000 sent before. Send $5,000 more.");
  await tick("Ana sends Caro $26,000 sent before. Send $5,000 more. $5,000").click();
  await tick("Sent to Caro $31,000").waitFor();
  // Unticking asks, and the first payment stands.
  await tick("Sent to Caro $31,000").click();
  await heading("Undo $31,000 sent to Caro?");
  await seeIn("Then $26,000 counts as sent to Caro, as before.");
  await inSheet("Undo").click();
  await noSheet();
  await see("$26,000 sent before. Send $5,000 more.");
  assert.deepEqual((await seat("Caro")).sent, [2_600_000]);
  await tick("Ana sends Caro $26,000 sent before. Send $5,000 more. $5,000").click();
  await tick("Sent to Caro $31,000").waitFor();

  step("the app is killed on the transfer");
  // $60,000 came in and Caro has $31,000.
  await goToHandOver("Ana");
  await fillChips(TWELVE);
  assert.ok(await button("Money sent").isDisabled());
  await figures(["Bank holds $29,000", "Ana keeps $12,000", "Ana sends the new bank $17,000"]);
  await chooseBank("Beto");
  await figures(["Bank holds $29,000", "Ana keeps $12,000", "Ana sends Beto $17,000"]);
  const before = await load();
  await restart();
  assert.deepEqual(await load(), before, "nothing was recorded");
  await link(/^Friday night/).click();
  await see("Ana is the bank");
  assert.equal(await entry("Ana"), "Ana $10,000 in");

  step("the transfer, undone and done again");
  const transfer = async () => {
    await goToHandOver("Ana");
    await fillChips(TWELVE);
    await chooseBank("Beto");
    await figures(["Bank holds $29,000", "Ana keeps $12,000", "Ana sends Beto $17,000"]);
    await button("Money sent").click();
    await heading("Friday night");
    await see("Beto is the bank");
    await see("Ana → Beto");
  };
  await transfer();
  await see("$17,000");
  assert.equal(await entry("Ana"), "Ana Left $10,000 in, $12,000 out Kept $12,000");
  await button("Undo the transfer from Ana to Beto").click();
  await heading("Undo the transfer from Ana to Beto?");
  await seeIn(
    "Beto has to send the money back to Ana. Ana is the bank again, and Ana's cash-out is undone.",
  );
  assert.equal(words(await sheet().locator(".figures").innerText()), "Beto sends Ana $17,000");
  await inSheet("Undo").click();
  await noSheet();
  await see("Ana is the bank");
  await missing(page.getByText("Bank transfers"));
  assert.deepEqual(await load(), before, "as if it never happened");
  await transfer();

  step("the rest is counted");
  await button("Count chips").click();
  await see("$60,000 was bought in");
  assert.deepEqual(await rows(0), [
    "Ana Left $12,000",
    "Beto Not counted",
    "Caro Left $31,000",
    "Dani Not counted",
  ]);
  for (const [name, counts] of [["Beto", { Black: 1 }], ["Dani", TWELVE]]) {
    await link(new RegExp(`^${name}`)).click();
    await heading(`${name}'s chips`);
    await fillChips(counts);
    await button("Save count").click();
    await heading("Count the chips");
  }
  await see("All $60,000 match");
  await button("Close game").click();
  await heading("Beto pays out");
  await see("$31,000 of $43,000 sent");
  assert.deepEqual(await rows(0), [
    "Ana Kept $12,000",
    "Caro $31,000",
    "Dani $12,000",
    "Beto keeps $5,000",
  ]);
  assert.deepEqual(await rows(1), ["Ana → Beto $17,000"]);
  await missing(button("Undo the transfer from Ana to Beto"));
  assert.deepEqual(await rows(2), ["Caro +$11,000", "Ana +$2,000", "Dani +$2,000", "Beto −$15,000"]);
  await page.getByRole("checkbox", { name: /^Dani/ }).click();
  await see("$43,000 of $43,000 sent");

  step("exported and imported");
  const screens = async () => {
    await openGame("Beto pays out");
    const payouts = await shown();
    await page.goto(HOME);
    await goTo("Players");
    await see("Caro leads with");
    return [payouts, await shown()];
  };
  const data = await load();
  const all = await screens();
  assert.match(all[1], /1 Caro 1 game \+\$11,000 Edit/);
  await goTo("Settings");
  await button("Export data").click();
  const name = await android.save();
  await see("Data exported");
  await forceStop(device);
  await disconnect(device);
  ({ device, page } = await openApp({ fresh: true }));
  await heading("Games");
  assert.deepEqual((await load()).cash_games, []);
  await goTo("Settings");
  await button("Import data").click();
  await android.pick(name);
  await heading("Import data");
  await button("Import this file").click();
  await see("Import finished");
  assert.deepEqual(await load(), data);
  assert.deepEqual(await screens(), all);
}

/** Every case starts with Ana, Beto, Caro, Dani and Eva, and no games. */
const cases = {
  night,

  /** Someone counted already starts from that, and a refused save loses nothing. */
  async refusedCashOut() {
    const id = await startGame();
    await send({ SetCount: { game: id, player: ids.Caro, counts: [0, 0, 1, 5] } });
    await page.reload();
    await see("$10,000 in, counted $26,000");
    await goToCashOut("Caro");
    await figures(["Chips counted $26,000", "Ana sends Caro $26,000"]);
    // More than there is.
    await field("Black chips").fill("10");
    await see("That is $1,000 more than the chips on the table. Count again, or check the buy-ins.");
    await missing(page.locator(".figures"));
    await button("Cash out").click();
    await alert("That is $1,000 more than the chips on the table.");
    await field("Black chips").fill("x");
    // In the place of the figures, and not only under the field.
    const card = page.locator(".card.pink");
    await card.getByText("Whole number, 100,000 at most", { exact: true }).waitFor();
    await button("Cash out").click();
    await alert("Type whole numbers of chips");
    await field("Black chips").fill("4");
    await figures(["Chips counted $21,000", "Ana sends Caro $21,000"]);
    await changeSaves(page, { error: FULL, failures: 1 });
    await button("Cash out").click();
    await alert("The phone is full");
    assert.equal(await field("Black chips").inputValue(), "4");
    assert.deepEqual((await seat("Caro")).cash_outs, []);
    await button("Cash out").click();
    await heading("Friday night");
    const { cash_outs, count } = await seat("Caro");
    assert.deepEqual([cash_outs.length, cash_outs[0].counts, count], [1, [0, 0, 1, 4], null]);
  },

  async leavingWithNothing() {
    await startGame();
    await goToCashOut("Caro");
    await see("Nothing to send to Caro");
    await button("Cash out").click();
    await heading("Does Caro leave with no chips?");
    await inSheet("Cancel").click();
    await noSheet();
    assert.deepEqual((await seat("Caro")).cash_outs, []);
    await doubleTap(page, button("Cash out"));
    await settle();
    assert.deepEqual((await seat("Caro")).cash_outs, [], "a double tap only asks");
    await inSheet("Cash out").click();
    await heading("Friday night");
    assert.equal(await entry("Caro"), "Caro Left $10,000 in, $0 out");
    await missing(page.locator("main").getByRole("checkbox"), "nothing to tick");

    // Undone, and there is nothing to undo any more.
    await openPlayer("Caro");
    await inSheet("Undo cash-out").click();
    await heading("Undo Caro's cash-out?");
    await inSheet("Undo cash-out").click();
    await noSheet();
    assert.equal(await entry("Caro"), "Caro $10,000 in");
  },

  /** However the user leaves or taps, each thing is recorded once. */
  async slowSaves() {
    await startGame();
    await goToCashOut("Caro");
    await fillChips(CAROS);
    await changeSaves(page, { delay: SLOW });
    await button("Cash out").click();
    // Back before it is saved, and into someone else.
    await page.goBack();
    await heading("Friday night");
    await goToCashOut("Dani");
    await page.waitForTimeout(SLOW + 300);
    await heading("Dani cashes out");
    assert.equal((await seat("Caro")).cash_outs.length, 1);
    assert.deepEqual((await seat("Dani")).cash_outs, []);
    await page.goBack();
    await heading("Friday night");

    // Ticked twice, slowly saved.
    await doubleTap(page, tick("Ana sends Caro $26,000"));
    await tick("Sent to Caro $26,000").waitFor();
    await page.waitForTimeout(SLOW + 300);
    assert.deepEqual((await seat("Caro")).sent, [2_600_000]);
    await missing(sheet());

    await goToHandOver("Ana");
    await fillChips(TWELVE);
    await chooseBank("Beto");
    await doubleTap(page, button("Money sent"));
    await heading("Friday night");
    await page.waitForTimeout(SLOW + 300);
    const { handovers, bank } = await game();
    assert.deepEqual([handovers.length, handovers[0].amount, bank], [1, 1_200_000, ids.Beto]);
    await missing(sheet());

    // Back during the transfer, too.
    await goToHandOver("Beto");
    await field("Black chips").fill("1");
    await chooseBank("Dani");
    await button("Money sent").click();
    await page.goBack();
    await heading("Friday night");
    await see("Dani is the bank");
    assert.equal((await game()).handovers.length, 2);
    await heading("Friday night");
  },

  /** A payment that is still being saved changes what has to be sent. */
  async changedAmount() {
    const id = await startGame();
    await leaveAtOnce(id, "Caro", [0, 0, 1, 5]);
    await page.reload();
    await tick("Ana sends Caro $26,000").waitFor();
    // Of both the tick and the transfer, which waits for it.
    await changeSaves(page, { delay: 5_000 });
    await tick("Ana sends Caro $26,000").click();
    await goToHandOver("Ana");
    await fillChips(TWELVE);
    await chooseBank("Beto");
    await figures(["Bank holds $50,000", "Ana keeps $12,000", "Ana sends Beto $38,000"]);
    await button("Money sent").click();
    await alert("The amount has changed in the meantime.");
    await figures(["Bank holds $24,000", "Ana keeps $12,000", "Ana sends Beto $12,000"]);
    await see("It was $38,000 when you tapped Money sent.");
    // Without scrolling, since this is what the host has to check.
    const inView = await page.getByText("Ana sends Beto", { exact: true }).evaluate((line) => {
      const { left, top, bottom } = line.getBoundingClientRect();
      const seen = document.elementFromPoint(left + 5, (top + bottom) / 2);
      return top >= 0 && bottom <= innerHeight && seen === line;
    });
    assert.ok(inView, "the new amount is in view");
    assert.deepEqual((await game()).handovers, []);
    assert.equal(await field("Black chips").inputValue(), "2");
    await changeSaves(page, {});
    await button("Money sent").click();
    await heading("Friday night");
    assert.equal((await game()).handovers[0].amount, 1_200_000);
  },

  /** A bank without chips, and a new one who isn't on the list yet. */
  async bankThatDoesNotPlay() {
    await startGame({ bank: "Eva" });
    await button("Hand over the bank").click();
    await heading("Hand over the bank");
    await see("Eva has no chips to count.");
    await missing(page.getByLabel(/chips$/));
    const names = await field("New bank").locator("option").allInnerTexts();
    assert.deepEqual(names, ["Choose a player", "Ana", "Beto", "Caro", "Dani"], "all but Eva");
    await figures(["Bank holds $50,000", "Eva keeps $0", "Eva sends the new bank $50,000"]);
    await chooseBank("Ana");
    await button("Money sent").click();
    await heading("Friday night");
    await see("Ana is the bank");
    await missing(button("Hand over the bank"), "Ana plays");

    // What was typed outlives adding a player, who is chosen then.
    await goToHandOver("Ana");
    await fillChips(TWELVE);
    await button("New player").click();
    await sheet().getByLabel("Name").fill("Fede");
    await inSheet("Add").click();
    await seeIn("Fede added");
    await inSheet("Close").click();
    await noSheet();
    assert.equal(await field("Black chips").inputValue(), "2");
    await figures(["Bank holds $50,000", "Ana keeps $12,000", "Ana sends Fede $38,000"]);
    await button("Money sent").click();
    await heading("Friday night");
    await see("Fede is the bank");
    await readIds();
    const { handovers } = await game();
    assert.deepEqual(
      handovers.map(({ from, to, amount }) => [nameOf(from), nameOf(to), amount]),
      [["Eva", "Ana", 5_000_000], ["Ana", "Fede", 3_800_000]],
    );
    // Only the latest can be undone.
    assert.equal(await page.getByRole("button", { name: /^Undo the transfer/ }).count(), 1);
    await button("Undo the transfer from Ana to Fede").waitFor();
    await button("Edit").click();
    await heading("Edit game");
    await missing(page.getByRole("button", { name: /^Bank/ }), "no changing the bank now");
  },

  async bankWithoutChipsLeft() {
    await startGame();
    await goToHandOver("Ana");
    await chooseBank("Beto");
    await button("Money sent").click();
    await heading("Does Ana leave with no chips?");
    assert.deepEqual((await game()).handovers, []);
    await inSheet("Money sent").click();
    await heading("Friday night");
    await see("Beto is the bank");
    assert.equal((await game()).handovers[0].amount, 5_000_000);
    assert.equal(await entry("Ana"), "Ana Left $10,000 in, $0 out");
  },

  /** What a transfer counted can't change, and the refusals say what to do. */
  async locks() {
    const id = await startGame();
    await leaveAtOnce(id, "Caro", [0, 0, 1, 5]);
    await page.reload();
    await tick("Ana sends Caro $26,000").click();
    await tick("Sent to Caro $26,000").waitFor();
    await goToHandOver("Ana");
    await fillChips(TWELVE);
    await chooseBank("Beto");
    await button("Money sent").click();
    await heading("Friday night");
    const before = await load();
    const locked = "This was recorded before Ana handed over the bank. Undo that transfer first.";

    await openPlayer("Dani");
    await sheet().getByRole("button", { name: /^Delete \$10,000/ }).click();
    await inSheet("Delete buy-in").click();
    await seeIn(locked);
    await inSheet("Cancel").click();
    await openPlayer("Caro");
    await inSheet("Undo cash-out").click();
    await inSheet("Undo cash-out").click();
    await seeIn(locked);
    await inSheet("Cancel").click();
    await tick("Sent to Caro $26,000").click();
    await inSheet("Undo").click();
    await seeIn(locked);
    await inSheet("Cancel").click();
    await noSheet();
    // Ana's cash-out goes with the transfer.
    await openPlayer("Ana");
    await seeIn("Their cash-out is part of a bank transfer.");
    await missing(inSheet("Undo cash-out"));
    // Back in the game, so the transfer can't be undone.
    await inSheet("Buy in again").click();
    await inSheet("Add $10,000").click();
    await noSheet();
    await button("Undo the transfer from Ana to Beto").click();
    await inSheet("Undo").click();
    await seeIn("Ana left or bought in again after that. Undo that first.");
    await inSheet("Cancel").click();
    await noSheet();
    assert.deepEqual((await game()).handovers, before.cash_games[0].handovers);

    // Ana gets only what is new.
    await cashOut("Ana", { Black: 1 });
    await tick("Beto sends Ana $12,000 kept before. Send $5,000 more. $5,000").click();
    await tick("Sent to Ana $12,000 of it kept as the bank. $17,000").waitFor();
  },

  /** In a closed game the transfer has no Undo, so the refusal says where it is. */
  async lockedInAClosedGame() {
    const id = await startGame();
    await leaveAtOnce(id, "Caro", [0, 0, 1, 5]);
    await send({ MarkPayoutPaid: { game: id, player: ids.Caro } });
    await page.reload();
    const handOver = async (amount) => {
      await goToHandOver("Ana");
      await fillChips(TWELVE);
      await chooseBank("Beto");
      await see(amount);
      await button("Money sent").click();
      await heading("Friday night");
    };
    await handOver("$24,000");
    await setCount(id, "Beto", [0, 0, 0, 0]);
    await setCount(id, "Dani", [0, 0, 2, 2]);
    await page.reload();
    await button("Count chips").click();
    await button("Close game").click();
    await heading("Beto pays out");

    const caro = page.getByRole("checkbox", { name: /^Caro/ });
    await caro.click();
    await alert(
      "This was recorded before Ana handed over the bank. Reopen the game and undo that transfer first.",
    );
    assert.deepEqual((await seat("Caro")).sent, [2_600_000]);

    // As it says.
    await button("Reopen game").click();
    await inSheet("Reopen game").click();
    await noSheet();
    await button("Undo the transfer from Ana to Beto").click();
    await inSheet("Undo").click();
    await noSheet();
    await tick("Sent to Caro $26,000").click();
    await inSheet("Undo").click();
    await noSheet();
    await tick("Ana sends Caro $26,000").waitFor();
    await handOver("$50,000");
    await button("Count chips").click();
    await button("Close game").click();
    await heading("Beto pays out");
    assert.ok(!(await caro.isChecked()));
  },

  /** What the texts name as the way out, followed until the game is closed. */
  async wrongCashOut() {
    const id = await startGame();
    // One blue chip was forgotten.
    await leaveAtOnce(id, "Caro", [0, 0, 0, 5]);
    await setCount(id, "Ana", [0, 0, 2, 2]);
    await setCount(id, "Beto", [0, 0, 0, 0]);
    await setCount(id, "Dani", [0, 0, 2, 2]);
    await page.reload();
    await button("Count chips").click();
    await see("$1,000 missing");
    await see(
      "Recount before closing. Or undo a wrong cash-out: go back and tap the player in the game.",
    );
    await page.goBack();
    await heading("Friday night");
    await openPlayer("Caro");
    await inSheet("Undo cash-out").click();
    await inSheet("Undo cash-out").click();
    await noSheet();
    await cashOut("Caro", CAROS);
    await button("Count chips").click();
    await see("All $50,000 match");
    await button("Close game").click();
    await heading("Ana pays out");
  },

  async wrongCashOutOnceEveryoneLeft() {
    const id = await startGame({ bank: "Eva", seats: { Ana: [TEN], Caro: [TEN] } });
    await leaveAtOnce(id, "Ana", [0, 0, 0, 2]);
    await leaveAtOnce(id, "Caro", [0, 0, 4, 1]);
    await page.reload();
    await button("Count chips").click();
    await see("$1,000 missing");
    await see(
      "Nobody is left to recount. Undo the wrong cash-out: go back and tap the player in the game.",
    );
    await page.goBack();
    await heading("Friday night");
    await openPlayer("Caro");
    await inSheet("Undo cash-out").click();
    await inSheet("Undo cash-out").click();
    await noSheet();
    await cashOut("Caro", { Black: 2 });
    await button("Count chips").click();
    await button("Close game").click();
    await heading("Eva pays out");
  },

  /** Caro came back after the wrong one, and lost chips to someone who left. */
  async wrongCashOutBeforeReturning() {
    const id = await startGame();
    await leaveAtOnce(id, "Caro", [0, 0, 0, 5]);
    await buyIn(id, "Caro");
    await leaveAtOnce(id, "Beto", [0, 0, 0, 6]);
    await setCount(id, "Ana", [0, 0, 1, 0]);
    await setCount(id, "Caro", [0, 0, 2, 0]);
    await setCount(id, "Dani", [0, 0, 1, 0]);
    await page.reload();
    await button("Count chips").click();
    await see("$1,000 missing");
    await page.goBack();
    await heading("Friday night");

    await openPlayer("Caro");
    await seeIn(/^Left at .* with \$25,000\.$/);
    await seeIn("To undo that cash-out, clear the count and delete the last buy-in first.");
    await inSheet("Clear count").click();
    await inSheet("Clear count").click();
    await noSheet();
    const deleteTheLast = async () => {
      await openPlayer("Caro");
      await seeIn("To undo that cash-out, delete the last buy-in first.");
      await sheet().getByRole("button", { name: /^Delete \$10,000/ }).last().click();
      await inSheet("Delete buy-in").click();
    };
    await deleteTheLast();
    await seeIn(
      "More would have left the table than came in. Undo another player's cash-out, or add the missing buy-in first.",
    );
    await inSheet("Cancel").click();
    await noSheet();
    await openPlayer("Beto");
    await inSheet("Undo cash-out").click();
    await inSheet("Undo cash-out").click();
    await noSheet();
    await deleteTheLast();
    await noSheet();
    await openPlayer("Caro");
    await inSheet("Undo cash-out").click();
    await inSheet("Undo cash-out").click();
    await noSheet();

    // And all of it again, now right.
    await cashOut("Caro", CAROS);
    await openPlayer("Caro");
    await inSheet("Buy in again").click();
    await inSheet("Add $10,000").click();
    await noSheet();
    await cashOut("Beto", { Black: 6 });
    await setCount(id, "Caro", [0, 0, 2, 0]);
    await page.reload();
    await button("Count chips").click();
    await see("All $60,000 match");
    await button("Close game").click();
    await heading("Ana pays out");
  },

  /** Nobody else left, so the way out is the buy-in that was deleted. */
  async wrongCashOutWithoutABuyIn() {
    const id = await startGame();
    // $40,200 instead of $10,200.
    await leaveAtOnce(id, "Beto", [2, 0, 0, 8]);
    await buyIn(id, "Beto", 700_000);
    const [danis] = (await seat("Dani")).buy_ins;
    await send({ DeleteBuyIn: { game: id, buy_in: danis.id } });
    await page.reload();
    const deleteTheLast = async () => {
      await openPlayer("Beto");
      await seeIn("To undo that cash-out, delete the last buy-in first.");
      await sheet().getByRole("button", { name: /^Delete \$7,000/ }).click();
      await inSheet("Delete buy-in").click();
    };
    await deleteTheLast();
    await seeIn("More would have left the table than came in. Add the missing buy-in first.");
    await inSheet("Cancel").click();
    await noSheet();
    assert.equal((await seat("Beto")).buy_ins.length, 3);

    // As it says.
    await button("Add money for Dani").click();
    await inSheet("Add $10,000").click();
    await noSheet();
    await deleteTheLast();
    await noSheet();
    await openPlayer("Beto");
    await inSheet("Undo cash-out").click();
    await inSheet("Undo cash-out").click();
    await noSheet();
    await cashOut("Beto", { White: 2, Black: 2 });
    await setCount(id, "Ana", [0, 0, 2, 2]);
    await setCount(id, "Caro", [0, 0, 1, 5]);
    await setCount(id, "Dani", [3, 1, 1, 0]);
    await page.reload();
    await button("Count chips").click();
    await see("All $50,000 match");
    await button("Close game").click();
    await heading("Ana pays out");
  },

  /** An old bank who came back: their cash-out goes with its transfer. */
  async wrongCashOutOfAnOldBank() {
    const id = await startGame();
    const handOver = async (from, to, chips) => {
      await goToHandOver(from);
      await fillChips(chips);
      await chooseBank(to);
      await button("Money sent").click();
      await heading("Friday night");
    };
    await handOver("Ana", "Beto", { Black: 2 });
    await handOver("Beto", "Dani", { Black: 1 });
    await buyIn(id, "Ana");
    await page.reload();
    await openPlayer("Ana");
    await seeIn("To undo that cash-out, delete the last buy-in first.");
    await sheet().getByRole("button", { name: /^Delete \$10,000/ }).last().click();
    await inSheet("Delete buy-in").click();
    await noSheet();
    await openPlayer("Ana");
    await seeIn(
      "Their cash-out is part of a bank transfer. To undo it, undo the later transfers first, then that one.",
    );
    await inSheet("Close").click();
    await noSheet();
    for (const [from, to] of [["Beto", "Dani"], ["Ana", "Beto"]]) {
      if (from === "Ana") {
        await openPlayer("Ana");
        await seeIn("Their cash-out is part of a bank transfer. To undo it, undo that transfer.");
        await inSheet("Close").click();
        await noSheet();
      }
      await button(`Undo the transfer from ${from} to ${to}`).click();
      await inSheet("Undo").click();
      await noSheet();
    }
    assert.equal(await entry("Ana"), "Ana $10,000 in");
    await handOver("Ana", "Beto", TWELVE);
    await setCount(id, "Beto", [0, 0, 3, 5]);
    await setCount(id, "Caro", [0, 0, 0, 0]);
    await setCount(id, "Dani", [0, 0, 0, 2]);
    await page.reload();
    await button("Count chips").click();
    await button("Close game").click();
    await heading("Beto pays out");
  },

  /** The wrong one can be older than the last. */
  async wrongCashOutBeforeAnother() {
    const id = await startGame();
    await leaveAtOnce(id, "Caro", [0, 0, 0, 1]);
    await buyIn(id, "Caro");
    await leaveAtOnce(id, "Caro", [0, 0, 0, 2]);
    await page.reload();
    await openPlayer("Caro");
    await seeIn(/^Left at .* with \$5,000\.$/);
    await seeIn(/^Left at .* with \$10,000\.$/);
    await seeIn("To undo an earlier cash-out, undo the last one first.");
    await inSheet("Undo cash-out").click();
    await inSheet("Undo cash-out").click();
    await noSheet();
    await openPlayer("Caro");
    await seeIn("To undo that cash-out, delete the last buy-in first.");
  },

  /** What goes back is what the new bank still has of it. */
  async undoneAfterPayments() {
    const id = await startGame();
    await leaveAtOnce(id, "Caro", [0, 0, 1, 5]);
    await page.reload();
    await goToHandOver("Ana");
    await fillChips(TWELVE);
    await chooseBank("Beto");
    await figures(["Bank holds $50,000", "Ana keeps $12,000", "Ana sends Beto $38,000"]);
    await button("Money sent").click();
    await heading("Friday night");
    await tick("Beto sends Caro $26,000").click();
    await tick("Sent to Caro $26,000").waitFor();
    const undo = button("Undo the transfer from Ana to Beto");
    await undo.click();
    await seeIn("Beto has to send the money back to Ana.");
    assert.equal(words(await sheet().locator(".figures").innerText()), "Beto sends Ana $12,000");
    await seeIn("This includes the buy-ins and payments since the transfer.");
    await inSheet("Cancel").click();
    await noSheet();

    // Dani was sent more than what was left.
    await leaveAtOnce(id, "Dani", [0, 0, 1, 2]);
    await send({ MarkPayoutPaid: { game: id, player: ids.Dani } });
    await buyIn(id, "Dani", 500_000);
    await leaveAtOnce(id, "Dani", [0, 0, 1, 1]);
    await send({ MarkPayoutPaid: { game: id, player: ids.Dani } });
    await page.reload();
    await heading("Friday night");
    await see("$0");
    await undo.click();
    await seeIn("There is no money to send back. Ana is the bank again");
    await missing(sheet().getByText("Beto sends Ana"));
    await doubleTap(page, inSheet("Undo"));
    await noSheet();
    await see("Ana is the bank");
    assert.deepEqual((await game()).handovers, []);
    assert.equal(await entry("Ana"), "Ana $10,000 in");
  },

  /** The new bank paid with its own money, so the old one owes it. */
  async undoneByAnOverpaidBank() {
    const id = await startGame();
    await goToHandOver("Ana");
    await fillChips(TWELVE);
    await chooseBank("Beto");
    await button("Money sent").click();
    await heading("Friday night");
    // Beto pays Caro $26,000 of $38,000, and Dani $16,000 with a wrong count.
    await leaveAtOnce(id, "Caro", [0, 0, 1, 5]);
    await send({ MarkPayoutPaid: { game: id, player: ids.Caro } });
    const { cash_outs } = await seat("Caro");
    await send({ UndoCashOut: { game: id, cash_out: cash_outs[0].id } });
    await leaveAtOnce(id, "Dani", [0, 0, 1, 3]);
    await send({ MarkPayoutPaid: { game: id, player: ids.Dani } });
    await page.reload();
    await see("−$4,000");
    // Caro has chips again, so nobody knows yet what has to come back.
    await see("Settled once their chips are counted.");
    await button("Undo the transfer from Ana to Beto").click();
    await seeIn("Beto paid more than they got, so Ana has to send them the rest.");
    assert.equal(words(await sheet().locator(".figures").innerText()), "Ana sends Beto $4,000");
    await inSheet("Undo").click();
    await noSheet();
    await see("Ana is the bank");
  },

  /** Money ticked as back by mistake isn't sent a second time unnoticed. */
  async cameBack() {
    const id = await startGame();
    await cashOut("Caro", CAROS);
    await tick("Ana sends Caro $26,000").click();
    await tick("Sent to Caro $26,000").waitFor();
    await openPlayer("Caro");
    await inSheet("Undo cash-out").click();
    await seeIn("The $26,000 marked as sent stays marked.");
    await inSheet("Undo cash-out").click();
    await noSheet();
    await see("Settled once their chips are counted.");
    await missing(page.getByText(/Ask for/));
    // They leave with nothing, so all of it has to come back.
    await leaveAtOnce(id, "Caro", [0, 0, 0, 0]);
    await page.reload();
    await tick("Caro sends Ana $26,000 sent before. Ask for $26,000 back. $26,000").click();
    await see("$26,000 was sent before and came back.");
    await openPlayer("Caro");
    await inSheet("Undo cash-out").click();
    await inSheet("Undo cash-out").click();
    await noSheet();
    await cashOut("Caro", CAROS);
    await tick("Ana sends Caro $26,000 was sent before and came back. $26,000").waitFor();
    // It never came back.
    await button("Undo: money came back").click();
    await heading("Undo that Caro's money came back?");
    await seeIn("Then $26,000 counts as sent to Caro, as before.");
    await inSheet("Undo").click();
    await noSheet();
    await tick("Sent to Caro $26,000").waitFor();
    await missing(page.getByRole("button", { name: /^Undo/ }));
    assert.deepEqual((await seat("Caro")).sent, [2_600_000]);

    // One notice for a tick and its undoing, gone once either is saved.
    await send({ UnmarkPayout: { game: id, player: ids.Caro, marks: 1 } });
    await page.reload();
    await changeSaves(page, { error: FULL, failures: 1 });
    await tick("Ana sends Caro $26,000").click();
    await alert("Caro's payment couldn't be marked as sent");
    await tick("Ana sends Caro $26,000").click();
    await page.getByRole("alert").waitFor({ state: "detached" });
    await tick("Sent to Caro $26,000").waitFor();
  },

  /** Paid for the final count too, and then the game is open again. */
  async reopened() {
    const id = await startGame({ seats: { Ana: [TEN], Beto: [TEN], Caro: [TEN] } });
    const count = (name, counts) =>
      send({ SetCount: { game: id, player: ids[name], counts } });
    await leaveAtOnce(id, "Caro", [0, 0, 0, 1]);
    await send({ MarkPayoutPaid: { game: id, player: ids.Caro } });
    await buyIn(id, "Caro");
    await count("Ana", [0, 0, 0, 4]);
    await count("Beto", [0, 0, 0, 1]);
    await count("Caro", [0, 0, 0, 2]);
    await send({ CloseCashGame: { game: id } });
    for (const name of ["Beto", "Caro"]) {
      await send({ MarkPayoutPaid: { game: id, player: ids[name] } });
    }
    await send({ ReopenCashGame: { game: id } });
    await page.reload();
    // Undoing leaves an older amount ticked, so it says which one goes.
    await tick("Sent to Caro $15,000").click();
    await heading("Undo $15,000 sent to Caro?");
    await seeIn("Then $5,000 counts as sent to Caro, as before.");
    await doubleTap(page, inSheet("Undo"));
    await noSheet();
    await tick("Sent to Caro $5,000").waitFor();
    await settle();
    await missing(sheet());
    assert.deepEqual((await seat("Caro")).sent, [500_000], "once");
    // Beto's goes away with its only mark.
    await tick("Sent to Beto $5,000").click();
    await seeIn("Then nothing counts as sent to Beto.");
    await inSheet("Undo").click();
    await noSheet();
    await tick("Sent to Beto $5,000").waitFor({ state: "detached" });

    await button("Count chips").click();
    await see("Counted. Left with $5,000 before.");
    await button("Close game").click();
    await see("$5,000 sent before. Send $10,000 more.");
    await missing(page.getByRole("checkbox", { name: /^Beto/, checked: true }));
  },

  /** A rebuy was forgotten. What Dani was sent isn't asked back before they are counted. */
  async rebuyInAReopenedGame() {
    const id = await startGame();
    await setCount(id, "Ana", [0, 0, 2, 2]);
    await setCount(id, "Beto", [0, 0, 0, 0]);
    await setCount(id, "Caro", [0, 0, 3, 4]);
    await setCount(id, "Dani", [0, 0, 0, 3]);
    await send({ CloseCashGame: { game: id } });
    await send({ MarkPayoutPaid: { game: id, player: ids.Dani } });
    await send({ ReopenCashGame: { game: id } });
    await page.reload();
    await tick("Sent to Dani $15,000").waitFor();
    await see("$35,000");

    // No money can be added before the count is cleared.
    await button("Add money for Dani").click();
    await inSheet("Clear count").click();
    await sheet().getByRole("heading", { name: "Dani adds money" }).waitFor();
    const says =
      "Sent to Dani Settled once their chips are counted. $15,000 Undo $15,000 sent";
    const waits = async (putIn) => {
      await see("Settled once their chips are counted.");
      assert.equal(await entry("Dani"), `Dani ${putIn} ${says}`);
      await missing(page.getByText(/Ask for/));
      await missing(page.locator("main").getByRole("checkbox"), "nothing to tick yet");
    };
    await inSheet("Close").click();
    await noSheet();
    await waits("$10,000 in");
    await see("$35,000");
    await button("Add money for Dani").click();
    await inSheet("Add $10,000").click();
    await noSheet();
    await see("$45,000");
    await waits("$20,000 in, 1 rebuy");
    assert.deepEqual((await seat("Dani")).sent, [1_500_000]);

    // It can be undone as before.
    await button("Undo $15,000 sent").click();
    await heading("Undo $15,000 sent to Dani?");
    await seeIn(
      "Only if it was marked by mistake, or the money came back. Then nothing counts as sent to Dani.",
    );
    await inSheet("Cancel").click();
    await noSheet();

    // Counted, the right sum is asked for.
    await setCount(id, "Dani", [0, 0, 4, 2]);
    await page.reload();
    await tick("Dani sends Ana $15,000 sent before. Ask for $1,000 back. $1,000").waitFor();
    await setCount(id, "Dani", [0, 0, 0, 5]);
    await page.reload();
    await tick("Sent to Dani $15,000").waitFor();
    await button("Count chips").click();
    await button("Close game").click();
    await heading("Ana pays out");
    await see("$15,000 sent before. Send $10,000 more.");
  },

  /** The amount changes while the question about no chips covers it. */
  async changedWhileAsking() {
    const id = await startGame();
    await leaveAtOnce(id, "Caro", [0, 0, 1, 5]);
    await page.reload();
    await tick("Ana sends Caro $26,000").waitFor();
    await changeSaves(page, { delay: 6_000 });
    await tick("Ana sends Caro $26,000").click();
    await goToHandOver("Ana");
    await chooseBank("Beto");
    await figures(["Bank holds $50,000", "Ana keeps $0", "Ana sends Beto $50,000"]);
    await button("Money sent").click();
    await heading("Does Ana leave with no chips?");
    // Behind the sheet.
    const sum = page.locator("main .actions .figures");
    await sum.getByText("$24,000", { exact: true }).waitFor();
    await changeSaves(page, {});
    await inSheet("Money sent").click();
    await noSheet();
    await alert("The amount has changed in the meantime.");
    await see("It was $50,000 when you tapped Money sent.");
    await figures(["Bank holds $24,000", "Ana keeps $0", "Ana sends Beto $24,000"]);
    assert.deepEqual((await game()).handovers, []);
    await button("Money sent").click();
    await heading("Does Ana leave with no chips?");
    await inSheet("Money sent").click();
    await heading("Friday night");
    await see("Beto is the bank");
    const { handovers } = await game();
    assert.deepEqual([handovers.length, handovers[0].amount], [1, 2_400_000]);
  },

  /** Twelve players with the longest names and large sums, on a small screen too. */
  async longList() {
    const long = (n) => `Maximiliana Fernanda Ruiz de ${String.fromCharCode(65 + n)}`;
    const BIG = 100_000_000_000;
    const names = Array.from({ length: 12 }, (_, n) => long(n));
    for (const name of names) {
      assert.equal(name.length, 30);
      await send({ AddPlayer: { id: randomUUID(), name } });
    }
    const id = await startGame({
      bank: names[0],
      seats: Object.fromEntries(names.map((name) => [name, [BIG]])),
    });
    const wide = async (where) => {
      const { over, small } = await page.evaluate(() => {
        const root = document.querySelector("dialog") ?? document.querySelector("main");
        const over = [root, ...root.querySelectorAll("*")]
          .filter((e) => !e.closest(".unseen") && e.getBoundingClientRect().right > innerWidth + 0.5)
          .map((e) => e.outerHTML.slice(0, 80));
        const small = [...root.querySelectorAll("button, .tick, select, input:not([type=checkbox])")]
          .filter((e) => e.getBoundingClientRect().height < 47.5)
          .map((e) => e.outerHTML.slice(0, 80));
        return { over, small };
      });
      assert.deepEqual([over, small], [[], []], where);
    };
    const bank = async () => nameOf((await game()).bank);
    // Too many chips to count with these, but no more than there may be.
    const half = [0, 0, 0, 100_000];
    await leaveAtOnce(id, names[10], half);
    await leaveAtOnce(id, names[11], half);
    await send({ MarkPayoutPaid: { game: id, player: ids[names[10]] } });
    await page.reload();
    await heading("Friday night");
    await wide("the game");
    await goToCashOut(names[9]);
    await field("Black chips").fill("100000");
    await figures(["Chips counted $500,000,000", `${names[0]} sends ${names[9]} $500,000,000`]);
    await wide("cashing out");
    await button("Cash out").click();
    await heading("Friday night");
    // What to do next is in view.
    await settle();
    const next = tick(`${names[0]} sends ${names[9]} $500,000,000`);
    const { top, bottom, actions } = await next.evaluate((box) => {
      const { top, bottom } = box.getBoundingClientRect();
      return { top, bottom, actions: document.querySelector(".actions").getBoundingClientRect().top };
    });
    assert.ok(top >= 0 && bottom <= actions, `${top} to ${bottom}, over ${actions}`);

    for (const to of [names[1], names[2], names[3]]) {
      const from = await bank();
      await goToHandOver(from);
      await field("Black chips").fill("1");
      await chooseBank(to);
      await wide("the transfer");
      await button("Money sent").click();
      await heading("Friday night");
    }
    await wide("the game with transfers");
    assert.equal((await game()).handovers.length, 3);
    await button(`Undo the transfer from ${names[2]} to ${names[3]}`).click();
    await wide("undoing a transfer");
    await inSheet("Cancel").click();
    await noSheet();
  },
};

const cleanUp = () => android.shell(`rm -f ${DOWNLOADS}/poker-tracker-*.json`);

const chosen = process.argv.slice(2);
try {
  await cleanUp();
  for (const name of chosen.length ? chosen : Object.keys(cases)) {
    const { players, cash_games } = await load();
    for (const { id } of cash_games) await send({ DeleteCashGame: { game: id } });
    for (const { id } of players) await send({ DeletePlayer: { id } });
    for (const name of ["Ana", "Beto", "Caro", "Dani", "Eva"]) {
      await send({ AddPlayer: { id: randomUUID(), name } });
    }
    await page.goto(HOME);
    await heading("Games");
    await cases[name]();
    console.log(`cash-out: ${name} passed`);
  }
  await cleanUp();
  await closeApp({ device, page });
  console.log("cash-out: passed");
} catch (error) {
  // First, since disconnecting can hang.
  console.error(error);
  process.exitCode = 1;
  await cleanUp();
  await disconnect(device);
}
