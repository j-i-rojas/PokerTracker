// A whole night through the screens: a cash game, an elimination tourney, and
// then the data moved to a phone that never had the app. It uninstalls the app
// and installs the debug build again, and removes its file from Downloads.
import assert from "node:assert/strict";

import { closeApp, debugBuild, disconnect, forceStop, openApp, phone, reinstall } from "./device.mjs";

const DOWNLOADS = "/sdcard/Download";
const YEAR = new Date().getFullYear();
const PLAYERS = ["Ana", "Beto", "Caro", "Dani", "Eva", "Fede"];

debugBuild(); // Fails here if it isn't built, and not once the app is gone.
let { device, page } = await openApp({ fresh: true });
const android = phone(() => device);

const sheet = () => page.getByRole("dialog");
const button = (name) => page.getByRole("button", { name, exact: true });
const inSheet = (name) => sheet().getByRole("button", { name, exact: true });
const link = (name) => page.getByRole("link", { name });
const box = (name) => page.getByRole("checkbox", { name });
const field = (name) => page.getByLabel(name, { exact: true });
const goTo = (name) => page.getByRole("link", { name, exact: true }).click();
const heading = (name) => page.getByRole("heading", { name, exact: true }).waitFor();
const see = (text) => page.getByText(text, { exact: true }).first().waitFor();
const noSheet = () => sheet().waitFor({ state: "detached" });
const invoke = (command) =>
  page.evaluate((command) => window.__TAURI__.core.invoke(command), command);
const load = () => invoke("load");
let currency = "$";
const step = (name) => console.log(`full-night: ${name}`);

/** Kills the app and opens it again, on Games. */
async function restart() {
  await forceStop(device);
  await disconnect(device);
  ({ device, page } = await openApp({ fresh: false }));
  await heading("Games");
}

/** Records `typed`, or the usual $10,000, for a player. */
async function addMoney(name, typed) {
  await button(`Add money for ${name}`).click();
  if (typed) await sheet().getByLabel("Money received").fill(typed);
  await inSheet(`Add $${typed ?? "10,000"}`).click();
  await noSheet();
}

/** Fills in the count that shows, and saves it. */
async function saveCount(name, counts) {
  await heading(`${name}'s chips`);
  for (const [color, number] of Object.entries(counts)) {
    await field(`${color} chips`).fill(String(number));
  }
  await button("Save count").click();
  await heading("Count the chips");
}

/** The rows of the leaderboard on the screen, whose names and amounts are `rows`. */
async function seeBoard(rows) {
  const expected = rows.map((row) => row.replaceAll("$", currency));
  const read = async () => {
    const rows = await page.locator("main .card").nth(1).locator(".row").allInnerTexts();
    return rows.map((row) => row.replace(/\s+/g, " ").replace(/ Edit$/, "").trim());
  };
  for (let tries = 0; tries < 50; tries++) {
    if (JSON.stringify(await read()) === JSON.stringify(expected)) return;
    await page.waitForTimeout(100);
  }
  assert.deepEqual(await read(), expected);
}

const ALL_TIME = [
  "1 Caro 2 games +$29,000",
  "2 Dani 2 games +$22,000",
  "3 Ana 2 games +$10,000",
  "4 Fede 1 game −$10,000",
  "5 Eva 2 games −$16,000",
  "6 Beto 2 games −$35,000",
];
const SUMMER = [
  "1 Caro 1 game +$27,000",
  "2 Ana 1 game +$2,000",
  "3 Dani 1 game +$2,000",
  "4 Eva 1 game −$6,000",
  "5 Beto 1 game −$25,000",
];

/** Everything the lists, both leaderboards and each player's page show. */
async function screens() {
  const shown = {};
  const note = async (name) => {
    shown[name] = await page.locator("main").innerText();
  };
  await goTo("Games");
  await link(/^Friday night/).waitFor();
  await note("Games");
  await goTo("Tourneys");
  await link(/^Summer/).waitFor();
  await note("Tourneys");
  await link(/^Summer/).click();
  await heading("Summer");
  await seeBoard(SUMMER);
  await note("Summer");
  await goTo("Players");
  await seeBoard(ALL_TIME);
  await note("Players");
  for (const name of PLAYERS) {
    await link(new RegExp(`^\\d ${name}`)).click();
    await heading(name);
    await note(name);
    await page.goBack();
    await heading("Players");
  }
  return shown;
}

async function cashNight() {
  await heading("Games");
  await goTo("Players");
  await button("Add player").click();
  for (const name of PLAYERS) {
    await sheet().getByLabel("Name").fill(name);
    await inSheet("Add").click();
    await sheet().getByText(`${name} added`).waitFor();
  }
  await inSheet("Close").click();
  await noSheet();

  await goTo("Tourneys");
  await button("New tourney").click();
  await inSheet("Cash tourney").click();
  await sheet().getByLabel("Name").fill("Summer");
  await inSheet("Create tourney").click();
  await heading("Summer");
  await button("Add a game").click();
  await inSheet("New game").click();
  await heading("New cash game");
  await field("Date").fill(`${YEAR}-12-25`);
  await field("Name (optional)").fill("Friday night");
  await field("Bank").selectOption({ label: "Ana" });
  for (const name of PLAYERS.slice(0, 5)) await box(name).check();
  await button("Start game").click();
  await heading("Friday night");

  for (const name of PLAYERS.slice(0, 5)) await addMoney(name);
  await addMoney("Beto");
  // Eva leaves early.
  await button("Eva $10,000 in").click();
  await inSheet("Cash out").click();
  await heading("Eva cashes out");
  await field("Blue chips").fill("4");
  await button("Cash out").click();
  await heading("Friday night");
  await see("$10,000 in, $4,000 out");
  await see("$60,000");

  step("killing the app midway");
  const before = await load();
  await restart();
  assert.deepEqual(await load(), before);
  await link(/^Friday night/).click();
  await see("$10,000 in, $4,000 out");
  await addMoney("Beto", "5,000");
  await see("$25,000 in, 2 rebuys");
  await see("$65,000");

  await button("Count chips").click();
  for (const [name, counts] of Object.entries({
    Ana: { Blue: 2, Black: 2 },
    Beto: { White: 0 },
    Caro: { Blue: 2, Black: 7 },
    Dani: { White: 10, Red: 6, Blue: 3, Black: 1 },
  })) {
    await link(new RegExp(`^${name}`)).click();
    await saveCount(name, counts);
  }
  await see("All $65,000 match");
  await button("Close game").click();
  await heading("Ana pays out");
  await see("$0 of $53,000 sent");
  for (const name of ["Caro", "Dani", "Eva"]) await box(new RegExp(name)).click();
  await see("$53,000 of $53,000 sent");

  step("a mistake found after paying");
  await button("Reopen game").click();
  await inSheet("Reopen game").click();
  await button("Count chips").click();
  // One black chip of Caro's was Dani's.
  await link(/^Caro/).click();
  await saveCount("Caro", { Black: 6 });
  await link(/^Dani/).click();
  await saveCount("Dani", { Black: 2 });
  await button("Close game").click();
  await see(
    "$53,000 marked as sent. The payouts are $53,000 in all. Still to send: $5,000. To get back: $5,000.",
  );
  assert.ok(await box(/^Eva/).isChecked(), "hers is the same");
  await see("$37,000 sent before. Ask for $5,000 back.");
  await see("$12,000 sent before. Send $5,000 more.");
  // It was Caro's after all, and nothing has to be sent.
  await button("Reopen game").click();
  await inSheet("Reopen game").click();
  await button("Count chips").click();
  await link(/^Caro/).click();
  await saveCount("Caro", { Black: 7 });
  await link(/^Dani/).click();
  await saveCount("Dani", { Black: 1 });
  await button("Close game").click();
  await see("$53,000 of $53,000 sent");
}

async function elimination() {
  await goHome();
  await button("New game").click();
  await inSheet("Elimination tourney").click();
  await heading("New elimination tourney");
  await field("Date").fill(`${YEAR}-12-26`);
  await field("Name").fill("Christmas");
  await field("Bank").selectOption({ label: "Ana" });
  for (const name of PLAYERS) await box(name).check();
  await button("Create tourney").click();
  await heading("Christmas");
  for (const [i, name] of PLAYERS.entries()) {
    await box(new RegExp(`^${name}`)).click();
    await see(`$10,000 each, ${i + 1} of 6 paid`);
  }
  await button("Start tourney").click();
  for (const name of ["Fede", "Eva"]) await button(`Knock out ${name}`).click();
  await see("4 of 6 still in");

  step("killing the app with the timer running");
  const before = await load();
  await restart();
  assert.deepEqual(await load(), before);
  await link(/^Christmas/).click();
  await see("4 of 6 still in");
  for (const name of ["Beto", "Caro", "Ana"]) await button(`Knock out ${name}`).click();
  await heading("Dani wins");
  await see("$60,000 pot, split 50 / 30 / 20");
  await button("Close tourney").click();
  await heading("Ana pays out");
  await see("$0 of $42,000 sent");
  for (const name of ["Dani", "Caro"]) await box(new RegExp(`^${name}`)).click();
  await see("$42,000 of $42,000 sent");
}

/** The screens without the tabs only have Back. */
async function goHome() {
  await page.goto("http://tauri.localhost/");
  await heading("Games");
}

/** Not the settings a new phone has, so that losing them is noticed. */
async function changeSettings() {
  await goHome();
  await goTo("Settings");
  await page.getByRole("radio", { name: "Dark" }).check();
  await field("Currency symbol").fill("€");
  await field("Usual buy-in").fill("20,000");
  await button("Save settings").click();
  await see("Settings saved.");
  currency = "€";
}

/** What Settings has, and the colors of the page. */
async function settings() {
  await goTo("Settings");
  await heading("Settings");
  return [
    await field("Currency symbol").inputValue(),
    await field("Usual buy-in").inputValue(),
    await page.getByRole("radio", { name: "Dark" }).isChecked(),
    await page.evaluate(() => getComputedStyle(document.documentElement).colorScheme),
  ];
}
const CHANGED = ["€", "20,000", true, "dark"];

async function moveTheData() {
  await changeSettings();
  assert.deepEqual(await settings(), CHANGED);
  const data = await load();
  const shown = await screens();

  await goTo("Settings");
  await button("Export data").click();
  const name = await android.save();
  await see("Data exported");
  const file = `${DOWNLOADS}/${name}`;
  const sum = () => android.shell(`sha256sum '${file}'`);
  const exported = await sum();
  assert.match(exported, /^[0-9a-f]{64} /);

  step("uninstalling the app and installing it again");
  ({ device, page } = await reinstall(device));
  assert.equal(await sum(), exported, "the file outlives the app");
  await heading("Games");
  await see("No games yet");
  const empty = await load();
  for (const list of ["players", "cash_games", "cash_tourneys", "eliminations"]) {
    assert.deepEqual(empty[list], [], `${list} of a new phone`);
  }
  assert.equal(await invoke("has_backup"), false);

  assert.notDeepEqual(empty.settings, data.settings);
  assert.deepEqual(await settings(), ["$", "10,000", false, "light"], "of a new phone");
  await button("Import data").click();
  await android.pick(name);
  await heading("Import data");
  await button("Import this file").click();
  await see("Import finished");
  assert.deepEqual(await load(), data);
  assert.deepEqual(await settings(), CHANGED);
  assert.deepEqual(await screens(), shown);
  await restart();
  assert.deepEqual(await load(), data, "after a restart");
  assert.deepEqual(await settings(), CHANGED, "after a restart");
  assert.deepEqual(await screens(), shown, "after a restart");
}

/** Removes the files of these tests, also those a failed run left. */
const cleanUp = () => android.shell(`rm -f ${DOWNLOADS}/poker-tracker-*.json`);

try {
  await cleanUp();
  step("cash game");
  await cashNight();
  step("elimination tourney");
  await elimination();
  step("moving the data");
  await moveTheData();
  await cleanUp();
  await closeApp({ device, page });
  console.log("full-night: passed");
} catch (error) {
  // First, since disconnecting can hang.
  console.error(error);
  process.exitCode = 1;
  await cleanUp();
  await disconnect(device);
}
