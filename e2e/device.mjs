// Opens the installed debug build on the `poker_beta` emulator. Any error the
// page throws, such as a panic in the app, ends the script as failed.
import { _android } from "playwright-core";

const PACKAGE = "io.pokertracker.mobile";
const AVD = "poker_beta";
const TIMEOUT = 15_000;
/** The app ignores presses for 300 ms after a screen or sheet opens or closes,
    and the button of a confirmation for 500. */
const LOOK = 550;

/**
 * Starts the app again and returns Playwright's Android `device` and the app's
 * `page`. `fresh` erases the app's data first. Finish with `closeApp`.
 */
export async function openApp({ fresh }) {
  const device = await findEmulator();
  await shell(device, `am force-stop ${PACKAGE}`);
  if (fresh) {
    const result = await shell(device, `pm clear ${PACKAGE}`);
    if (result !== "Success") {
      throw new Error(`Could not clear the app's data. Is it installed? ${result}`);
    }
  }
  await shell(device, `am start -W -n ${PACKAGE}/.MainActivity`);
  // By process, because the page of a killed one can still be listed.
  const pid = await shell(device, `pidof ${PACKAGE}`);
  const socketName = `webview_devtools_remote_${pid}`;
  const webView = await device.webView({ socketName }, { timeout: TIMEOUT });
  const page = await webView.page();
  page.setDefaultTimeout(TIMEOUT);
  page.on("pageerror", (error) => {
    console.error("The page threw an error:", error);
    process.exit(1);
  });
  // By default Playwright makes every page think the phone is in light mode.
  await page.emulateMedia({
    colorScheme: null,
    contrast: null,
    forcedColors: null,
    reducedMotion: null,
  });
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

/** Disconnects, after leaving late page errors the time to show up. */
export async function closeApp({ device, page }) {
  await page.waitForTimeout(300);
  await device.close();
}

/**
 * Makes every save take `delay` ms more, and the next `failures` fail with
 * `error` (a `CommandError`) if given. Only in this page, until it is loaded
 * again. The actions sent from now on are listed in the page's `window.saves`.
 */
export async function changeSaves(page, { delay = 0, error, failures = 1_000 }) {
  await page.evaluate(
    ([delay, error, failures]) => {
      window.realInvoke ??= window.__TAURI__.core.invoke;
      window.saves = [];
      const invoke = async (command, args) => {
        if (command === "apply") {
          window.saves.push(args.action);
          await new Promise((resolve) => setTimeout(resolve, delay));
          if (error && failures-- > 0) throw error;
        }
        return window.realInvoke(command, args);
      };
      const value = { core: { invoke } };
      Object.defineProperty(window, "__TAURI__", { configurable: true, value });
    },
    [delay, error, failures],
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

/** Kills the app, as Android or the user might. */
export async function forceStop(device) {
  await shell(device, `am force-stop ${PACKAGE}`);
}

/** Whether the keyboard is open. */
export async function keyboardIsOpen(device) {
  return (await shell(device, "dumpsys input_method")).includes("mInputShown=true");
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
