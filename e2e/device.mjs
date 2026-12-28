// Opens the installed debug build on the `poker_beta` emulator.
import { _android } from "playwright-core";

const PACKAGE = "io.pokertracker.mobile";
const AVD = "poker_beta";
const TIMEOUT = 15_000;

/**
 * Starts the app again and returns Playwright's Android `device` and the app's
 * `page`. `fresh` erases the app's data first. Finish with `device.close()`.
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
  // By default Playwright makes every page think the phone is in light mode.
  await page.emulateMedia({
    colorScheme: null,
    contrast: null,
    forcedColors: null,
    reducedMotion: null,
  });
  return { device, page };
}

/** Kills the app, as Android or the user might. */
export async function forceStop(device) {
  await shell(device, `am force-stop ${PACKAGE}`);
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
