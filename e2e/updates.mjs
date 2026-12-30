// The update notice, and what Settings says about the pre-release. GitHub is played
// by this script. It runs the cases of the app it drives: stable, or PRE with
// APP_PACKAGE=io.pokertracker.mobile.pre. Give the names of cases to run only those.
import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";

import { ACTIVITY, adb, changeSaves, closeApp, disconnect, openApp } from "./device.mjs";

const HOME = "http://tauri.localhost/";
const API = "https://api.github.com/repos/j-i-rojas/PokerTracker/releases";
const DOWNLOADS = "https://github.com/j-i-rojas/PokerTracker/releases/download";
const MAIN = ["Games", "Tourneys", "Players", "Settings"];
/** The app gives up on GitHub after this. */
const LIMIT = 10_000;
const NO_PRE =
  "There is no pre-release to download right now. Check your connection, or try later.";
const NO_STABLE =
  "There is no stable app to download right now. Check your connection, or try later.";
const NO_BROWSER = "Your browser couldn't be opened. Try again.";

const { device, page } = await openApp({ fresh: true });
const { version } = await page.evaluate(() => window.__TAURI__.core.invoke("app_info"));
const isPre = version.includes("-pre.");

const sheet = () => page.getByRole("dialog");
const button = (name) => page.getByRole("button", { name, exact: true });
const inSheet = (name) => sheet().getByRole("button", { name, exact: true });
const goTo = (name) => page.getByRole("link", { name, exact: true }).click();
const title = (name) => page.getByRole("heading", { name, exact: true, level: 1 });
const notice = () => page.locator(".update");
const see = (text) => page.getByText(text, { exact: true }).waitFor();
const wait = (ms) => page.waitForTimeout(ms);
const invoke = (command, args) =>
  page.evaluate(([command, args]) => window.__TAURI__.core.invoke(command, args), [command, args]);
const send = (action) => invoke("apply", { action });

// GitHub ------------------------------------------------------------------

/** A release as GitHub's API describes it, trimmed. */
function release(version) {
  const tag = `v${version}`;
  const pre = version.includes("-pre.");
  const name = pre ? "poker-tracker-pre.apk" : "poker-tracker.apk";
  return {
    tag_name: tag,
    draft: false,
    prerelease: pre,
    assets: [{ name, browser_download_url: `${DOWNLOADS}/${tag}/${name}` }],
  };
}
const apk = (version) => release(version).assets[0].browser_download_url;

const json = (value) => ({ body: JSON.stringify(value) });
const NOT_FOUND = { status: 404, ...json({ message: "Not Found" }) };
const NEWER = isPre ? "0.9.0-pre.120" : "0.9.0";
const OTHER = isPre ? "0.8.0" : "0.8.0-pre.7";

/** What GitHub has published of each app. */
const published = (stable, pre) => (url) =>
  url.endsWith("/latest")
    ? stable
      ? json(release(stable))
      : NOT_FOUND
    : json([pre, stable].filter(Boolean).map(release));
const newer = isPre ? published(OTHER, NEWER) : published(NEWER, OTHER);
const nothing = published();

let github = nothing;
let asked = [];
/** Lets the answers go that wait. Without them, GitHub answers at once. */
let letGo = null;
let held = null;
function hold() {
  held = new Promise((resolve) => {
    letGo = () => {
      held = null;
      resolve();
    };
  });
}

async function playGitHub(route) {
  asked.push(route.request().url());
  const answer = github(route.request().url());
  await held;
  // Fails if the app has given up in the meantime.
  if (answer === "offline") await route.abort("internetdisconnected").catch(() => {});
  else if (answer !== "never") {
    const headers = { "access-control-allow-origin": "*", ...answer.headers };
    await route.fulfill({ status: 200, ...answer, headers }).catch(() => {});
  }
}
await page.route("https://api.github.com/**", playGitHub);

// The page's own requests, to see that it gives them up. `slowBody` makes the
// answer begin at once and never end, which `route` can't do.
await page.addInitScript(() => {
  const real = window.fetch;
  window.asks = [];
  window.fetch = async (input, init) => {
    const url = input.url ?? String(input);
    if (!url.startsWith("https://api.github.com/")) return real.call(window, input, init);
    const signal = init?.signal ?? input.signal;
    const ask = { at: performance.now(), gaveUpAfter: null };
    window.asks.push(ask);
    signal?.addEventListener("abort", () => (ask.gaveUpAfter = performance.now() - ask.at));
    const response = await real.call(window, input, init);
    if (!sessionStorage.slowBody) return response;
    const body = new ReadableStream({
      start(control) {
        control.enqueue(new TextEncoder().encode("{"));
        signal?.addEventListener("abort", () => control.error(signal.reason));
      },
    });
    return new Response(body, { status: 200 });
  };
});

// Helpers -----------------------------------------------------------------

/** Loads the app again with GitHub answering `answer`. */
async function load(answer, { slowBody = false } = {}) {
  github = answer;
  asked = [];
  await page.evaluate((slow) => {
    if (slow) sessionStorage.slowBody = "yes";
    else delete sessionStorage.slowBody;
  }, slowBody);
  await page.goto(HOME);
  await title("Games").waitFor();
}

/** Takes the place of the browser. Lists what it should open in `window.opened`. */
async function fakeBrowser({ delay = 0, broken = false } = {}) {
  await page.evaluate(
    ([delay, broken]) => {
      window.realInvoke ??= window.__TAURI__.core.invoke;
      window.opened = [];
      const invoke = async (command, args) => {
        if (command !== "open_link") return window.realInvoke(command, args);
        window.opened.push(args.url);
        await new Promise((resolve) => setTimeout(resolve, delay));
        if (broken) throw "no browser";
      };
      const value = { core: { invoke } };
      Object.defineProperty(window, "__TAURI__", { configurable: true, value });
    },
    [delay, broken],
  );
}
const opened = () => page.evaluate(() => window.opened);

async function noNotice(why) {
  assert.equal(await notice().count(), 0, why);
}
/** Without a notice its place is still there, for screen readers, but takes no room. */
async function emptyPlace(why) {
  const place = await page.locator(".update-place").evaluate((place) => {
    const above = place.previousElementSibling.getBoundingClientRect();
    const below = place.nextElementSibling.getBoundingClientRect();
    const usual = getComputedStyle(place.parentElement).rowGap;
    return { hidden: !place.checkVisibility(), gap: below.top - above.bottom, usual: parseFloat(usual) };
  });
  assert.equal(place.hidden, false, why);
  assert.ok(Math.abs(place.gap - place.usual) < 1, `${why}: a gap of ${place.gap}`);
}
/** Until GitHub was asked, and the page had the time to do something with it. */
async function untilAsked() {
  while (!asked.length) await wait(50);
  await wait(500);
}

const box = (locator) =>
  locator.evaluate((element) => {
    const { x, y, width, height } = element.getBoundingClientRect();
    return { x, y, width, height };
  });

/** Nothing is cut off or wider than the screen, and buttons are big enough. */
async function fits(locator) {
  // A sheet slides in.
  await wait(300);
  const problems = await locator.evaluate((element) =>
    [element, ...element.querySelectorAll("*")].flatMap((part) => {
      const { left, right, width, height } = part.getBoundingClientRect();
      const small = part.matches("button") && (width < 48 || height < 48);
      const cut = !part.childElementCount && part.clientWidth > 1 && part.scrollWidth > part.clientWidth;
      if (left < 0 || right > innerWidth + 1 || cut) return [`${part.outerHTML} doesn't fit`];
      return small ? [`${part.outerHTML} is small`] : [];
    }),
  );
  assert.deepEqual(problems, []);
}

/** Nothing covers it, such as the buttons at the bottom of a screen. */
async function inSight(locator) {
  await wait(300);
  const seen = await locator.evaluate((element) => {
    const { left, right, top, bottom } = element.getBoundingClientRect();
    return [top + 2, bottom - 2].every((y) =>
      element.contains(document.elementFromPoint((left + right) / 2, y)),
    );
  });
  assert.ok(seen, `${await locator.innerText()} can't be seen`);
}

/** A cash game with a buy-in, an elimination that runs, and enough people to
    scroll. */
async function fill() {
  const data = await invoke("load");
  if (data.cash_games.length) return data;
  const people = [];
  for (let n = 1; n <= 16; n++) {
    people.push(randomUUID());
    await send({ AddPlayer: { id: people.at(-1), name: `Player ${n}` } });
  }
  const tourney = randomUUID();
  await send({ CreateCashTourney: { id: tourney, name: "Winter" } });
  const game = randomUUID();
  await send({
    CreateCashGame: {
      id: game,
      date: "2025-12-26",
      name: "Friday",
      bank: people[0],
      tourney,
      chip_set: data.settings.chip_set,
      usual_buy_in: data.settings.usual_buy_in,
      players: people.slice(0, 3),
    },
  });
  await send({ AddBuyIn: { game, player: people[0], buy_in: randomUUID(), amount: 1_000_000 } });
  const elimination = randomUUID();
  await send({
    CreateElimination: {
      id: elimination,
      setup: {
        date: "2025-12-27",
        name: "Knockout",
        bank: people[0],
        players: people.slice(0, 3),
        buy_in: 1_000_000,
        starting_chips: 5_000,
        levels: [{ small: 25, big: 50, minutes: 15 }],
        split: [100],
      },
    },
  });
  return invoke("load");
}

// Cases of both apps --------------------------------------------------------

const both = {
  /** On the four main screens, and nowhere else. */
  async newerVersion() {
    const data = await fill();
    await load(newer);
    assert.deepEqual(asked, [isPre ? `${API}?per_page=30` : `${API}/latest`]);
    for (const name of [...MAIN, "Games"]) {
      await goTo(name);
      await title(name).waitFor();
      await see(`Version ${NEWER} is available.`);
      await see("Your browser downloads it; open the file and choose Update. Your data stays.");
      await fits(notice());
    }
    const [game] = data.cash_games;
    const [event] = data.eliminations;
    const inside = [
      `/cash/${game.id}`,
      `/cash/${game.id}/count`,
      `/cash/${game.id}/count/${game.seats[0].player}`,
      `/elimination/${event.id}`,
      `/tourneys/cash/${data.cash_tourneys[0].id}`,
      `/players/${data.players[0].id}`,
      "/games/new",
    ];
    for (const path of inside) {
      await page.evaluate((path) => {
        history.pushState(null, "", path);
        dispatchEvent(new PopStateEvent("popstate"));
      }, path);
      for (const name of MAIN) await title(name).waitFor({ state: "detached" });
      await page.locator("h1").waitFor();
      await wait(100);
      await noNotice(path);
    }
    assert.equal(asked.length, 1, "asked once, whatever screens are opened");
  },

  async later() {
    await load(newer);
    await button("Later").click();
    for (const name of [...MAIN.slice(1), "Games"]) {
      await noNotice(name);
      await goTo(name);
      await title(name).waitFor();
    }
    await noNotice("Games again");
    await load(newer);
    await notice().waitFor();
  },

  async download() {
    await load(newer);
    await notice().waitFor();
    await fakeBrowser({ delay: 1_000 });
    await button("Download").click();
    await button("Download").click({ force: true }).catch(() => {});
    await wait(1_500);
    assert.deepEqual(await opened(), [apk(NEWER)]);
    assert.equal(await page.getByRole("alert").count(), 0);

    await fakeBrowser({ broken: true });
    await button("Download").click();
    await page.getByRole("alert").getByText(NO_BROWSER).waitFor();
    await fits(notice());
    await fakeBrowser();
    await button("Download").click();
    await page.getByText(NO_BROWSER).waitFor({ state: "detached" });
    assert.deepEqual(await opened(), [apk(NEWER)]);
  },

  /** The app opens, and says nothing. */
  async badAnswers() {
    const wifi = {
      headers: { "content-type": "text/html" },
      body: "<html>Log in to the Wi-Fi</html>",
    };
    const answers = {
      offline: () => "offline",
      refused: () => ({ status: 403, ...newer(asked[0]) }),
      notFound: nothing,
      html: () => wifi,
      empty: () => ({ body: "" }),
      sameVersion: isPre ? published(OTHER, version) : published(version, OTHER),
    };
    for (const [name, answer] of Object.entries(answers)) {
      await load(answer);
      await untilAsked();
      await noNotice(name);
      await emptyPlace(name);
      assert.equal(await page.getByRole("alert").count(), 0, name);
      assert.equal(asked.length, 1, `${name}: it doesn't try again`);
    }
    // Really without internet: `openApp` keeps the app off the network.
    await page.unroute("https://api.github.com/**");
    const failed = page.waitForEvent("requestfailed", (request) => request.url().startsWith(API));
    await load(newer);
    await failed;
    await wait(500);
    await noNotice("no internet");
    await page.route("https://api.github.com/**", playGitHub);
  },

  /** An answer that never comes, or that never ends. */
  async noAnswer() {
    const normal = Date.now();
    await load(nothing);
    const usual = Date.now() - normal;
    for (const how of [{ slowBody: false }, { slowBody: true }]) {
      const start = Date.now();
      await load(how.slowBody ? newer : () => "never", how);
      const took = Date.now() - start;
      assert.ok(took < usual + 1_500, `it opened in ${took} ms, and usually in ${usual}`);
      await goTo("Players");
      await title("Players").waitFor();
      await wait(LIMIT);
      const [ask, ...more] = await page.evaluate(() => window.asks);
      assert.deepEqual(more, []);
      assert.ok(Math.abs(ask.gaveUpAfter - LIMIT) < 1_000, `gave up after ${ask.gaveUpAfter} ms`);
      await noNotice(JSON.stringify(how));
      assert.equal(await page.getByRole("alert").count(), 0);
    }
  },

  /** While the host records a buy-in, and while a player is added on a main
      screen. */
  async duringASheet() {
    const data = await fill();
    const places = [
      {
        async open() {
          await page.getByRole("link", { name: /Friday/ }).click();
          await button("Add money for Player 2").click();
          return sheet().getByLabel(/Money received/);
        },
        typed: "12,3",
      },
      {
        async open() {
          await goTo("Players");
          await button("Add player").click();
          return sheet().getByLabel("Name");
        },
        typed: "Ann",
        // Where the notice belongs, it waits for the sheet to close.
        after: true,
      },
    ];
    for (const { open, typed, after } of places) {
      hold();
      await load(newer);
      const field = await open();
      await field.click();
      await field.fill(typed);
      await field.evaluate((field) => field.setSelectionRange(1, 2));
      await wait(1_000);
      const look = () =>
        page.evaluate(() => {
          const place = (element) => JSON.stringify(element.getBoundingClientRect());
          const field = document.activeElement;
          const main = document.querySelector("main");
          return {
            focus: field.tagName + field.id,
            value: field.value,
            selected: [field.selectionStart, field.selectionEnd],
            field: place(field),
            sheet: place(document.querySelector("dialog")),
            buttons: [...document.querySelectorAll("button")].map(place),
            under: [main.scrollTop, main.scrollHeight, main.clientHeight],
          };
        });
      const before = await look();
      assert.equal(before.value, typed);
      letGo();
      // Every frame of the next second.
      for (let n = 0; n < 10; n++) {
        await wait(100);
        assert.deepEqual(await look(), before);
      }
      await noNotice("not yet");
      await inSheet("Close").click();
      if (after) await notice().waitFor();
      else {
        await wait(500);
        await noNotice("in a game");
      }
    }
    assert.equal((await invoke("load")).players.length, data.players.length);
  },

  /** A field on the screen itself stays where it is. */
  async whileTypingInSettings() {
    hold();
    await load(newer);
    await goTo("Settings");
    const field = page.getByLabel("Currency symbol");
    await field.click();
    await field.fill("€");
    await wait(1_000);
    const before = await box(field);
    letGo();
    await wait(1_000);
    assert.deepEqual(await box(field), before);
    assert.ok(await field.evaluate((field) => field === document.activeElement));
    await noNotice("while a field is in use");
    await goTo("Games");
    await notice().waitFor();
  },

  /** A finger that is about to tap reaches neither the notice nor another row. */
  async underAFinger() {
    await fill();
    await load(newer);
    await goTo("Players");
    const at = await box(button("Download"));
    const spot = [at.x + at.width / 2, at.y + at.height / 2];

    // Pressed before the notice came, and let go after.
    hold();
    await load(newer);
    await fakeBrowser();
    await goTo("Players");
    await wait(600);
    await page.mouse.move(...spot);
    await page.mouse.down();
    letGo();
    await notice().waitFor();
    await page.mouse.up();
    await wait(300);
    assert.deepEqual(await opened(), []);
    assert.equal(await sheet().count(), 0);
    await title("Players").waitFor();

    // Pressed as soon as the notice is there.
    hold();
    await load(newer);
    await fakeBrowser();
    await goTo("Players");
    await wait(600);
    await page.evaluate(([x, y]) => {
      window.tapped = 0;
      new MutationObserver((_, observer) => {
        if (!document.querySelector(".update")) return;
        observer.disconnect();
        document.addEventListener("click", () => window.tapped++, { once: true });
      }).observe(document.body, { childList: true, subtree: true });
    }, spot);
    letGo();
    await notice().waitFor();
    await page.mouse.click(...spot);
    await wait(300);
    assert.deepEqual(await opened(), []);
    assert.equal(await page.evaluate(() => window.tapped), 0);
    await title("Players").waitFor();

    // Someone who means it.
    await button("Download").click();
    await wait(300);
    assert.deepEqual(await opened(), [apk(NEWER)]);
  },

  /** What is being read down a list stays where it is. */
  async scrolledDown() {
    await fill();
    hold();
    await load(newer);
    await goTo("Players");
    const row = page.getByText("Player 9", { exact: true });
    await row.evaluate((row) => row.scrollIntoView({ block: "center" }));
    await wait(500);
    const before = await box(row);
    letGo();
    await notice().waitFor({ state: "attached" });
    await wait(500);
    const now = await box(row);
    assert.ok(Math.abs(now.y - before.y) <= 1, `it moved from ${before.y} to ${now.y}`);
  },

  async oncePerLoad() {
    await load(newer);
    await notice().waitFor();
    for (let n = 0; n < 2; n++) {
      adb(device, "shell", "input keyevent KEYCODE_HOME");
      await wait(1_000);
      adb(device, "shell", `am start -W -n ${ACTIVITY}`);
      await wait(1_000);
    }
    // While connected, the page believes that it never left the front.
    await page.evaluate(() => {
      for (const name of ["visibilitychange", "resume"]) document.dispatchEvent(new Event(name));
      for (const name of ["focus", "pageshow", "online"]) dispatchEvent(new Event(name));
    });
    await wait(1_500);
    assert.equal(asked.length, 1);
    await notice().waitFor();
  },

  /** A save that is slow or fails is none of the notice's business. */
  async besideASave() {
    await fill();
    hold();
    await load(newer);
    await goTo("Players");
    await changeSaves(page, { delay: 1_500 });
    await button("Add player").click();
    await sheet().getByLabel("Name").fill("Zoe");
    await inSheet("Add").click();
    letGo();
    await sheet().getByText("Zoe added").waitFor();
    await inSheet("Close").click();
    await notice().waitFor();
    await page.getByText("Zoe", { exact: true }).waitFor();
    const { id } = (await invoke("load")).players.find((player) => player.name === "Zoe");
    await send({ DeletePlayer: { id } });
  },
};

// Cases of one app ----------------------------------------------------------

/** What `start` looks up in GitHub, both apps do alike. `press` taps the button,
    and `find` returns it. */
async function looksUp({ find, press, none, address, from }) {
  // Nothing published yet.
  await press();
  await see(none);
  await inSight(page.getByText(none));
  assert.deepEqual(asked.splice(0), [from]);
  assert.ok(await find().isEnabled());

  // Slow, and tapped again meanwhile.
  github = newer;
  hold();
  await fakeBrowser();
  await press();
  await see("Looking for the download…");
  await inSight(page.getByText("Looking for the download…"));
  assert.equal(await page.getByText(none).count(), 0);
  assert.ok(await find().isDisabled());
  const { x, y, width, height } = await box(find());
  await page.mouse.click(x + width / 2, y + height / 2);
  await wait(500);
  assert.deepEqual(await opened(), []);
  assert.deepEqual(asked.splice(0), [from]);
  letGo();
  await page.getByText("Looking for the download…").waitFor({ state: "detached" });
  await wait(300);
  assert.deepEqual(await opened(), [address]);
}

const stable = {
  async tryThePre() {
    await load(nothing);
    await goTo("Settings");
    await see(`Version ${version}`);
    for (const name of MAIN) {
      await goTo(name);
      await title(name).waitFor();
      assert.equal(await page.getByText("PRE", { exact: true }).count(), 0);
    }
    await untilAsked();
    asked = [];
    await button("Try the pre-release").click();
    const text = (await sheet().innerText()).replace(/\s+/g, " ");
    assert.ok(
      text.includes(
        "This version may break. It is where new things are tested, and it can lose what you " +
          "record in it. It installs as a separate app, Poker Tracker PRE, with its own data. " +
          "This app and your history stay as they are. Record real nights here. To try it with " +
          "your games, export here and import there.",
      ),
      text,
    );
    assert.deepEqual(asked, [], "nothing is looked up before it is asked for");
    await fits(sheet());
    await inSheet("Cancel").click();
    await sheet().waitFor({ state: "detached" });

    await button("Try the pre-release").click();
    await looksUp({
      find: () => inSheet("Download PRE"),
      press: () => inSheet("Download PRE").click(),
      none: NO_PRE,
      address: apk(OTHER),
      from: `${API}?per_page=30`,
    });
    await sheet().waitFor({ state: "detached" });

    await fakeBrowser({ broken: true });
    await button("Try the pre-release").click();
    await inSheet("Download PRE").click();
    await sheet().getByText(NO_BROWSER).waitFor();
    for (const answer of ["offline", { status: 403, body: "[]" }, { body: "<html>" }]) {
      github = () => answer;
      await inSheet("Download PRE").click();
      await see(NO_PRE);
    }
    await fits(sheet());

    // Closed while it looks: then the browser must not open.
    github = newer;
    hold();
    await fakeBrowser();
    await inSheet("Download PRE").click();
    await inSheet("Cancel").click();
    letGo();
    await wait(700);
    assert.deepEqual(await opened(), []);
  },

  async preLookupGivesUp() {
    await load(nothing);
    await untilAsked();
    github = () => "never";
    await goTo("Settings");
    await button("Try the pre-release").click();
    await inSheet("Download PRE").click();
    await wait(LIMIT - 1_500);
    assert.ok(await inSheet("Download PRE").isDisabled());
    await see(NO_PRE);
  },
};

const pre = {
  async label() {
    await load(nothing);
    for (const name of [...MAIN, "Games"]) {
      await goTo(name);
      await title(name).waitFor();
      const label = page.getByText("PRE", { exact: true });
      const [a, b] = [await box(title(name)), await box(label)];
      assert.ok(b.x >= a.x + a.width, "beside the title");
      assert.ok(b.y < a.y + a.height && b.y + b.height > a.y, "on its line");
      await fits(page.locator(".top"));
      const lines = await title(name).evaluate(
        (title) => title.getBoundingClientRect().height / parseFloat(getComputedStyle(title).lineHeight),
      );
      assert.ok(lines < 1.5, `${name} is in one piece`);
    }
  },

  async goBack() {
    await load(nothing);
    await untilAsked();
    asked = [];
    await goTo("Settings");
    await see(`Version ${version}`);
    assert.equal(await button("Try the pre-release").count(), 0);
    const text = (await page.locator("main").innerText()).replace(/\s+/g, " ");
    assert.ok(
      text.includes(
        "This is the pre-release. To go back, open Poker Tracker: it still has its own data. " +
          "You can uninstall this app; that erases only what you recorded here. To take games " +
          "with you, export here and import there. That replaces everything there, and works " +
          "only if that version can already read them.",
      ),
      text,
    );
    const download = () => button("Download the stable app");
    await looksUp({
      find: download,
      press: () => download().click(),
      none: NO_STABLE,
      address: apk(OTHER),
      from: `${API}/latest`,
    });
    await fakeBrowser({ broken: true });
    await download().click();
    await see(NO_BROWSER);
    await fits(page.locator("main"));

    // Left while it looks: then the browser must not open.
    hold();
    await fakeBrowser();
    await download().click();
    await goTo("Games");
    letGo();
    await wait(700);
    assert.deepEqual(await opened(), []);
  },
};

const cases = { ...both, ...(isPre ? pre : stable) };
const chosen = process.argv.slice(2);
try {
  for (const name of chosen.length ? chosen : Object.keys(cases)) {
    if (!cases[name]) throw new Error(`${version} has no case called ${name}.`);
    await cases[name]();
    console.log(`updates: ${name} passed`);
  }
  await closeApp({ device, page });
  console.log(`updates: passed for ${version}`);
} catch (error) {
  // First, since disconnecting can hang.
  console.error(error);
  process.exitCode = 1;
  await disconnect(device);
}
