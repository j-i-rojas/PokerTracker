// Cash tourneys and the page of each player. Give the names of cases to run
// only those.
import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";

import { changeSaves, closeApp, disconnect, doubleTap, openApp } from "./device.mjs";

const HOME = "http://tauri.localhost/";
const SLOW = 1_000;
/** Presses are ignored for a moment after something opens or closes. */
const SETTLE = 400;
/** Dates of this year are shown without it. */
const YEAR = new Date().getFullYear();
const { device, page } = await openApp({ fresh: true });

const sheet = () => page.getByRole("dialog");
const button = (name) => page.getByRole("button", { name, exact: true });
const inSheet = (name) => sheet().getByRole("button", { name, exact: true });
const link = (name) => page.getByRole("link", { name });
const goTo = (name) => page.getByRole("link", { name, exact: true }).click();
const heading = (name) => page.getByRole("heading", { name, exact: true }).waitFor();
const see = (text, exact = true) => page.getByText(text, { exact }).first().waitFor();
const missing = async (text) => assert.equal(await page.getByText(text).count(), 0, text);
const noSheet = () => sheet().waitFor({ state: "detached" });
const settle = () => page.waitForTimeout(SETTLE);

const load = () =>
  page.evaluate(() => (window.realInvoke ?? window.__TAURI__.core.invoke)("load"));

const send = (action) =>
  page.evaluate(
    (action) => (window.realInvoke ?? window.__TAURI__.core.invoke)("apply", { action }),
    action,
  );

/** The texts of the rows of the card at `at`. */
async function rows(at) {
  const texts = await page.locator("main .card").nth(at).locator(".row").allInnerTexts();
  return texts.map((text) => text.replace(/\s+/g, " ").trim());
}

/** Waits until the rows of the card at `at` are `expected`. */
async function seeRows(at, expected) {
  for (let tries = 0; tries < 30; tries++) {
    if (JSON.stringify(await rows(at)) === JSON.stringify(expected)) return;
    await page.waitForTimeout(100);
  }
  assert.deepEqual(await rows(at), expected);
}

/** The name of the tourney that each game is in, by the name of the game. */
async function tourneys() {
  const { cash_games, cash_tourneys } = await load();
  const name = (id) => cash_tourneys.find((tourney) => tourney.id === id)?.name ?? null;
  return Object.fromEntries(cash_games.map((game) => [game.name, name(game.tourney)]));
}

/** Makes a tourney without the screens. */
async function makeTourney(name) {
  const id = randomUUID();
  await send({ CreateCashTourney: { id, name } });
  return id;
}

/**
 * Makes a game without the screens. `seats` has what each player put in and
 * took out, in dollars, such as `{ Ana: [100, 200] }`.
 */
async function makeGame(name, day, seats, { tourney = null, open = false } = {}) {
  const { players, settings } = await load();
  const id = (name) => players.find((player) => player.name === name).id;
  const game = randomUUID();
  await send({
    CreateCashGame: {
      id: game,
      date: `${YEAR}-${day}`,
      name,
      bank: id("Ana"),
      tourney,
      chip_set: settings.chip_set,
      usual_buy_in: settings.usual_buy_in,
      players: Object.keys(seats).map(id),
    },
  });
  for (const [name, [paid, got]] of Object.entries(seats)) {
    const player = id(name);
    await send({ AddBuyIn: { game, player, buy_in: randomUUID(), amount: paid * 100 } });
    await send({ SetCount: { game, player, counts: [got / 100, 0, 0, 0] } });
  }
  if (!open) await send({ CloseCashGame: { game } });
  return game;
}

const FRIDAY = {
  Ana: [10_000, 12_000],
  Beto: [20_000, 0],
  Caro: [10_000, 26_000],
  Dani: [10_000, 12_000],
};

/** Shows what was made without the screens. */
async function openTourney(name) {
  await page.goto(HOME);
  await goTo("Tourneys");
  await heading("Tourneys");
  await link(new RegExp(name)).click();
  await heading(name);
}

/** Goes to an address that no part of the app leads to. */
async function visit(path) {
  await settle();
  await page.evaluate((path) => {
    const away = document.createElement("a");
    away.href = path;
    document.body.append(away);
    away.click();
    away.remove();
  }, path);
}

/** Every case starts on Games, with Ana, Beto, Caro and Dani and nothing else. */
const cases = {
  async summer() {
    await makeGame("Friday night", "06-05", FRIDAY);
    await page.goto(HOME);
    await goTo("Tourneys");
    await see("No tourneys yet");
    await button("New tourney").click();
    await inSheet("Cash tourney").click();
    await sheet().getByLabel("Name").fill("Summer 2027");
    await inSheet("Create tourney").click();
    await heading("Summer 2027");
    await see("Cash tourney, 0 games");
    await see("No games here yet");

    // A game that was already played.
    await button("Add a game").click();
    await inSheet("Existing game").click();
    await inSheet("Friday night 5 Jun").click();
    await noSheet();
    await see("Cash tourney, 1 game");
    await see("Caro leads with");
    await seeRows(1, [
      "1 Caro 1 game +$16,000",
      "2 Ana 1 game +$2,000",
      "3 Dani 1 game +$2,000",
      "4 Beto 1 game −$20,000",
    ]);

    // A new game, already in the tourney. Back leads here, not to the form.
    await button("Add a game").click();
    await inSheet("New game").click();
    await heading("New cash game");
    const chosen = page.getByLabel("Cash tourney (optional)").locator("option:checked");
    assert.equal(await chosen.innerText(), "Summer 2027");
    await page.getByLabel("Name (optional)").fill("Pool night");
    await page.getByLabel("Bank").selectOption({ label: "Beto" });
    for (const name of ["Beto", "Caro"]) await page.getByRole("checkbox", { name }).check();
    await button("Start game").click();
    await heading("Pool night");
    await see("Cash tourney: Summer 2027");
    await page.goBack();
    await heading("Summer 2027");

    // It is listed, but only counts once it is closed.
    await see("Cash tourney, 2 games");
    await see("Open games count once they are closed.");
    assert.equal((await rows(1))[0], "1 Caro 1 game +$16,000");
    await link(/^Pool night.*Open/).click();
    for (const name of ["Beto", "Caro"]) {
      await button(`Add money for ${name}`).click();
      await inSheet("Add $10,000").click();
      await noSheet();
    }
    await button("Count chips").click();
    for (const [name, black] of [["Beto", "4"], ["Caro", "0"]]) {
      await link(new RegExp(`^${name}`)).click();
      await page.getByLabel("Black chips").fill(black);
      await button("Save count").click();
      await heading("Count the chips");
    }
    await button("Close game").click();
    await heading("Beto pays out");
    await see("Cash tourney: Summer 2027");
    await page.goBack();
    await heading("Summer 2027");
    await missing("Open games count once they are closed.");
    await seeRows(1, [
      "1 Caro 2 games +$6,000",
      "2 Ana 1 game +$2,000",
      "3 Dani 1 game +$2,000",
      "4 Beto 2 games −$10,000",
    ]);

    // Friday leaves, from its own screens although it is closed.
    await link(/^Friday night/).click();
    await heading("Ana pays out");
    await button("Edit").click();
    await button("Cash tourney Summer 2027").click();
    await sheet().getByLabel("Cash tourney (optional)").selectOption({ label: "None" });
    await inSheet("Save").click();
    await noSheet();
    await button("Cash tourney None").waitFor();
    await page.goBack();
    await heading("Ana pays out");
    await missing("Cash tourney: Summer 2027");
    await page.goBack();
    await heading("Summer 2027");
    await seeRows(1, ["1 Beto 1 game +$10,000", "2 Caro 1 game −$10,000"]);

    // The tourney goes, the games stay.
    await button("Edit").click();
    await inSheet("Delete tourney").click();
    await sheet().getByText("Its games are kept", { exact: false }).waitFor();
    await inSheet("Delete tourney").click();
    await heading("Tourneys");
    await see("No tourneys yet");
    await goTo("Games");
    await link(/^Friday night/).waitFor();
    await link(/^Pool night/).waitFor();

    // The page of a player.
    await goTo("Players");
    await link(/^1 Caro/).click();
    await heading("Caro");
    await see("+$6,000");
    await seeRows(1, [
      "Games played 2",
      "Total in $20,000",
      "Total out $26,000",
      "Best night Friday night, 5 Jun +$16,000",
      `Worst night Pool night, ${await today()} −$10,000`,
    ]);
    await seeRows(2, [
      `Pool night ${await today()} −$10,000`,
      "Friday night 5 Jun +$16,000",
    ]);
    await link(/^Friday night/).click();
    await heading("Ana pays out");
    await page.goBack();
    await heading("Caro");
  },

  async stats() {
    const summer = await makeTourney("Summer");
    await makeGame("Friday night", "06-05", FRIDAY, { tourney: summer, open: true });
    await openTourney("Summer");
    const tab = (name) => page.getByRole("radio", { name, exact: true });
    // Nothing counts yet.
    await see("Open games count once they are closed.");
    assert.equal(await tab("Stats").count(), 0);

    const { cash_games } = await load();
    await send({ CloseCashGame: { game: cash_games[0].id } });
    // Caro misses this one, and Beto comes back from −$20,000 to $4,000.
    const pool = { Ana: [10_000, 0], Beto: [10_000, 34_000], Dani: [20_000, 6_000] };
    await makeGame("Pool night", "06-12", pool, { tourney: summer });
    await makeGame("Other night", "06-13", FRIDAY);
    await openTourney("Summer");
    await tab("Stats").check();
    await see("Winnings by game");
    await missing("Add a game");
    // The card before has the choice of the running total, and the next the chart.
    await see("After game 2: Pool night, 12 Jun");
    await seeRows(2, ["Caro +$16,000", "Beto +$4,000", "Ana −$8,000", "Dani −$12,000"]);
    // Caro has no dot for the night they missed, and the line there is dashed.
    const lines = async () => [
      await page.locator(".chart polyline:not(.away)").count(),
      await page.locator(".chart polyline.away").count(),
    ];
    assert.deepEqual(await lines(), [3, 1]);
    assert.equal(await page.locator(".chart circle").count(), 7);

    await page.getByRole("radio", { name: "Each night" }).check();
    await see("Game 2: Pool night, 12 Jun");
    await seeRows(2, ["Beto +$24,000", "Ana −$10,000", "Dani −$14,000", "Caro Didn't play"]);
    // Caro never came back, so the line ends, and only a dash is beside the name.
    assert.deepEqual(await lines(), [3, 0]);
    const dash = (at) =>
      page.locator(".chart .lead").nth(at).evaluate((one) => one.x2.baseVal.value - one.x1.baseVal.value);
    for (let at = 0; at < 4; at++) assert.ok((await dash(at)) <= 24, `name line ${at} is short`);
    await button("Previous game").click();
    await see("Game 1: Friday night, 5 Jun");
    assert.equal((await rows(2))[0], "Caro +$16,000");
    assert.ok(await button("Previous game").isDisabled());
    await page.locator('.chart [data-night="2"]').click();
    await see("Game 2: Pool night, 12 Jun");
    assert.ok(await button("Next game").isDisabled());

    await button("Beto").click();
    await seeRows(2, ["Ana −$10,000", "Dani −$14,000", "Caro Didn't play"]);
    assert.deepEqual(await lines(), [2, 0]);
    await button("Beto").click();
    assert.equal((await rows(2))[0], "Beto +$24,000");

    const awards = await page.locator(".award").allInnerTexts();
    assert.deepEqual(awards.map((text) => text.replace(/\s+/g, " ").trim()), [
      "Best night Beto +$24,000 12 Jun",
      "Worst night Beto −$20,000, 5 Jun",
      "Most nights won 4 players 1 night each",
      "Biggest comeback Beto From −$20,000 after game 1 to +$4,000 after game 2",
    ]);

    // Once Caro is back, the way there from their last game is dashed.
    await makeGame("Late night", "06-19", FRIDAY, { tourney: summer });
    await openTourney("Summer");
    await tab("Stats").check();
    await page.getByRole("radio", { name: "Each night" }).check();
    await see("Game 3: Late night, 19 Jun");
    assert.deepEqual(await lines(), [3, 1]);
    await page.getByRole("radio", { name: "Running total" }).check();
    await see("After game 3: Late night, 19 Jun");
    assert.deepEqual(await lines(), [4, 1]);

    await tab("Board").check();
    await see("Caro leads with");
    await button("Add a game").waitFor();
  },

  async statsOfMany() {
    const names = ["Eva", "Fede", "Gabi", "Maximiliano José de la Fuente"];
    for (const name of names) await send({ AddPlayer: { id: randomUUID(), name } });
    const summer = await makeTourney("Summer");
    const everyone = ["Ana", "Beto", "Caro", "Dani", ...names];
    // The later in the list, the more they win.
    const seats = everyone.map((name, at) => [name, [10_000, 3_000 + at * 2_000]]);
    await makeGame("Big night", "06-05", Object.fromEntries(seats), { tourney: summer });
    await openTourney("Summer");
    await page.getByRole("radio", { name: "Stats" }).check();
    await see("The chart fits 6 players. Take one off to add another.");
    assert.equal(await page.locator(".chart circle").count(), 6);
    assert.ok(await button("Ana").isDisabled());
    const color = (name) =>
      button(name).locator(".swatch").evaluate((one) => getComputedStyle(one).backgroundColor);
    const before = await color("Fede");
    await button("Dani").click();
    await button("Ana").click();
    await see("−$7,000");
    assert.equal(await color("Fede"), before, "the others keep their colors");
    assert.ok(await button("Dani").isDisabled());
    const wide = await page.evaluate(() => document.querySelector("main").scrollWidth - innerWidth);
    assert.ok(wide <= 0, "nothing is wider than the screen");
  },

  async list() {
    const winter = await makeTourney("Winter");
    await makeTourney("Spring");
    const autumn = await makeTourney("Autumn");
    await makeGame("Friday night", "06-05", FRIDAY, { tourney: winter });
    await makeGame("Even night", "06-06", { Ana: [100, 100] }, { tourney: autumn });
    await page.goto(HOME);
    await goTo("Tourneys");
    const cards = await page.locator("main .card").allInnerTexts();
    assert.deepEqual(cards.map((text) => text.replace(/\s+/g, " ").trim()), [
      "Autumn 1 game Nobody is ahead",
      "Spring 0 games No results yet",
      "Winter 1 game Caro leads with +$16,000",
    ]);
  },

  async moveFromAnother() {
    const winter = await makeTourney("Winter");
    const summer = await makeTourney("Summer");
    await makeGame("Friday night", "06-05", FRIDAY, { tourney: winter });
    await makeGame("Beach night", "07-05", FRIDAY, { tourney: summer });
    await makeGame("Old night", "01-05", FRIDAY);
    await makeGame("Late night", "08-05", FRIDAY, { open: true });
    await openTourney("Summer");
    await button("Add a game").click();
    await inSheet("Existing game").click();
    await sheet().getByRole("heading", { name: "Choose a game" }).waitFor();
    const listed = await sheet().locator(".row").allInnerTexts();
    assert.deepEqual(listed.map((text) => text.replace(/\s+/g, " ").trim()), [
      "Late night 5 Aug Open",
      "Friday night 5 Jun, in Winter",
      "Old night 5 Jan",
    ]);

    // It asks, and can be left as it was.
    await inSheet("Friday night 5 Jun, in Winter").click();
    await sheet().getByRole("heading", { name: "Move Friday night?" }).waitFor();
    await inSheet("Cancel").click();
    await noSheet();
    assert.equal((await tourneys())["Friday night"], "Winter");
    await button("Add a game").click();
    await inSheet("Existing game").click();
    await inSheet("Friday night 5 Jun, in Winter").click();
    await inSheet("Move game").click();
    await noSheet();
    await see("Cash tourney, 2 games");
    await see("+$32,000");
    assert.equal((await tourneys())["Friday night"], "Summer");
    const { cash_games } = await load();
    assert.equal(cash_games[0].date, `${YEAR}-06-05`, "the rest of the game stays");
    await page.goBack();
    await link(/^Winter 0 games/).waitFor();
  },

  async nothingToAdd() {
    const summer = await makeTourney("Summer");
    await makeGame("Friday night", "06-05", FRIDAY, { tourney: summer });
    await openTourney("Summer");
    await button("Add a game").click();
    await inSheet("Existing game").click();
    await sheet().getByText("There are no other cash games.").waitFor();
    await inSheet("New game").click();
    await heading("New cash game");
    // Leaving the form without starting anything.
    await page.goBack();
    await heading("Summer");
    assert.equal(await sheet().count(), 0);
  },

  async editOpenGame() {
    const winter = await makeTourney("Winter");
    await makeTourney("Summer");
    await makeGame("Friday night", "06-05", FRIDAY, { tourney: winter, open: true });
    await page.goto(HOME);
    await link(/Friday night/).click();
    await see("Cash tourney: Winter");
    await button("Edit").click();
    await button("Cash tourney Winter").click();
    await sheet().getByLabel("Cash tourney (optional)").selectOption({ label: "Summer" });
    await inSheet("Save").click();
    await noSheet();
    assert.deepEqual(await tourneys(), { "Friday night": "Summer" });
    // Changing its name leaves it where it is.
    await button("Name and date Friday night, 5 Jun").click();
    await sheet().getByLabel("Name (optional)").fill("Saturday night");
    await inSheet("Save").click();
    await noSheet();
    assert.deepEqual(await tourneys(), { "Saturday night": "Summer" });

    // From Games, no tourney is chosen.
    await page.goto(HOME);
    await button("New game").click();
    await inSheet("Cash game").click();
    const chosen = page.getByLabel("Cash tourney (optional)").locator("option:checked");
    assert.equal(await chosen.innerText(), "None");
  },

  async editsKeepEachOther() {
    const winter = await makeTourney("Winter");
    await makeTourney("Summer");
    await makeGame("Friday night", "06-05", FRIDAY, { tourney: winter });
    await page.goto(HOME);
    await link(/^Friday night/).click();
    await button("Edit").click();
    const rename = async (name) => {
      await button(/^Name and date/).click();
      await sheet().getByLabel("Name (optional)").fill(name);
    };
    const move = async (tourney) => {
      await button(/^Cash tourney/).click();
      await sheet().getByLabel("Cash tourney (optional)").selectOption({ label: tourney });
    };
    const saveAndClose = async () => {
      await inSheet("Save").click();
      await inSheet("Close").click();
    };
    const save = async () => {
      await inSheet("Save").click();
      await noSheet();
    };

    // The second sheet opens before the first change is saved.
    await changeSaves(page, { delay: 2_500 });
    await rename("Saturday night");
    await saveAndClose();
    await move("Summer");
    await page.waitForTimeout(3_000);
    await save();
    assert.deepEqual(await tourneys(), { "Saturday night": "Summer" });

    await move("Winter");
    await saveAndClose();
    await rename("Sunday night");
    await page.waitForTimeout(3_000);
    await save();
    assert.deepEqual(await tourneys(), { "Sunday night": "Winter" });

    // Nor does adding it to a tourney bring the old name back.
    await changeSaves(page, { delay: 8_000 });
    await rename("Monday night");
    await saveAndClose();
    await page.goBack();
    await page.goBack();
    await goTo("Tourneys");
    await link(/^Summer/).click();
    await button("Add a game").click();
    await inSheet("Existing game").click();
    await inSheet("Sunday night 5 Jun, in Winter").click();
    await page.waitForTimeout(8_000);
    await inSheet("Move game").click();
    await noSheet();
    assert.deepEqual(await tourneys(), { "Monday night": "Summer" });
  },

  async deletedWhileShown() {
    const summer = await makeTourney("Summer");
    await makeGame("Friday night", "06-05", { Ana: [100, 100] }, { tourney: summer });
    await openTourney("Summer");
    await changeSaves(page, { delay: 2_000 });
    // Cancelling doesn't stop a delete that is already being saved.
    await button("Edit").click();
    await inSheet("Delete tourney").click();
    await inSheet("Delete tourney").click();
    await inSheet("Cancel").click();
    await noSheet();
    await see("This tourney isn't here");
    await button("Go to Tourneys").click();
    await heading("Tourneys");

    await goTo("Games");
    await link(/^Friday night/).click();
    await button("Edit").click();
    await button("Delete game").click();
    await inSheet("Delete game").click();
    await inSheet("Cancel").click();
    await see("This game isn't here");
    await button("Go to Games").click();
    await heading("Games");

    await goTo("Players");
    await changeSaves(page, { delay: 3_000 });
    await button("Edit Dani").click();
    await inSheet("Delete player").click();
    await inSheet("Delete player").click();
    await inSheet("Cancel").click();
    await noSheet();
    await link(/^Dani/).click();
    await heading("Dani");
    await see("This player isn't here");
  },

  async deletedOnPurpose() {
    // The page goes away without saying first that it isn't here.
    const summer = await makeTourney("Summer");
    await makeGame("Friday night", "06-05", FRIDAY, { tourney: summer });
    await openTourney("Summer");
    await page.evaluate(() => {
      window.flashed = false;
      const look = () => (window.flashed ||= document.body.textContent.includes("isn't here"));
      new MutationObserver(look).observe(document.body, { childList: true, subtree: true });
    });
    await button("Edit").click();
    await inSheet("Delete tourney").click();
    await inSheet("Delete tourney").click();
    await heading("Tourneys");
    await goTo("Games");
    await link(/^Friday night/).click();
    await button("Edit").click();
    await button("Delete game").click();
    await inSheet("Delete game").click();
    await heading("Games");
    assert.equal(await page.evaluate(() => window.flashed), false);
  },

  async names() {
    await makeTourney("Summer");
    await openTourney("Summer");
    await button("Edit").click();
    const name = sheet().getByLabel("Name");
    assert.equal(await name.inputValue(), "Summer");
    await name.fill("  ");
    await inSheet("Save name").click();
    await sheet().getByRole("alert").getByText("Type a name of 1 to 30 characters.").waitFor();
    await name.fill("Autumn");
    await inSheet("Save name").click();
    await noSheet();
    await heading("Autumn");
    await page.goBack();
    await link(/^Autumn 0 games/).waitFor();

    // A new one needs a name too, and what was typed survives a failure.
    await button("New tourney").click();
    await inSheet("Cash tourney").click();
    await inSheet("Create tourney").click();
    await sheet().getByRole("alert").waitFor();
    await changeSaves(page, { error: { Storage: "disk_full" }, failures: 1 });
    await sheet().getByLabel("Name").fill("Winter");
    await inSheet("Create tourney").click();
    await sheet().getByText("The phone is full", { exact: false }).waitFor();
    assert.equal(await sheet().getByLabel("Name").inputValue(), "Winter");
    await inSheet("Create tourney").click();
    await heading("Winter");
  },

  async hiddenPlayer() {
    const summer = await makeTourney("Summer");
    await makeGame("Friday night", "06-05", FRIDAY, { tourney: summer });
    const { players } = await load();
    const caro = players.find((player) => player.name === "Caro").id;
    await send({ SetPlayerHidden: { id: caro, hidden: true } });
    await openTourney("Summer");
    await see("Caro leads with");
    assert.equal((await rows(1))[0], "1 Caro 1 game Hidden +$16,000");
    // The board leads to the players.
    await link(/^1 Caro/).click();
    await heading("Caro");
    await see("+$16,000");
    await page.goBack();
    await heading("Summer");
  },

  async players() {
    await makeGame("Friday night", "06-05", { Caro: [100, 200], Beto: [100, 0] });
    await page.goto(HOME);
    await goTo("Players");
    await link(/^Dani/).click();
    await heading("Dani");
    await see("No results yet");
    assert.equal(await page.getByText("$0").count(), 0, "no zeros");
    await page.goBack();
    await heading("Players");
    // The other target of the row.
    await button("Edit Dani").click();
    await sheet().getByRole("heading", { name: "Edit Dani" }).waitFor();
    await inSheet("Close").click();
    await noSheet();
    // One night is both the best and the worst.
    await link(/^2 Beto/).click();
    await heading("Beto");
    assert.deepEqual((await rows(1)).slice(3), [
      "Best night Friday night, 5 Jun −$100",
      "Worst night Friday night, 5 Jun −$100",
    ]);
  },

  async notHere() {
    const nobody = randomUUID();
    await visit(`/tourneys/cash/${nobody}`);
    await see("This tourney isn't here");
    await button("Go to Tourneys").click();
    await heading("Tourneys");
    await visit(`/players/${nobody}`);
    await see("This player isn't here");
    await button("Go to Players").click();
    await heading("Players");
    await visit("/players/nonsense");
    await see("This player isn't here");
    // A game can still be started when the tourney asked for is gone.
    await visit(`/games/new?tourney=${nobody}`);
    await page.getByLabel("Bank").selectOption({ label: "Ana" });
    await button("Start game").click();
    await see("Ana is the bank");
  },

  async doubleTaps() {
    // Low enough for rows to be under what opens over them.
    await page.setViewportSize({ width: await page.evaluate(() => innerWidth), height: 640 });
    for (const day of [1, 2, 3, 4, 5, 6]) await makeGame(`Night ${day}`, `06-0${day}`, FRIDAY);
    await page.goto(HOME);
    await goTo("Tourneys");
    const nothingOpens = async (where) => {
      await settle();
      assert.equal(await sheet().count(), 0);
      await heading(where);
    };

    await doubleTap(page, button("New tourney"));
    await settle();
    await doubleTap(page, inSheet("Cash tourney"));
    await settle();
    await sheet().getByLabel("Name").fill("Summer");
    await changeSaves(page, { delay: SLOW });
    await doubleTap(page, inSheet("Create tourney"));
    await heading("Summer");
    await nothingOpens("Summer");
    await changeSaves(page, {});
    assert.equal((await load()).cash_tourneys.length, 1);

    // Each game that is chosen makes the list shorter, over the page's rows.
    for (const day of [6, 5, 4, 3, 2]) {
      await doubleTap(page, button("Add a game"));
      await settle();
      await inSheet("New game").waitFor();
      await doubleTap(page, inSheet("Existing game"));
      await settle();
      assert.equal(Object.values(await tourneys()).filter(Boolean).length, 6 - day);
      await doubleTap(page, inSheet(`Night ${day} ${day} Jun`), { across: 0.2 });
      await noSheet();
      await nothingOpens("Summer");
    }
    assert.deepEqual(await tourneys(), {
      "Night 1": null,
      ...Object.fromEntries([2, 3, 4, 5, 6].map((day) => [`Night ${day}`, "Summer"])),
    });

    // Rows that lead away: one step, so that one Back returns.
    for (const [row, there] of [[/^1 Caro/, "Caro"], [/^4 Beto/, "Beto"], [/^Night 2/, "Ana pays out"]]) {
      await doubleTap(page, link(row), { across: 0.2 });
      await nothingOpens(there);
      await page.goBack();
      await heading("Summer");
    }
    await goTo("Players");
    for (const name of ["Caro", "Ana", "Dani", "Beto"]) {
      await doubleTap(page, link(new RegExp(`^\\d ${name}`)), { across: 0.2 });
      await nothingOpens(name);
      await page.goBack();
      await heading("Players");
    }
    await goTo("Tourneys");
    await doubleTap(page, link(/^Summer/), { across: 0.2 });
    await nothingOpens("Summer");

    await doubleTap(page, button("Add a game"));
    await settle();
    await doubleTap(page, inSheet("New game"));
    await nothingOpens("New cash game");
    assert.equal((await load()).cash_games.length, 6);
    await page.goBack();
    await heading("Summer");

    // Neither "Edit" nor "Delete tourney" deletes with its second tap.
    await doubleTap(page, button("Edit"));
    await settle();
    await doubleTap(page, inSheet("Delete tourney"), { across: 0.75 });
    await settle();
    await sheet().getByRole("heading", { name: "Delete Summer?" }).waitFor();
    assert.equal((await load()).cash_tourneys.length, 1);
    await doubleTap(page, inSheet("Delete tourney"));
    await heading("Tourneys");
    await nothingOpens("Tourneys");
    assert.equal((await load()).cash_games.length, 6);
  },
};

/** Today, as the app shows it. */
function today() {
  return page.evaluate(() =>
    new Date().toLocaleDateString("en-GB", { day: "numeric", month: "short" }).replace("Sept", "Sep"),
  );
}

const chosen = process.argv.slice(2);
try {
  for (const name of chosen.length ? chosen : Object.keys(cases)) {
    const { players, cash_games, cash_tourneys } = await load();
    for (const { id } of cash_games) await send({ DeleteCashGame: { game: id } });
    for (const { id } of cash_tourneys) await send({ DeleteCashTourney: { id } });
    for (const { id } of players) await send({ DeletePlayer: { id } });
    for (const name of ["Ana", "Beto", "Caro", "Dani"]) {
      await send({ AddPlayer: { id: randomUUID(), name } });
    }
    await page.goto(HOME);
    await heading("Games");
    await cases[name]();
    console.log(`tourneys: ${name} passed`);
  }
  await closeApp({ device, page });
  console.log("tourneys: passed");
} catch (error) {
  // First, since disconnecting can hang.
  console.error(error);
  process.exitCode = 1;
  await disconnect(device);
}
