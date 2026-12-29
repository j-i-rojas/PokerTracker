// Sheets and confirmations under pressure: slow saves, failed saves and quick
// double taps. Give the names of cases to run only those.
import assert from "node:assert/strict";

import { changeSaves, closeApp, disconnect, doubleTap, openApp } from "./device.mjs";

const SLOW = 2_000;
const { device, page } = await openApp({ fresh: true });

const sheet = () => page.getByRole("dialog");
const button = (name) => page.getByRole("button", { name, exact: true });
const inSheet = (name) => sheet().getByRole("button", { name, exact: true });
const goTo = (name) => page.getByRole("link", { name, exact: true }).click();
const noSheet = () => sheet().waitFor({ state: "detached" });
const names = () =>
  page.evaluate(async () => {
    const data = await (window.realInvoke ?? window.__TAURI__.core.invoke)("load");
    return data.players.map((player) => player.name + (player.hidden ? " (hidden)" : ""));
  });

async function addPlayers(...list) {
  await button("Add player").click();
  for (const name of list) {
    await sheet().getByLabel("Name").fill(name);
    await inSheet("Add").click();
    await sheet().getByText(`${name} added`).waitFor();
  }
  await inSheet("Close").click();
  await noSheet();
}

/** Every case starts on Players, with Ana and Beto. */
const cases = {
  async closedWhileSaving() {
    await changeSaves(page, { delay: SLOW });
    await button("Edit Ana").click();
    await inSheet("Hide player").click();
    await inSheet("Close").click();
    await noSheet();
    await button("Edit Ana").waitFor({ state: "detached" });
    assert.deepEqual(await names(), ["Ana (hidden)", "Beto"]);
  },

  async anotherSheetOpenWhenSaved() {
    await changeSaves(page, { delay: SLOW });
    await button("Edit Ana").click();
    await sheet().getByLabel("Name").fill("Anita");
    await inSheet("Save name").click();
    await inSheet("Close").click();
    await button("Edit Beto").click();
    // Behind the open sheet, so not by role.
    await page.locator("main b", { hasText: "Anita" }).first().waitFor();
    await page.waitForTimeout(200);
    await sheet().getByRole("heading", { name: "Edit Beto" }).waitFor();
  },

  async closedBeforeFailure() {
    await changeSaves(page, { delay: SLOW, error: { Storage: "disk_full" } });
    await button("Edit Ana").click();
    await inSheet("Hide player").click();
    await inSheet("Close").click();
    await button("Edit Beto").click();
    await page.waitForTimeout(SLOW + 200);
    assert.equal(await sheet().getByRole("alert").count(), 0, "not Beto's error");
    await inSheet("Close").click();
    await noSheet();
    await page.getByRole("alert").getByText("The phone is full").waitFor();
  },

  async leftBeforeFailure() {
    await changeSaves(page, { delay: SLOW, error: { Storage: "disk_full" } });
    await button("Edit Ana").click();
    await inSheet("Hide player").click();
    await inSheet("Close").click();
    await goTo("Games");
    await page.getByRole("alert").getByText("The phone is full").waitFor();
  },

  async doubleTapOnDelete() {
    await button("Edit Ana").click();
    // On the right, because that is where the confirm button appears.
    await doubleTap(page, inSheet("Delete player"), { across: 0.75 });
    await page.waitForTimeout(700);
    assert.deepEqual(await names(), ["Ana", "Beto"], "nobody was deleted");
    await sheet().getByRole("heading", { name: "Delete Ana?" }).waitFor();
    await inSheet("Delete player").click();
    await noSheet();
    assert.deepEqual(await names(), ["Beto"]);
  },

  async doubleTapOnAdd() {
    await button("Add player").click();
    await page.waitForTimeout(400);
    for (const name of ["Caro", "Dani", "Eli"]) {
      await sheet().getByLabel("Name").fill(name);
      await doubleTap(page, inSheet("Add"));
      await page.waitForTimeout(300);
      assert.deepEqual(await sheet().getByRole("alert").allInnerTexts(), []);
      await sheet().getByText(`${name} added`).waitFor();
    }
    assert.deepEqual(await names(), ["Ana", "Beto", "Caro", "Dani", "Eli"]);
  },

  async typedWhileSaving() {
    await changeSaves(page, { delay: SLOW });
    await button("Add player").click();
    const name = sheet().getByLabel("Name");
    await name.fill("Caro");
    await inSheet("Add").click();
    await name.fill("Dani");
    await sheet().getByText("Caro added").waitFor();
    assert.equal(await name.inputValue(), "Dani");
  },

  async blankAmount() {
    await goTo("Settings");
    await button("Add a color").click();
    await page.getByLabel("Red value").fill("ten");
    const green = page.getByLabel("Green value");
    const red = page.getByLabel("Red value");
    assert.equal(await green.getAttribute("aria-invalid"), "false", "not marked before saving");
    await button("Save settings").click();
    await page.getByRole("alert").waitFor();
    await page.waitForTimeout(300);
    for (const field of [green, red]) {
      assert.equal(await field.getAttribute("aria-invalid"), "true");
    }
    assert.ok(await red.evaluate((field) => field === document.activeElement), "first in focus");
    await red.fill("500");
    await button("Save settings").click();
    await page.waitForTimeout(300);
    assert.ok(await green.evaluate((field) => field === document.activeElement), "next in focus");
    assert.ok(
      await green.evaluate((field) => {
        const { top, bottom } = field.getBoundingClientRect();
        return top >= 0 && bottom <= document.querySelector("nav").getBoundingClientRect().top;
      }),
      "scrolled into view",
    );
    await green.fill("25,000");
    assert.equal(await green.getAttribute("aria-invalid"), "false");
    await button("Save settings").click();
    await page.getByText("Settings saved").waitFor();
  },

  async leftAfterBlankAmount() {
    // Between refusing and going to the marked field there is one frame, so the
    // moment to leave has to be hit. A panic ends the script.
    for (let wait = 0; wait <= 16; wait += 2) {
      await goTo("Settings");
      await page.getByLabel("Usual buy-in").fill("");
      await page.evaluate(async (wait) => {
        const named = (selector, name) =>
          [...document.querySelectorAll(selector)].find((el) => el.textContent === name);
        // Clicks are ignored for a moment after the screen opens.
        await new Promise((resolve) => setTimeout(resolve, 400));
        await new Promise(requestAnimationFrame);
        named("button", "Save settings").click();
        await new Promise((resolve) => setTimeout(resolve, wait));
        named("nav a", "Players").click();
      }, wait);
      await page.getByRole("heading", { name: "Players", exact: true }).waitFor();
    }
  },
};

const chosen = process.argv.slice(2);
try {
  for (const name of chosen.length ? chosen : Object.keys(cases)) {
    await page.evaluate(async () => {
      const { invoke } = window.__TAURI__.core;
      const { players } = await (window.realInvoke ?? invoke)("load");
      const send = (action) => (window.realInvoke ?? invoke)("apply", { action });
      for (const { id } of players) await send({ DeletePlayer: { id } });
    });
    await page.reload();
    await goTo("Players");
    await addPlayers("Ana", "Beto");
    await cases[name]();
    console.log(`sheets: ${name} passed`);
  }
  await closeApp({ device, page });
  console.log("sheets: passed");
} catch (error) {
  // First, since disconnecting can hang.
  console.error(error);
  process.exitCode = 1;
  await disconnect(device);
}
