// What shows when the page can't start, as with an old WebView, and that a
// normal start never shows it.
import assert from "node:assert/strict";

import { closeApp, disconnect, openApp } from "./device.mjs";

const HOME = "http://tauri.localhost/";
const { device, page } = await openApp({ fresh: true });
const message = page.locator("#not-started");
const games = () => page.getByRole("heading", { name: "Games", exact: true }).waitFor();

/** The browser of this page, set up before each load. `broken` can't run the
    app, `slow` takes that many ms more, `mute` runs no error handlers, and `old` knows
    no modules. */
async function load({ broken = false, slow = 0, mute = false, old = false }) {
  await page.evaluate((how) => {
    sessionStorage.how = JSON.stringify(how);
  }, { broken, slow, mute, old });
  await page.goto(HOME, { waitUntil: "commit" });
}

await page.addInitScript(() => {
  const { broken, slow, mute, old } = JSON.parse(sessionStorage.how);
  if (old) delete HTMLScriptElement.prototype.noModule;
  if (mute) {
    const listen = window.addEventListener;
    window.addEventListener = (name, ...rest) =>
      /error|Failed/.test(name) || listen.call(window, name, ...rest);
  }
  for (const name of ["instantiate", "instantiateStreaming"]) {
    const real = WebAssembly[name];
    WebAssembly[name] = async (...args) => {
      await new Promise((resolve) => setTimeout(resolve, slow));
      if (broken) throw new WebAssembly.CompileError("invalid value type 'externref'");
      return real.apply(WebAssembly, args);
    };
  }
  // Every frame of the start.
  window.frameCount = 0;
  window.seen = 0;
  const look = () => {
    const shown = document.getElementById("not-started");
    window.frameCount++;
    if (shown && getComputedStyle(shown).visibility !== "hidden") window.seen++;
    requestAnimationFrame(look);
  };
  look();
});

/** The message, readable: its text, and its contrast with what is behind. */
async function readMessage() {
  for (const words of ["Android System WebView", "Chrome", "Play Store", "Don't uninstall", "erases"]) {
    assert.ok((await message.innerText()).includes(words), words);
  }
  const { ratio, inside } = await message.evaluate((element) => {
    const light = (color) => {
      const [r, g, b] = color.match(/[\d.]+/g).map((value) => {
        const part = value / 255;
        return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
      });
      return 0.2126 * r + 0.7152 * g + 0.0722 * b;
    };
    const { color, backgroundColor } = getComputedStyle(element);
    const [low, high] = [light(color), light(backgroundColor)].sort((a, b) => a - b);
    const box = element.getBoundingClientRect();
    return {
      ratio: (high + 0.05) / (low + 0.05),
      inside: box.top >= 0 && box.left >= 0 && box.right <= innerWidth && box.bottom <= innerHeight,
    };
  });
  assert.ok(ratio >= 7, `contrast ${ratio}`);
  assert.ok(inside, "all of it is on the screen");
}

const cases = {
  async normal() {
    for (const slow of [0, 4_000]) {
      await load({ slow });
      await games();
      await page.waitForTimeout(500);
      const [frames, seen] = await page.evaluate(() => [window.frameCount, window.seen]);
      assert.ok(frames > 5, `only ${frames} frames were seen`);
      assert.equal(seen, 0, "the message flashed");
      assert.equal(await message.count(), 0, "it goes when the app starts");
    }
  },

  async errorAfterStarting() {
    await load({});
    await games();
    await page.evaluate(() => {
      setTimeout(() => {
        throw new Error("a test");
      });
      dispatchEvent(new CustomEvent("TrunkApplicationStartupFailed"));
    });
    await page.waitForTimeout(1_000);
    assert.equal(await message.count(), 0);
    await games();
  },

  async broken() {
    for (const colorScheme of ["light", "dark"]) {
      await page.emulateMedia({ colorScheme });
      await load({ broken: true });
      await message.waitFor({ timeout: 5_000 });
      await readMessage();
    }
    await page.emulateMedia({ colorScheme: null });
  },

  /** Such a browser gives no error: it just ignores the app's script. */
  async noModules() {
    await load({ broken: true, mute: true, old: true });
    await message.waitFor({ timeout: 5_000 });
    await readMessage();
  },

  /** If the script that notices errors fails too. */
  async brokenAndSilent() {
    await load({ broken: true, mute: true });
    await page.waitForTimeout(8_000);
    assert.equal(await message.isVisible(), false, "slow phones need time");
    await message.waitFor({ timeout: 12_000 });
    await readMessage();
  },
};

const chosen = process.argv.slice(2);
try {
  // These errors are meant.
  page.removeAllListeners("pageerror");
  for (const name of chosen.length ? chosen : Object.keys(cases)) {
    await cases[name]();
    console.log(`start: ${name} passed`);
  }
  await closeApp({ device, page });
  console.log("start: passed");
} catch (error) {
  // First, since disconnecting can hang.
  console.error(error);
  process.exitCode = 1;
  await disconnect(device);
}
