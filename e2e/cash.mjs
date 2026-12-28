// Cash games: a whole night through the screens, then what can go wrong at the
// table. Give the names of cases to run only those.
import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";

import {
  changeSaves,
  closeApp,
  doubleTap,
  forceStop,
  keyboardIsOpen,
  openApp,
} from "./device.mjs";

const SLOW = 600;
/** Buttons that record or close something ignore taps for a moment at first. */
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

async function press(target) {
  await target.waitFor();
  await page.waitForTimeout(SETTLE);
  await target.click();
}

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
  await device.close();
  ({ device, page } = await openApp({ fresh: false }));
}

/** Records `typed`, or the usual amount, for a player on the game screen. */
async function addMoney(name, typed, shown = "$10,000") {
  await button(`Add money for ${name}`).click();
  if (typed) await amount().fill(typed);
  await press(inSheet(`Add ${shown}`));
  await noSheet();
}

/** Counts one player from the overview, which comes back. */
async function count(name, counts) {
  await link(new RegExp(`^${name}`)).click();
  await heading(`${name}'s chips`);
  for (const [color, number] of Object.entries(counts)) await chips(color).fill(String(number));
  await press(button("Save count"));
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
  await page.reload();
  await link(new RegExp(name)).click();
  await heading(name);
}

const TEN = 1_000_000;
const ALL_IN = { Ana: [TEN], Beto: [TEN, TEN], Caro: [TEN], Dani: [TEN] };

/** Every case starts on Games, with Ana, Beto, Caro and Dani and no games. */
const cases = {
  async friday() {
    await press(button("New game"));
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
    await press(button("Start game"));
    await see("Choose who holds the money.");
    await field("Bank").selectOption({ label: "Ana" });
    assert.equal(await page.getByText("Choose who holds the money.").count(), 0);
    await press(button("Start game"));
    await heading("Friday night");
    await see("Ana is the bank");

    // Dani arrives late.
    await press(button("Add player"));
    await inSheet("Dani").click();
    await noSheet();

    await button("Add money for Ana").click();
    await amount().fill("10.000");
    await sheet().getByText("Hand over chips worth $10,000").waitFor();
    await press(inSheet("Add $10,000"));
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

    await press(button("Count chips"));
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
    await press(button("Save count"));
    await page.getByRole("alert").waitFor();
    await chips("Red").fill("6");
    // The keyboard's "next" key.
    await chips("Red").press("Enter");
    assert.ok(await chips("Blue").evaluate((field) => field === document.activeElement));
    await see("$12,000");
    await press(button("Save count"));
    await see("All $50,000 match");
    await press(button("Close game"));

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
    await press(button("Reopen game"));
    await sheet().getByText("leaves the results").waitFor();
    await page.waitForTimeout(600);
    await inSheet("Reopen game").click();
    await see("Ana is the bank");
    await see("$10,000 in, counted $26,000");
    await press(button("Count chips"));
    await press(button("Close game"));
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
      await addTwice(wait);
      await page.waitForTimeout(200);
      await sheet().waitFor();
      await inSheet("Close").click();
      await noSheet();
    }
    assert.deepEqual(await buyIns(), ALL_IN, "nothing recorded");
    await addTwice(350);
    await noSheet();
    assert.equal((await buyIns()).Beto.length, 3, "a second tap that is meant counts");
  },

  async doubleTapOnConfirm() {
    await startGame({ seats: { Ana: [], Beto: [] } });
    for (const [name, delay, gap] of [["Ana", 0, 120], ["Beto", SLOW, 120], ["Beto", SLOW, 400]]) {
      await changeSaves(page, { delay });
      const before = (await buyIns())[name].length;
      await button(`Add money for ${name}`).click();
      await page.waitForTimeout(SETTLE);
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
    await press(inSheet("Add $7,000"));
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
    await press(inSheet("Add money"));
    await sheet().getByRole("alert").waitFor();
    await amount().fill("");
    await press(inSheet("Add money"));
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
    await button("Beto $20,000 in, 1 rebuy").click();
    // A double tap must not save an empty count on the next screen.
    await page.waitForTimeout(SETTLE);
    await doubleTap(page, inSheet("Cash out"));
    await heading("Beto's chips");
    await page.waitForTimeout(SETTLE);
    assert.equal((await game()).seats[1].count, null);
    await chips("Black").fill("3");
    // Neither may one on "Save count" do anything there.
    await doubleTap(page, button("Save count"));
    await heading("Count the chips");
    await page.goBack();
    await heading("Friday night");
    await see("$20,000 in, counted $15,000");

    // No rebuy until the count is cleared. Then it goes on to the rebuy.
    await button("Add money for Beto").click();
    await sheet().getByRole("heading", { name: "Beto is already counted" }).waitFor();
    await page.waitForTimeout(600);
    await inSheet("Clear count").click();
    await sheet().getByRole("heading", { name: "Beto adds money" }).waitFor();
    await press(inSheet("Add $10,000"));
    await noSheet();
    await see("$30,000 in, 2 rebuys");
    assert.equal((await game()).seats[1].count, null);
  },

  async clearCount() {
    await startGame({ seats: ALL_IN, counts: { Dani: [0, 0, 0, 1] } });
    await button("Dani $10,000 in, counted $5,000").click();
    assert.equal(await sheet().getByRole("button", { name: /^Delete/ }).count(), 0);
    await inSheet("Clear count").click();
    await page.waitForTimeout(600);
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
    await page.waitForTimeout(600);
    await inSheet("Delete buy-in").click();
    await noSheet();
    await see("$40,000");
    assert.deepEqual((await buyIns()).Dani, []);

    await button("Dani No money in yet").click();
    await press(inSheet("Remove from game"));
    await noSheet();
    assert.deepEqual(Object.keys(await buyIns()), ["Ana", "Beto", "Caro"]);
  },

  async closingByMistake() {
    // Everyone but Dani is counted, and Dani's count will make it match.
    const counts = { Ana: [0, 0, 2, 2], Beto: [0, 0, 0, 0], Caro: [0, 0, 1, 5] };
    await startGame({ seats: ALL_IN, counts });
    await press(button("Count chips"));
    await link(/^Dani/).click();
    await chips("Blue").fill("2");
    await chips("Black").fill("2");
    await page.waitForTimeout(SETTLE);
    await doubleTap(page, button("Save count"));
    await see("All $50,000 match");
    await page.waitForTimeout(SETTLE);
    assert.equal((await game()).closed, false);
    await page.goBack();
    await heading("Friday night");
    await page.waitForTimeout(SETTLE);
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
    await press(button("Count chips"));
    await link(/^Dani/).click();
    await chips("Black").fill("2");
    await changeSaves(page, { delay: SLOW });
    await press(button("Save count"));
    await page.goBack();
    await heading("Count the chips");
    await page.waitForTimeout(SLOW + 300);
    await heading("Count the chips");
    await see("$10,000 counted so far.", false);
  },

  async bankThatDoesNotPlay() {
    await startGame({
      name: "Pizza night",
      bank: "Ana",
      seats: { Beto: [TEN], Caro: [TEN] },
      counts: { Beto: [0, 0, 0, 0], Caro: [0, 0, 0, 4] },
    });
    await press(button("Count chips"));
    await press(button("Close game"));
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
    await sheet().getByLabel("Bank").selectOption({ label: "Caro" });
    await inSheet("Save").click();
    await noSheet();
    await button("Usual buy-in $10,000").click();
    await sheet().getByLabel("Usual buy-in").fill("5000");
    await inSheet("Save").click();
    await noSheet();
    await page.getByLabel("White value").fill("500");
    await see("Not saved yet.");
    await press(button("Save chips"));
    await see("Chips saved.");
    await page.goBack();
    await heading("24 Dec");
    await see("Caro is the bank");
    await addMoney("Ana", undefined, "$5,000");
    const saved = await game();
    assert.equal(saved.name, null);
    assert.equal(saved.chip_set[0].value, 50_000);
    await button("Edit").click();
    await see("Chip values can't change once someone has bought in. Delete the buy-ins first.");
    assert.equal(await button("Save chips").count(), 0);
  },

  async deleteGame() {
    await startGame({ seats: ALL_IN });
    await button("Edit").click();
    await button("Delete game").click();
    await sheet().getByRole("heading", { name: "Delete Friday night?" }).waitFor();
    await page.waitForTimeout(600);
    await inSheet("Delete game").click();
    await heading("Games");
    await see("No games yet");
    assert.equal((await load()).cash_games.length, 0);
    // An address without a game, as only a fault could lead to.
    await page.evaluate(() => {
      const away = document.createElement("a");
      away.href = "/cash/00000000-0000-0000-0000-000000000000";
      document.body.append(away);
      away.click();
      away.remove();
    });
    await see("This game isn't here");
    await press(button("Go to Games"));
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
    await page.goto("http://tauri.localhost/");
    await heading("Games");
    await cases[name]();
    console.log(`cash: ${name} passed`);
  }
  await closeApp({ device, page });
  console.log("cash: passed");
} catch (error) {
  await device.close();
  throw error;
}
