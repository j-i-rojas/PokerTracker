// Players and Settings: adding, renaming, hiding, refusals, and what is still
// there after the app is killed.
import assert from "node:assert/strict";

import { closeApp, disconnect, forceStop, openApp } from "./device.mjs";

let { device, page } = await openApp({ fresh: true });

const sheet = () => page.getByRole("dialog");
const button = (name) => page.getByRole("button", { name, exact: true });
const goTo = (name) => page.getByRole("link", { name, exact: true }).click();
const see = (text) => page.getByText(text).first().waitFor();

try {
  await page.getByRole("heading", { name: "Games", exact: true }).waitFor();

  // Add Ana, then try to add her again.
  await goTo("Players");
  await see("No players yet");
  await button("Add player").click();
  const newName = sheet().getByLabel("Name");
  await newName.fill("Ana");
  await sheet().getByRole("button", { name: "Add", exact: true }).click();
  await see("Ana added");
  assert.equal(await newName.inputValue(), "", "a saved name leaves the field");
  await newName.fill("ana");
  await sheet().getByRole("button", { name: "Add", exact: true }).click();
  await sheet().getByText("already has that name").waitFor();
  assert.equal(await newName.inputValue(), "ana", "a refused name stays");
  await sheet().getByRole("button", { name: "Close", exact: true }).click();
  await sheet().waitFor({ state: "detached" });

  // Rename.
  await button("Edit Ana").click();
  await sheet().getByLabel("Name").fill("Anita");
  await sheet().getByRole("button", { name: "Save name", exact: true }).click();
  await button("Edit Anita").waitFor();
  assert.equal(await button("Edit Ana").count(), 0);

  // Hide and unhide.
  await button("Edit Anita").click();
  await sheet().getByRole("button", { name: "Hide player", exact: true }).click();
  await button("Edit Anita").waitFor({ state: "detached" });
  await button("Show hidden players").click();
  await button("Edit Anita").click();
  await sheet().getByRole("button", { name: "Unhide player", exact: true }).click();
  await button("Show hidden players").waitFor({ state: "detached" });
  await button("Edit Anita").waitFor();

  // Chip values that don't fit together are refused and stay on screen.
  await goTo("Settings");
  const white = page.getByLabel("White value");
  await white.fill("150");
  await see("$150");
  await button("Save settings").click();
  await see("multiple of the smallest");
  assert.equal(await white.inputValue(), "150");

  // Fix it, and change the rest in the same save.
  await white.fill("250");
  await page.getByLabel("Usual buy-in").fill("20.000");
  await see("$20,000");
  await page.getByLabel("Currency symbol").fill("€");
  await page.getByRole("radio", { name: "Dark" }).check();
  await button("Save settings").click();
  await see("Settings saved");
  await see("€20,000");

  await forceStop(device);
  await disconnect(device);
  ({ device, page } = await openApp({ fresh: false }));

  await goTo("Settings");
  assert.equal(await page.getByLabel("White value").inputValue(), "250");
  assert.equal(await page.getByLabel("Usual buy-in").inputValue(), "20,000");
  assert.equal(await page.getByLabel("Currency symbol").inputValue(), "€");
  assert.ok(await page.getByRole("radio", { name: "Dark" }).isChecked());
  const colors = await page.evaluate(() => getComputedStyle(document.documentElement).colorScheme);
  assert.equal(colors, "dark");
  await goTo("Players");
  await button("Edit Anita").waitFor();

  await closeApp({ device, page });
  console.log("players: passed");
} catch (error) {
  // First, since disconnecting can hang.
  console.error(error);
  process.exitCode = 1;
  await disconnect(device);
}
