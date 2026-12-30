// Export, import and restore, through Android's own file pickers. Give the names of
// cases to run only those. It removes its files from the phone's Downloads.
import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { readFileSync } from "node:fs";

import {
  PACKAGE,
  changeSaves,
  closeApp,
  disconnect,
  doubleTap,
  forceStop,
  openApp,
  phone,
} from "./device.mjs";

const DOWNLOADS = "/sdcard/Download";
/** Long enough to go from a tick to a button in Settings. */
const SLOW = 6_000;
/** What Android gives when a phone has no room left. */
const FULL = { Storage: "disk_full" };
let { device, page } = await openApp({ fresh: true });
const android = phone(() => device);

const sheet = () => page.getByRole("dialog");
const button = (name) => page.getByRole("button", { name, exact: true });
const inSheet = (name) => sheet().getByRole("button", { name, exact: true });
const goTo = (name) => page.getByRole("link", { name, exact: true }).click();
const heading = (name) => page.getByRole("heading", { name, exact: true }).waitFor();
const see = (text) => page.getByText(text).first().waitFor();
const alert = (text) => page.getByRole("alert").getByText(text).waitFor();
const none = async (locator, what) => assert.equal(await locator.count(), 0, what);
const noSheet = () => sheet().waitFor({ state: "detached" });

const invoke = (command, args) =>
  page.evaluate(
    ([command, args]) => (window.realInvoke ?? window.__TAURI__.core.invoke)(command, args),
    [command, args],
  );
const load = () => invoke("load");
const send = (action) => invoke("apply", { action });
/** The error a command ends with. */
const refusal = (command, args) =>
  page.evaluate(
    ([command, args]) =>
      (window.realInvoke ?? window.__TAURI__.core.invoke)(command, args).then(
        () => "nothing was refused",
        (error) => error,
      ),
    [command, args],
  );
/** Swaps the data and the backup without the screens, and returns the data. */
const restoreAtOnce = async () => {
  const { turn } = await invoke("preview_restore");
  return (await invoke("restore_backup", { turn })).data;
};
const sent = () => page.evaluate(() => window.saves);

async function restart({ fresh = false } = {}) {
  await forceStop(device);
  await disconnect(device);
  ({ device, page } = await openApp({ fresh }));
  await heading("Games");
}

/** Shows what was made without the screens. */
async function openSettings() {
  await page.goto("http://tauri.localhost/");
  await heading("Games");
  await goTo("Settings");
  await heading("Settings");
}

/** Some of everything: names with accents, a paid tick, and other settings. */
async function fill() {
  const id = {};
  for (const name of ["Ana", "Beto", "Íñigo", "Dani"]) {
    id[name] = randomUUID();
    await send({ AddPlayer: { id: id[name], name } });
  }
  await send({ SetPlayerHidden: { id: id.Dani, hidden: true } });
  const { settings } = await load();
  settings.currency = "€";
  settings.theme = "Dark";
  await send({ UpdateSettings: { settings } });
  const winter = randomUUID();
  await send({ CreateCashTourney: { id: winter, name: "Winter" } });
  for (const [name, open] of [["Friday", false], ["Saturday", true]]) {
    const game = randomUUID();
    await send({
      CreateCashGame: {
        id: game,
        date: "2025-12-26",
        name,
        bank: id.Ana,
        tourney: winter,
        chip_set: settings.chip_set,
        usual_buy_in: settings.usual_buy_in,
        players: [id.Ana, id.Beto, id["Íñigo"]],
      },
    });
    for (const player of [id.Ana, id.Beto, id["Íñigo"]]) {
      await send({ AddBuyIn: { game, player, buy_in: randomUUID(), amount: 1_000_000 } });
      if (!open) await send({ SetCount: { game, player, counts: [100, 0, 0, 0] } });
    }
    if (!open) await send({ CloseCashGame: { game } });
  }
  await send({
    CreateElimination: {
      id: randomUUID(),
      setup: {
        date: "2025-12-27",
        name: "Christmas",
        bank: id.Ana,
        players: [id.Ana, id.Beto],
        buy_in: 1_000_000,
        starting_chips: 5_000,
        levels: [{ small: 25, big: 50, minutes: 15 }],
        split: [100],
      },
    },
  });
  return load();
}

/** An export file of `data`. */
const fileOf = (data, version = 2) =>
  JSON.stringify({ app: "poker-tracker", format_version: version, exported_at_ms: 1, data });

/** `data` with only one of its players and none of its games. */
const smaller = (data) => ({
  ...data,
  players: data.players.slice(0, 1),
  cash_games: [],
  cash_tourneys: [],
  eliminations: [],
  settings: { ...data.settings, currency: "£", theme: "Light" },
});

async function put(name, content) {
  await device.push(Buffer.from(content), `${DOWNLOADS}/${name}`);
}

async function read(name) {
  return JSON.parse((await device.shell(`cat '${DOWNLOADS}/${name}'`)).toString());
}

/** Removes the files of these tests, also those a failed run left. */
async function cleanUp() {
  await device.shell(`rm -f ${DOWNLOADS}/poker-tracker-*.json ${DOWNLOADS}/t13-*`);
}

/** The numbers of the preview: a row's name, the file's and the phone's. */
async function totals() {
  const rows = await page.locator("table tbody tr").all();
  const cells = await Promise.all(rows.map((row) => row.locator("th, td").allInnerTexts()));
  return Object.fromEntries(cells.map(([name, file, own]) => [name, [file, own]]));
}

async function pick(name) {
  await button("Import data").click();
  await android.pick(name);
}

/**
 * Has the page's calls of `command` take `delay` ms, and lists all calls in
 * `window.calls`. Without `result` or `error` the app does it at once, and only
 * the answer is late.
 */
async function answerLate(command, { delay = 0, result, error }) {
  await page.evaluate(
    ([slow, delay, result, error]) => {
      window.realInvoke ??= window.__TAURI__.core.invoke;
      window.calls = [];
      const invoke = async (command, args) => {
        window.calls.push(command);
        if (command !== slow) return window.realInvoke(command, args);
        const answer = result ?? (error ? null : await window.realInvoke(command, args));
        await new Promise((done) => setTimeout(done, delay));
        if (error) throw error;
        return answer;
      };
      const value = { core: { invoke } };
      Object.defineProperty(window, "__TAURI__", { configurable: true, value });
    },
    [command, delay, result, error],
  );
}

/** Has the next pick not know whether there is a backup. */
async function unsureOfBackup() {
  await page.evaluate(() => {
    const real = window.__TAURI__.core.invoke;
    let first = true;
    const invoke = async (command, args) => {
      const result = await real(command, args);
      if (command !== "pick_import" || !first) return result;
      first = false;
      return { ...result, has_backup: null };
    };
    const value = { core: { invoke } };
    Object.defineProperty(window, "__TAURI__", { configurable: true, value });
  });
}

/** Imports `data` over what the phone has. */
async function importOver(data) {
  await put("t13-small.json", fileOf(data));
  await pick("t13-small.json");
  await button("Import this file").click();
  await inSheet("Replace data").click();
  await see("Import finished");
}

const theme = () =>
  page.evaluate(() => getComputedStyle(document.documentElement).colorScheme);

/** A closed game whose payouts can be ticked, on the screen. */
async function openPayouts() {
  const ana = randomUUID();
  const beto = randomUUID();
  await send({ AddPlayer: { id: ana, name: "Ana" } });
  await send({ AddPlayer: { id: beto, name: "Beto" } });
  const { settings } = await load();
  const game = randomUUID();
  const { chip_set, usual_buy_in } = settings;
  const about = { id: game, date: "2025-12-26", name: "Friday", bank: ana, tourney: null };
  await send({ CreateCashGame: { ...about, chip_set, usual_buy_in, players: [ana, beto] } });
  for (const player of [ana, beto]) {
    await send({ AddBuyIn: { game, player, buy_in: randomUUID(), amount: 1_000_000 } });
    await send({ SetCount: { game, player, counts: [100, 0, 0, 0] } });
  }
  await send({ CloseCashGame: { game } });
  return async () => {
    await page.getByRole("link", { name: "Games", exact: true }).click();
    await page.getByRole("link", { name: /^Friday/ }).click();
    await heading("Ana pays out");
  };
}

const paidTick = (data) => data.cash_games[0].seats[1].sent.at(-1) ?? null;

/** Leaves the payouts for Settings, as fast as the app allows. */
async function hurryToSettings() {
  await page.evaluate(() => history.back());
  await heading("Games");
  await goTo("Settings");
  await heading("Settings");
}

const cases = {
  async roundTrip() {
    const before = await fill();
    await openSettings();
    await none(button("Share file"), "nothing to share yet");
    await none(button("Restore previous data"), "nothing to restore yet");
    const { shell, save, find, back } = android;
    await button("Export data").click();
    const name = await save();
    assert.equal(name, `poker-tracker-${await shell("date +%F")}.json`);
    await see("Data exported");
    assert.deepEqual((await read(name)).data, before);
    assert.deepEqual(await load(), before);

    await button("Share file").click();
    await find(name);
    await back();
    // On other screens too, until the app stops.
    await goTo("Games");
    await goTo("Settings");
    await button("Share file").waitFor();
    await restart();
    await goTo("Settings");
    await button("Export data").waitFor();
    await none(button("Share file"), "nothing exported in this run");

    await restart({ fresh: true });
    const empty = await load();
    assert.notDeepEqual(empty, before);
    await goTo("Settings");
    await pick(name);
    await heading("Import data");
    await see("no players or games on this phone yet");
    await none(page.getByText("will be replaced"), "nothing is lost");
    assert.deepEqual(await totals(), {
      Players: ["4", "0"],
      "Cash games": ["2", "0"],
      "Cash tourneys": ["1", "0"],
      "Elimination tourneys": ["1", "0"],
      "Latest game": ["27 Dec 2025", "None"],
    });
    assert.deepEqual(await load(), empty, "a preview changes nothing");
    await doubleTap(page, button("Import this file"));
    await see("Import finished");
    await heading("Settings");
    assert.deepEqual(await load(), before);
    assert.equal(await page.getByLabel("Currency symbol").inputValue(), "€");
    assert.ok(await page.getByRole("radio", { name: "Dark" }).isChecked());
    assert.equal(await theme(), "dark");
    // An empty phone has nothing to go back to, now or months later.
    await none(button("Restore previous data"), "it would erase everything");
    assert.equal(await invoke("has_backup"), false);
    await goTo("Games");
    await see("Friday");
    await restart();
    assert.deepEqual(await load(), before);
    await goTo("Settings");
    await button("Export data").waitFor();
    await none(button("Restore previous data"), "after a restart");
  },

  /** Where it is already tomorrow, or still yesterday, compared with UTC. */
  async localDate() {
    const { shell, cancel, find } = android;
    const zone = await shell("getprop persist.sys.timezone");
    try {
      const hour = Number(await shell("date -u +%H"));
      await shell(`cmd alarm set-timezone ${hour >= 11 ? "Pacific/Kiritimati" : "Pacific/Pago_Pago"}`);
      await restart();
      const day = await shell("date +%F");
      assert.notEqual(day, await shell("date -u +%F"));
      await goTo("Settings");
      await button("Export data").click();
      await find(`poker-tracker-${day}.json`);
      await cancel();
      await button("Export data").waitFor();
      await none(button("Share file"), "a cancelled export");
      await none(page.getByRole("alert"), "a cancelled export");
    } finally {
      await shell(`cmd alarm set-timezone ${zone}`);
    }
  },

  async badFiles() {
    const before = await fill();
    const text = fileOf(before);
    await put("t13-half.json", text.slice(0, text.length / 2));
    await put("t13-newer.json", fileOf(before, 3));
    await put("t13-broken.json", fileOf({ ...before, players: [] }));
    await put("t13-image.png", Buffer.from(PNG, "base64"));
    await openSettings();
    // Edits that are not saved must outlive all of this.
    await page.getByLabel("Currency symbol").fill("¥");

    await button("Import data").click();
    await android.cancel();
    await button("Import data").waitFor();
    await none(page.getByRole("alert"), "a cancelled import");
    assert.deepEqual(await load(), before);

    const refuse = async (name, message) => {
      await pick(name);
      await alert(message);
      await heading("Settings");
      assert.deepEqual(await load(), before, name);
      assert.deepEqual(await refusal("confirm_import"), { Storage: "nothing_to_import" }, name);
      assert.equal(await page.getByLabel("Currency symbol").inputValue(), "¥", name);
    };
    for (const [name, message] of [
      ["t13-image.png", "isn't from this app"],
      ["t13-half.json", "part of it is missing"],
      ["t13-newer.json", "newer version of Poker Tracker"],
      ["t13-broken.json", "doesn't add up"],
    ]) {
      await refuse(name, message);
    }
    // By itself, so that the picker has room for each file.
    await cleanUp();
    await android.shell(`truncate -s ${20 * 1024 * 1024 + 1} ${DOWNLOADS}/t13-large.json`);
    // More than the page can read: the app would never open again.
    const numbers = structuredClone(before);
    numbers.cash_games[0].seats[0].buy_ins[0].at_ms = 2 ** 53;
    await put("t13-numbers.json", fileOf(numbers));
    await refuse("t13-large.json", "larger than 20 MB");
    await refuse("t13-numbers.json", "doesn't add up");
    assert.deepEqual(await load(), before);
    assert.equal(await invoke("has_backup"), false);
  },

  async leavingThePreview() {
    const before = await fill();
    await put("t13-small.json", fileOf(smaller(before)));
    await openSettings();
    await page.getByLabel("Currency symbol").fill("¥");
    const leave = [
      () => button("Cancel").click(),
      () => android.back(),
      async () => {
        await button("Import this file").click();
        await inSheet("Cancel").click();
        await noSheet();
        await button("Cancel").click();
      },
    ];
    for (const act of leave) {
      await pick("t13-small.json");
      await heading("Import data");
      await see("will be replaced");
      await see("unsaved changes in Settings");
      assert.deepEqual((await totals()).Players, ["1", "4"]);
      await act();
      await heading("Settings");
      assert.equal(await page.getByLabel("Currency symbol").inputValue(), "¥");
      await see("Not saved yet.");
      assert.deepEqual(await refusal("confirm_import"), { Storage: "nothing_to_import" });
      assert.deepEqual(await load(), before);
    }
    await none(button("Restore previous data"), "nothing was imported");

    // Picking again and cancelling drops the file as well.
    await pick("t13-small.json");
    await heading("Import data");
    page.evaluate(() => window.__TAURI__.core.invoke("pick_import")).catch(() => {});
    await android.cancel();
    await button("Import this file").click();
    await inSheet("Replace data").click();
    await sheet().getByText("no file waiting").waitFor();
    assert.deepEqual(await load(), before);
    assert.equal(await invoke("has_backup"), false);
  },

  /** As when Android starts the page again while the preview shows. */
  async previewWithoutAFile() {
    const before = await fill();
    await put("t13-small.json", fileOf(smaller(before)));
    await openSettings();
    await pick("t13-small.json");
    await heading("Import data");
    await page.goto("http://tauri.localhost/settings/import");
    await heading("Settings");
    await none(button("Import this file"), "there is no file");
    await button("Export data").waitFor();
    assert.deepEqual(await refusal("confirm_import"), { Storage: "nothing_to_import" });
    assert.deepEqual(await load(), before);
  },

  async restorePrevious() {
    const before = await fill();
    const data = smaller(before);
    await put("t13-small.json", fileOf(data));
    await openSettings();
    await page.getByLabel("Currency symbol").fill("¥");
    await pick("t13-small.json");
    await changeSaves(page, { delay: 400, commands: ["confirm_import"] });
    await button("Import this file").click();
    // Right on it, so that both land on the button.
    await doubleTap(page, inSheet("Replace data"));
    await see("Import finished");
    await heading("Settings");
    assert.deepEqual(await sent(), ["confirm_import"]);
    assert.deepEqual(await load(), data);
    assert.equal(await page.getByLabel("Currency symbol").inputValue(), "£");
    assert.equal(await theme(), "light");
    await none(page.getByText("Not saved yet."), "the old edits are gone");
    await none(button("Share file"), "nothing exported since");

    // Going back must not show the preview again.
    await android.back();
    await heading("Games");
    await see("No games yet");
    await send({ AddPlayer: { id: randomUUID(), name: "Later" } });
    await restart();
    await goTo("Settings");
    const changed = await load();
    await page.getByLabel("Currency symbol").fill("¥");
    await button("Restore previous data").click();
    await sheet().getByText("is kept, and you can bring it back").waitFor();
    await sheet().getByText("Your unsaved changes in Settings will be lost").waitFor();
    assert.deepEqual(await totals(), {
      Players: ["4", "2"],
      "Cash games": ["2", "0"],
      "Cash tourneys": ["1", "0"],
      "Elimination tourneys": ["1", "0"],
      "Latest game": ["27 Dec 2025", "None"],
    });
    await inSheet("Cancel").click();
    await noSheet();
    assert.deepEqual(await load(), changed);

    // There, back and there again. A double tap counts once, slow or not.
    for (const [delay, now, other] of [[0, before, changed], [400, changed, before], [0, before, changed]]) {
      await changeSaves(page, { delay, commands: ["restore_backup"] });
      await button("Restore previous data").click();
      await doubleTap(page, inSheet("Restore"), { gap: delay ? 120 : 60 });
      await noSheet();
      await see("Previous data restored");
      await page.waitForTimeout(600);
      assert.deepEqual(await sent(), ["restore_backup"]);
      assert.deepEqual(await load(), now);
      assert.equal(
        await page.getByLabel("Currency symbol").inputValue(),
        now.settings.currency,
      );
      const { previous } = await invoke("preview_restore");
      assert.equal(previous.players, other.players.length);
    }
    assert.equal(await theme(), "dark");
    // Confirming the same question again does nothing.
    const { turn } = await invoke("preview_restore");
    assert.deepEqual(await refusal("restore_backup", { turn: turn - 1 }), { Storage: "outdated_preview" });
    assert.deepEqual(await load(), before);
    await restart();
    assert.deepEqual(await load(), before);
    await goTo("Settings");
    await button("Restore previous data").click();
    await inSheet("Restore").click();
    await see("Previous data restored");
    assert.deepEqual(await load(), changed, "after a restart");
  },

  /** Out of room: nothing changes, and the same file can be tried again. */
  async failedImport() {
    const before = await fill();
    const data = smaller(before);
    await put("t13-small.json", fileOf(data));
    await openSettings();
    await pick("t13-small.json");
    await changeSaves(page, { error: FULL, failures: 1, commands: ["confirm_import"] });
    await button("Import this file").click();
    await inSheet("Replace data").click();
    await sheet().getByText("The phone is full").waitFor();
    assert.deepEqual(await load(), before);
    await inSheet("Replace data").click();
    await see("Import finished");
    assert.deepEqual(await load(), data);
  },

  /** The user leaves in the moment it takes. They must not go on editing what
      is no longer there. */
  async leftWhileImporting() {
    const before = await fill();
    const data = smaller(before);
    await put("t13-small.json", fileOf(data));
    await openSettings();
    await pick("t13-small.json");
    await page.evaluate((delay) => {
      const real = window.__TAURI__.core.invoke;
      const invoke = async (command, args) => {
        const result = await real(command, args);
        if (command === "confirm_import") await new Promise((done) => setTimeout(done, delay));
        return result;
      };
      Object.defineProperty(window, "__TAURI__", { configurable: true, value: { core: { invoke } } });
    }, SLOW);
    await button("Import this file").click();
    await inSheet("Replace data").click();
    await inSheet("Close").click();
    await noSheet();
    await button("Cancel").click();
    await goTo("Games");
    await page.getByRole("link", { name: /^Friday/ }).click();
    await heading("Ana pays out");
    await see("Import finished");
    await heading("Settings");
    assert.equal(await page.getByLabel("Currency symbol").inputValue(), "£");
    assert.deepEqual(await load(), data);
    await goTo("Games");
    await see("No games yet");
  },

  /** Android may stop the app while a picker covers it. */
  async stoppedWhilePicking() {
    const before = await fill();
    await openSettings();
    for (const name of ["Import data", "Export data"]) {
      await button(name).click();
      await android.find("Show roots");
      await restart();
      assert.deepEqual(await load(), before, name);
      assert.deepEqual(await refusal("confirm_import"), { Storage: "nothing_to_import" });
      await goTo("Settings");
      await button("Export data").waitFor();
      await none(button("Share file"), name);
    }
  },

  /** There is only one backup, so a second import ends the first one's. */
  async importTwice() {
    const before = await fill();
    const between = smaller(before);
    await put("t13-full.json", fileOf(before));
    await openSettings();
    await importOver(between);
    const leave = async () => {
      await inSheet("Cancel").click();
      await noSheet();
      await button("Cancel").click();
      await heading("Settings");
      assert.deepEqual(await load(), between);
      assert.equal(await invoke("has_backup"), true);
    };
    await pick("t13-full.json");
    await see("The one kept now will be gone for good");
    await button("Import this file").click();
    await sheet().getByText("gone for good").waitFor();
    assert.deepEqual(await load(), between);
    await leave();

    // If the phone can't tell whether there is a backup, there may be one.
    await unsureOfBackup();
    await pick("t13-full.json");
    await see("If this phone has one now, it will be gone for good");
    await button("Import this file").click();
    await sheet().getByText("gone for good").waitFor();
    await leave();

    // What the warning says to do keeps it.
    await button("Restore previous data").click();
    await inSheet("Restore").click();
    await see("Previous data restored");
    assert.deepEqual(await load(), before);
    await button("Restore previous data").click();
    await inSheet("Restore").click();
    await noSheet();
    await page.waitForTimeout(500);
    assert.deepEqual(await load(), between);

    // And what it says will happen does.
    const last = { ...smaller(before), settings: before.settings };
    await importOver(last);
    assert.deepEqual(await load(), last);
    assert.deepEqual(await restoreAtOnce(), between);
  },

  /** A file without players and games, then the right one: the history that was
      here first can still be brought back. */
  async emptyFileByMistake() {
    const before = await fill();
    const empty = { ...smaller(before), players: [] };
    const other = smaller(before);
    await openSettings();
    await importOver(empty);
    assert.deepEqual(await load(), empty);
    for (const unsure of [true, false]) {
      if (unsure) await unsureOfBackup();
      await put("t13-small.json", fileOf(other));
      await pick("t13-small.json");
      await see("so none are lost");
      await none(page.getByText("gone for good"), "no backup is replaced");
      assert.equal(await page.getByText("can restore stays as it is").count(), unsure ? 0 : 1);
      if (unsure) {
        await button("Cancel").click();
        await heading("Settings");
      }
    }
    await button("Import this file").click();
    await see("Import finished");
    assert.deepEqual(await load(), other);
    await button("Restore previous data").click();
    await inSheet("Restore").click();
    await see("Previous data restored");
    assert.deepEqual(await load(), before);

    // Over empty data there is nothing to keep, and so nothing to go back to.
    await openSettings();
    await importOver(empty);
    await button("Restore previous data").click();
    await sheet().getByText("there is nothing to keep").waitFor();
    await inSheet("Restore").click();
    await see("This phone has that data again.");
    assert.deepEqual(await load(), before);
    await none(button("Restore previous data"), "nothing was kept");
    await restart();
    await goTo("Settings");
    await button("Export data").waitFor();
    await none(button("Restore previous data"), "after a restart");
  },

  /** Data the app can't read, with and without something to go back to. */
  async cannotBeOpened() {
    const files = async () => (await android.shell(`run-as ${PACKAGE} find . -name '*.db*'`)).split("\n");
    const before = await fill();
    const damage = async () => {
      await send({ AddPlayer: { id: randomUUID(), name: "Broken" } });
      await forceStop(device);
      const path = (await files()).find((file) => file.endsWith("/poker.db"));
      // As long as it was, so that only the text inside is wrong.
      await android.shell(`run-as ${PACKAGE} sed -i 's/"Broken"/"Broke"x/' ${path}`);
      await disconnect(device);
      ({ device, page } = await openApp({ fresh: false }));
      await heading("Your data can't be opened");
      return path;
    };
    await openSettings();
    await importOver(smaller(before));
    await damage();
    await see("Don't uninstall");
    await see("the data from before the last import or restore");
    await button("Restore previous data").click();
    await sheet().getByText("copied to another file on this phone first").waitFor();
    const shown = await page.locator("table tr").first().locator("th").allInnerTexts();
    assert.deepEqual(shown, ["", "Previous data"], "nothing is known of the rest");
    await inSheet("Cancel").click();
    await noSheet();

    // Without a copy, nothing is touched.
    await changeSaves(page, { error: { Storage: "not_set_aside" }, failures: 1, commands: ["restore_backup"] });
    await button("Restore previous data").click();
    await inSheet("Restore").click();
    await sheet().getByText("couldn't keep a copy").waitFor();
    await none(page.getByRole("link", { name: "Games" }), "still closed");
    await doubleTap(page, inSheet("Restore"));
    await heading("Games");
    await see("Friday");
    assert.deepEqual(await load(), before);
    assert.equal((await files()).filter((file) => /unreadable-\d+\.db$/.test(file)).length, 1);
    await goTo("Settings");
    await none(button("Restore previous data"), "it can't be read");
    await restart();
    assert.deepEqual(await load(), before);

    // Nothing to go back to.
    const path = await damage();
    await none(button("Restore previous data"), "no backup");

    // A database from a newer version is left alone, even with a backup.
    await restart({ fresh: true });
    await fill();
    await openSettings();
    await importOver(smaller(before));
    await forceStop(device);
    await android.shell(
      `run-as ${PACKAGE} sh -c 'printf "\\003" | dd of=${path} bs=1 seek=63 conv=notrunc'`,
    );
    await disconnect(device);
    ({ device, page } = await openApp({ fresh: false }));
    await heading("Your data can't be opened");
    await see("newer version of Poker Tracker");
    await none(button("Restore previous data"), "a newer database");
  },

  /** An export that ends when the user is back in Settings, or its error,
      moves the buttons there. */
  async slowExport() {
    const before = await fill();
    await openSettings();
    await importOver(smaller(before));
    for (const [command, name, answer, sign] of [
      ["export_data", "Export data", { result: true }, "Data exported"],
      ["export_data", "Export data", { error: FULL }, "The phone is full"],
      ["pick_import", "Import data", { error: FULL }, "The phone is full"],
    ]) {
      await openSettings();
      await answerLate(command, { delay: SLOW, ...answer });
      await button(name).click();
      await goTo("Games");
      await heading("Games");
      await goTo("Settings");
      const restore = button("Restore previous data");
      await restore.scrollIntoViewIfNeeded();
      const box = await restore.boundingBox();
      await page.evaluate(() => {
        window.reached = [];
        document.addEventListener("click", (event) => window.reached.push(event.target.textContent));
      });
      await none(page.getByText(sign), "too early");
      // In the frame that shows it: `waitFor` may see it much later.
      const shown = await page.waitForFunction(
        (sign) => document.body.innerText.includes(sign) && performance.now(),
        sign,
        { polling: "raf" },
      );
      await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
      const late = (await page.evaluate(() => performance.now())) - (await shown.jsonValue());
      assert.ok(late < 250, `the press came ${late} ms late, which proves nothing`);
      assert.deepEqual(await page.evaluate(() => window.reached), [], `${name}: ${JSON.stringify(answer)}`);
      await page.waitForTimeout(400);
      await restore.click();
      await inSheet("Cancel").click();
      await noSheet();
    }
  },

  /** Restoring takes a moment, and Import is tapped meanwhile. */
  async importDuringRestore() {
    const before = await fill();
    await openSettings();
    await importOver(smaller(before));
    await answerLate("restore_backup", { delay: SLOW });
    await button("Restore previous data").click();
    await inSheet("Restore").click();
    await inSheet("Close").click();
    await noSheet();
    await button("Import data").click();
    await see("Previous data restored");
    await page.waitForTimeout(1_000);
    assert.ok(!(await page.evaluate(() => window.calls)).includes("pick_import"), "no picker");
    await none(page.getByRole("alert"), "nothing went wrong");
    assert.deepEqual(await load(), before);
  },

  async failedExport() {
    await openSettings();
    for (const [error, message] of [
      [{ File: "not_saved" }, "so it was removed"],
      [{ File: "not_removed" }, "may be incomplete"],
      [{ File: "not_opened" }, "couldn't open that file"],
      [{ File: "not_checked" }, "couldn't check it"],
      [{ File: "file" }, "couldn't use that file"],
      [{ Storage: "storage" }, "couldn't read or save your data"],
    ]) {
      await changeSaves(page, { error, commands: ["export_data"] });
      await button("Export data").click();
      await alert(message);
      await none(button("Share file"), message);
    }
    await none(page.getByText("Data exported"), "none was exported for certain");
    assert.deepEqual(await refusal("share_last_export"), { File: "not_shared" });
  },

  async unsavedSettings() {
    const before = await fill();
    await openSettings();
    await page.getByLabel("Currency symbol").fill("¥");
    await button("Export data").click();
    await sheet().getByText("won't be in the file").waitFor();
    await inSheet("Cancel").click();
    await noSheet();
    await button("Export data").click();
    await inSheet("Export anyway").click();
    const name = await android.save();
    await see("Data exported");
    assert.deepEqual((await read(name)).data, before);
    assert.equal(await page.getByLabel("Currency symbol").inputValue(), "¥");
    await see("Not saved yet.");
  },

  /** A file of the first release, with what it says about money sent. */
  async fileOfVersion1() {
    const old = new URL("../crates/core/tests/data/export-v1.json", import.meta.url);
    const text = readFileSync(old, "utf8");
    assert.equal(JSON.parse(text).format_version, 1);
    await put("t13-v1.json", text);
    await openSettings();
    await pick("t13-v1.json");
    await button("Import this file").click();
    await see("Import finished");
    const { cash_games } = await load();
    assert.deepEqual(cash_games[0].seats.map((seat) => seat.sent), [[], [800_000], [1_200_050]]);
    await goTo("Games");
    await page.getByRole("link", { name: /^Friday/ }).click();
    await see("€8,000 sent before. Send €1 more.");
    await see("€12,000.50 sent before. Ask for €1 back.");
  },

  /** An export, and the picker of an import, wait for changes still being saved. */
  async waitsForTicks() {
    const showPayouts = await openPayouts();
    await openSettings();
    await showPayouts();
    await changeSaves(page, { delay: SLOW });
    await page.getByRole("checkbox", { name: /Beto/ }).click();
    await hurryToSettings();
    await button("Export data").click();
    assert.equal(paidTick(await load()), null, "still being saved");
    const name = await android.save();
    await see("Data exported");
    const { data } = await read(name);
    assert.equal(paidTick(data), 1_000_000);
    assert.deepEqual(data, await load());

    // Unticked again, and this time a file is imported.
    await put("t13-small.json", fileOf(smaller(data)));
    await showPayouts();
    await page.getByRole("checkbox", { name: /Beto/ }).click();
    await hurryToSettings();
    await button("Import data").click();
    assert.equal(paidTick(await load()), 1_000_000, "still being saved");
    await android.find("Show roots");
    const saved = await load();
    assert.equal(paidTick(saved), null);
    await android.pick("t13-small.json");
    await button("Import this file").click();
    await inSheet("Replace data").click();
    await see("Import finished");
    // The backup has it too.
    assert.deepEqual(await restoreAtOnce(), saved);
  },

  async failedTick() {
    const showPayouts = await openPayouts();
    await openSettings();
    const before = await load();
    await importOver(smaller(before));
    await restoreAtOnce();
    await openSettings();
    await showPayouts();

    // Restoring waits for the tick, which fails, so it isn't done.
    const now = await load();
    await changeSaves(page, { delay: SLOW, error: FULL, failures: 1 });
    await page.getByRole("checkbox", { name: /Beto/ }).click();
    await hurryToSettings();
    await button("Restore previous data").click();
    assert.equal((await sent()).length, 1);
    assert.deepEqual(await load(), now);
    await see("the change before it");
    await none(sheet(), "nothing to confirm");
    assert.deepEqual(await load(), now);
    await see("couldn't be marked as sent");
    await button("Restore previous data").click();
    await inSheet("Restore").click();
    await see("Previous data restored");
    await none(page.getByText("couldn't be marked as sent"), "the notice is about the old data");
  },

  /** A tick queued before restoring must not land on what comes back. */
  async restoreAfterATick() {
    const showPayouts = await openPayouts();
    await openSettings();
    const before = await load();
    await importOver(before);
    await showPayouts();
    await changeSaves(page, { delay: SLOW });
    await page.getByRole("checkbox", { name: /Beto/ }).click();
    await hurryToSettings();
    await button("Restore previous data").click();
    await none(sheet(), "it waits, so that the totals are right");
    assert.equal(paidTick(await load()), null, "still being saved");
    await inSheet("Restore").click();
    await see("Previous data restored");
    assert.equal((await sent()).length, 1);
    assert.deepEqual(await load(), before);
    await page.waitForTimeout(SLOW);
    assert.deepEqual(await load(), before);
    // The screens have the same data.
    await showPayouts();
    assert.equal(await page.getByRole("checkbox", { name: /Beto/ }).isChecked(), false);
    // The tick is in what was replaced.
    assert.equal(paidTick(await restoreAtOnce()), 1_000_000);
  },
};

/** One black dot. */
const PNG =
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=";

const chosen = process.argv.slice(2);
try {
  await cleanUp();
  let first = true;
  for (const name of chosen.length ? chosen : Object.keys(cases)) {
    if (!first) await restart({ fresh: true });
    first = false;
    await cases[name]();
    await cleanUp();
    console.log(`transfer: ${name} passed`);
  }
  await closeApp({ device, page });
  console.log("transfer: passed");
} catch (error) {
  // First, since disconnecting can hang.
  console.error(error);
  process.exitCode = 1;
  await cleanUp();
  await disconnect(device);
}
