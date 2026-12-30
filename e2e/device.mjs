// Opens the installed debug build on the `poker_beta` emulator. Any error the
// page throws, such as a panic in the app, ends the script as failed.
import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";
import { fileURLToPath } from "node:url";

import { _android } from "playwright-core";

/** Which app: stable, or the debug build of PRE if the environment says so. */
export const PACKAGE = process.env.APP_PACKAGE || "io.pokertracker.mobile";
/** Its screen, which has the same name in both. */
export const ACTIVITY = `${PACKAGE}/io.pokertracker.mobile.MainActivity`;
const AVD = "poker_beta";
const TIMEOUT = 15_000;
/** For each step of stopping and opening the app, which have no limit of their
    own. Generous, since a busy emulator is slow. */
const STEP_LIMIT = 60_000;
/** The app ignores presses for 300 ms after a screen or sheet opens or closes,
    and the button of a confirmation for 500. */
const LOOK = 550;

/**
 * Starts the app again and returns Playwright's Android `device` and the app's
 * `page`. `fresh` erases the app's data first. Finish with `closeApp`.
 */
export async function openApp({ fresh }) {
  let device = await inTime("find the emulator", findEmulator());
  await forceStop(device);
  if (fresh) {
    const result = await inTime("erase the app's data", shell(device, `pm clear ${PACKAGE}`));
    if (result !== "Success") {
      throw new Error(`Could not clear the app's data. Is it installed? ${result}`);
    }
  }
  await inTime("take the app off the network", goOffline(device));
  await inTime("start the app", shell(device, `am start -W -n ${ACTIVITY}`));
  // By process, because the page of a killed one can still be listed.
  const pid = await inTime("find the app's process", shell(device, `pidof ${PACKAGE}`));
  const socketName = `webview_devtools_remote_${pid}`;
  // Now and then Playwright never gets the page of an app that runs fine, and
  // its own time limit doesn't end that. A new connection to the emulator does.
  const findPage = async () => (await device.webView({ socketName }, { timeout: 0 })).page();
  let page = await Promise.race([findPage(), wait(TIMEOUT)]);
  if (!page) {
    console.warn("Connecting to the app's page again.");
    // Not waited for, since it can hang too.
    device.close().catch(() => {});
    device = await inTime("find the emulator again", findEmulator());
    page = await inTime("connect to the app's page", findPage());
  }
  page.setDefaultTimeout(TIMEOUT);
  page.on("pageerror", (error) => {
    console.error("The page threw an error:", error);
    process.exit(1);
  });
  // Those from before that are only in the phone's log.
  const log = await inTime("read the app's log", shell(device, `logcat -d --pid=${pid}`));
  const early = log.split("\n").filter((line) => /\bUncaught\b/.test(line));
  if (early.length) {
    console.error("The page threw an error while it started:", early.join("\n"));
    process.exit(1);
  }
  // By default Playwright makes every page think the phone is in light mode.
  await inTime(
    "set up the app's page",
    page.emulateMedia({
      colorScheme: null,
      contrast: null,
      forcedColors: null,
      reducedMotion: null,
    }),
  );
  tapLikeAPerson(page);
  return { device, page };
}

/**
 * Makes `click` and `check` take the moment a person needs to see what they tap.
 * For anything faster there are `doubleTap` and clicks from inside the page.
 */
function tapLikeAPerson(page) {
  const locator = Object.getPrototypeOf(page.locator("body"));
  if (locator.isPatient) return;
  locator.isPatient = true;
  for (const name of ["click", "check", "uncheck"]) {
    const act = locator[name];
    locator[name] = async function (...args) {
      await this.waitFor();
      await new Promise((resolve) => setTimeout(resolve, LOOK));
      return act.apply(this, args);
    };
  }
}

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/** Disconnects, after leaving late page errors the time to show up. */
export async function closeApp({ device, page }) {
  await page.waitForTimeout(300);
  await disconnect(device);
}

/**
 * Makes every save take `delay` ms more, and the next `failures` fail with
 * `error` (a `CommandError`) if given. Only in this page, until it is loaded
 * again. The actions sent from now on are listed in the page's `window.saves`.
 * With `commands`, those are changed instead of `apply`, and listed by name.
 */
export async function changeSaves(
  page,
  { delay = 0, error, failures = 1_000, commands = ["apply"] },
) {
  await page.evaluate(
    ([delay, error, failures, commands]) => {
      window.realInvoke ??= window.__TAURI__.core.invoke;
      window.saves = [];
      const invoke = async (command, args) => {
        if (commands.includes(command)) {
          window.saves.push(args?.action ?? command);
          await new Promise((resolve) => setTimeout(resolve, delay));
          if (error && failures-- > 0) throw error;
        }
        return window.realInvoke(command, args);
      };
      const value = { core: { invoke } };
      Object.defineProperty(window, "__TAURI__", { configurable: true, value });
    },
    [delay, error, failures, commands],
  );
}

/**
 * Two presses on the same spot, `gap` ms apart, whatever is there by then.
 * `across` is how far along the element: 0 is its left edge and 1 its right.
 */
export async function doubleTap(page, locator, { gap = 120, across = 0.5 } = {}) {
  await locator.waitFor();
  await new Promise((resolve) => setTimeout(resolve, LOOK));
  await locator.scrollIntoViewIfNeeded();
  const box = await locator.boundingBox();
  const spot = [box.x + box.width * across, box.y + box.height / 2];
  await page.mouse.click(...spot);
  await page.waitForTimeout(gap);
  await page.mouse.click(...spot);
}

/**
 * Keeps the app from the network, so that no test depends on what GitHub has
 * published. Its page still gets the answers that a script makes up. It lasts
 * until the emulator restarts or the app is installed again.
 */
async function goOffline(device) {
  await shell(device, "cmd connectivity set-chain3-enabled true");
  await shell(device, `cmd connectivity set-package-networking-enabled false ${PACKAGE}`);
  const state = await shell(device, `cmd connectivity get-package-networking-enabled ${PACKAGE}`);
  if (!state.endsWith(":deny")) throw new Error(`The app is still on the network: ${state}`);
}

/** Kills the app, as Android or the user might. */
export async function forceStop(device) {
  await inTime("stop the app", shell(device, `am force-stop ${PACKAGE}`));
}

/** Runs adb on `device`, without its connection. Returns what it prints. */
export function adb(device, ...args) {
  const { ANDROID_HOME } = process.env;
  const path = ANDROID_HOME ? `${ANDROID_HOME}/platform-tools/adb` : "adb";
  return execFileSync(path, ["-s", device.serial(), ...args]).toString().trim();
}

/** The path of the debug build, which must exist. */
export function debugBuild() {
  const apk = fileURLToPath(
    new URL(
      "../src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk",
      import.meta.url,
    ),
  );
  if (!existsSync(apk)) throw new Error(`Build the app first. There is no ${apk}`);
  return apk;
}

/** Removes the app and its data, installs the debug build, and opens it. */
export async function reinstall(device) {
  const apk = debugBuild();
  await forceStop(device);
  const isInstalled = async () =>
    (await shell(device, "pm list packages --user 0")).split(/\s+/).includes(`package:${PACKAGE}`);
  if (!(await isInstalled())) throw new Error("The app was not installed.");
  adb(device, "uninstall", PACKAGE);
  if (await isInstalled()) throw new Error("The app is still installed.");
  adb(device, "install", apk);
  await disconnect(device);
  return openApp({ fresh: false });
}

/** Closes the connection to `device`, which must be opened again to go on. */
export async function disconnect(device) {
  await inTime("disconnect from the emulator", device.close());
}

/**
 * Waits for a `step`, and ends the script as failed if it takes too long. It
 * doesn't throw: what hangs would keep the script from ending.
 */
async function inTime(what, step) {
  const limit = setTimeout(() => {
    console.error(`Could not ${what} within ${STEP_LIMIT / 1000} seconds. Is the emulator stuck?`);
    process.exit(1);
  }, STEP_LIMIT);
  try {
    return await step;
  } finally {
    clearTimeout(limit);
  }
}

/** Whether the keyboard is open. */
export async function keyboardIsOpen(device) {
  return (await shell(device, "dumpsys input_method")).includes("mInputShown=true");
}

/**
 * The emulator without the app's page. While a page is connected, the WebView
 * itself keeps the screen on, and Playwright makes the page think it is in front
 * even when it is not. So what depends on those is tested this way, with the
 * real keys and touches of `press`.
 */
export async function connect() {
  const device = await inTime("find the emulator", findEmulator());
  return {
    device,
    press: {
      home: () => shell(device, "input keyevent KEYCODE_HOME"),
      back: () => shell(device, "input keyevent KEYCODE_BACK"),
      /** Brings the app back to the front. */
      app: () => shell(device, `am start -W -n ${ACTIVITY}`),
      at: ({ x, y }) => shell(device, `input tap ${x} ${y}`),
    },
  };
}

/** What is on the phone's screen, whichever app it is from. */
async function onScreen(device) {
  // Fails while something moves.
  const dump = await shell(device, "uiautomator dump /data/local/tmp/screen.xml && cat /data/local/tmp/screen.xml");
  return [...dump.matchAll(/<node [^>]*>/g)].map(([node]) => {
    const get = (name) => new RegExp(` ${name}="([^"]*)"`).exec(node)?.[1] ?? "";
    const [left, top, right, bottom] = (get("bounds").match(/\d+/g) ?? [0, 0, 0, 0]).map(Number);
    return {
      app: get("package"),
      text: get("text"),
      label: get("content-desc"),
      isField: get("class").endsWith("EditText"),
      at: `${Math.round((left + right) / 2)} ${Math.round((top + bottom) / 2)}`,
    };
  });
}

/** Android's own screens over the app: its file pickers and its share menu.
    `device` returns the connection, which changes when the app is opened again. */
export function phone(device) {
  /** Waits for the text or label `name` outside the app, and returns it. */
  const find = async (name) => {
    const end = Date.now() + STEP_LIMIT;
    while (Date.now() < end) {
      const all = await onScreen(device());
      const named = (node) => node.text === name || node.label === name;
      const found = all.find((node) => node.app !== PACKAGE && named(node));
      if (found) return found;
    }
    throw new Error(`"${name}" is not on the phone's screen.`);
  };
  const tap = async (name) => shell(device(), `input tap ${(await find(name)).at}`);
  /** Waits until the app is in front again. */
  const backInApp = async () => {
    const end = Date.now() + STEP_LIMIT;
    while (Date.now() < end) {
      const top = await shell(device(), "dumpsys activity activities | grep topResumedActivity");
      if (top.includes(`${PACKAGE}/`)) return;
    }
    throw new Error("The app is not in front.");
  };
  /** Shows Downloads in a file picker, wherever it opened. */
  const goToDownloads = async () => {
    await find("Show roots");
    const inDownloads = (await onScreen(device())).some((node) => node.text === "Files in Downloads");
    if (inDownloads) return;
    await tap("Show roots");
    await find("Open from");
    await tap("Downloads");
    await find("Files in Downloads");
  };
  return {
    find,
    backInApp,
    async cancel() {
      await find("Show roots");
      await shell(device(), "input keyevent KEYCODE_BACK");
      await backInApp();
    },
    /** Saves to Downloads under the name the app gives, which it returns. */
    async save() {
      await goToDownloads();
      const name = (await onScreen(device())).find((node) => node.isField).text;
      await tap("SAVE");
      await backInApp();
      return name;
    },
    async pick(name) {
      await goToDownloads();
      await tap(name);
      await backInApp();
    },
    async back() {
      await shell(device(), "input keyevent KEYCODE_BACK");
      await backInApp();
    },
    shell: (command) => shell(device(), command),
  };
}

/** Whether the app's window asks Android to keep the screen on. */
export async function keepsScreenOn(device) {
  const windows = await shell(device, "dumpsys window windows");
  const own = windows.split(/Window #\d+ /).find((text) => /^\S+ \S+ (\S+)\}/.exec(text)?.[1].startsWith(`${PACKAGE}/`));
  if (!own) throw new Error("The app has no window.");
  return /^\s*fl=.*\bKEEP_SCREEN_ON\b/m.test(own);
}

/** Never picks another device: a phone may hold someone's real data. */
async function findEmulator() {
  let found;
  for (const device of await _android.devices()) {
    if (!found && (await shell(device, "getprop ro.boot.qemu.avd_name")) === AVD) {
      found = device;
    } else {
      await device.close();
    }
  }
  if (!found) throw new Error(`The ${AVD} emulator is not running.`);
  return found;
}

async function shell(device, command) {
  return (await device.shell(command)).toString().trim();
}
