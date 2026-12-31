// The TV's page, in Chrome on this computer. It needs no emulator. Give the names
// of cases to run only those. The pictures it takes are in e2e/shots.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createServer } from "node:http";
import { mkdirSync, readFileSync } from "node:fs";
import { extname } from "node:path";
import { fileURLToPath } from "node:url";

import { chromium } from "playwright-core";

const folder = (path) => fileURLToPath(new URL(path, import.meta.url));
const DIST = folder("../tv/dist/");
const SAMPLES = folder("../crates/tv/tests/data/v1/");
const SHOTS = folder("shots/");
const SIZES = [
  { width: 1920, height: 1080 },
  { width: 1280, height: 720 },
];
const TYPES = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".css": "text/css",
  ".wasm": "application/wasm",
  ".woff2": "font/woff2",
};
const LONG = "Maximiliana Alejandrina von Hohenzollern"; // 40 letters
assert.equal(LONG.length, 40);

const sample = (name) => JSON.parse(readFileSync(`${SAMPLES}${name}.json`, "utf8"));

/** Each case gets `page`, already open, and `say`, which plays the phone. */
const cases = {
  async elimination({ page, say, see, shot }) {
    await say(sample("elimination"));
    const texts = ["Level 3", "Blinds 300 / 600", "Next 500 / 1,000", "4 of 6 still in", "Sofia", "5th"];
    for (const text of texts) await see(text);
    assert.equal(await page.locator(".tag").count(), 0);
    const before = await seconds(page);
    assert.ok(before >= 720 && before <= 722, `${before} seconds left`);
    await shot();
    await page.waitForTimeout(1_500);
    const passed = before - (await seconds(page));
    assert.ok(passed === 1 || passed === 2, `${passed} seconds passed`);
  },

  async paused({ page, say, see }) {
    const message = sample("elimination");
    Object.assign(message.screen, { tag: "Paused" });
    message.screen.timer = { level: 2, elapsed_ms: 178_000, running_since: null };
    await say(message);
    await see("Paused");
    await standsStill(page, 722);
  },

  async notStarted({ page, say, see, shot }) {
    const message = sample("elimination");
    Object.assign(message.screen, { tag: "Not started" });
    message.screen.timer = { level: 0, elapsed_ms: 0, running_since: null };
    await say(message);
    await see("Not started");
    await see("Level 1");
    await shot();
    await standsStill(page, 900);
  },

  /** The TV's clock has nothing to do with the phone's. */
  async otherClock({ page, say }) {
    for (const hours of [-5, 3]) {
      const message = sample("elimination");
      message.now_ms += hours * 3_600_000;
      message.screen.timer.running_since += hours * 3_600_000;
      await say(message);
      await page.waitForTimeout(300);
      const left = await seconds(page);
      assert.ok(left >= 721 && left <= 722, `${left} seconds left`);
    }
  },

  /** A level starts by itself, and one that passed while the page stood still
      shows at once but is not announced. */
  async levels({ page, say, see }) {
    await page.evaluate(() => {
      window.notes = 0;
      const start = OscillatorNode.prototype.start;
      OscillatorNode.prototype.start = function (...args) {
        window.notes++;
        return start.apply(this, args);
      };
    });
    const message = sample("elimination");
    message.screen.timer = { level: 0, elapsed_ms: 899_000, running_since: message.now_ms };
    await say(message);
    await see("Level 1");
    await see("Level 2");
    assert.equal(await page.evaluate(() => window.notes), 1);
    await say(message);
    await see("Level 1");
    await page.waitForTimeout(100);
    await page.evaluate(() => {
      const end = Date.now() + 3_000;
      while (Date.now() < end);
    });
    await see("Level 2");
    assert.equal(await page.evaluate(() => window.notes), 1);
  },

  async end({ page, say, see, shot }) {
    await say(sample("end"));
    for (const text of ["Lucia wins", "$60,000 pot, split 50 / 30 / 20", "6 played"]) await see(text);
    assert.equal(await page.locator(".prize", { hasText: "$30,000" }).count(), 1);
    assert.equal(await page.locator(".row .amount").count(), 3);
    await shot();
    // An undone knockout.
    await say(sample("elimination"));
    await see("4 of 6 still in");
  },

  async empty({ page, say, see, shot }) {
    const isEmpty = async () => {
      await see("Poker Tracker");
      await see("Choose what to show on the phone");
    };
    await isEmpty();
    await shot();
    await say(sample("elimination"));
    await see("Level 3");
    await say(sample("empty"));
    await isEmpty();
    assert.equal(await page.getByText("Level 3").count(), 0);
  },

  async tooNew({ say, see }) {
    await say({ v: 2 });
    await see("This phone's app is newer than this page. Try again in a few minutes.");
    await say(sample("elimination"));
    await see("Level 3");
    // Better the last thing that made sense than nothing.
    await say("no");
    await see("Level 3");
  },

  /** As when the phone is quicker than the page. */
  async early({ open }) {
    const { page, see } = await open({
      before: `(${(message) => {
        const said = setInterval(() => {
          if (!window.phoneSays) return;
          clearInterval(said);
          window.phoneSays(message);
        });
      }})(${JSON.stringify(JSON.stringify(sample("elimination")))})`,
    });
    await see("Level 3");
    await page.context().close();
  },

  async longest({ page, say, see, shot }) {
    const message = sample("elimination");
    const { screen } = message;
    const blinds = "999,999,999 / 999,999,999";
    screen.levels = [
      { level: { small: 999_999_999, big: 999_999_999, minutes: 999 }, title: "Level 50", blinds: `Blinds ${blinds}`, next: `Next ${blinds}` },
    ];
    screen.timer = { level: 0, elapsed_ms: 0, running_since: null };
    screen.tag = "Not started";
    screen.still_in = "12 of 24 still in";
    screen.players = Array.from({ length: 20 }, (_, n) => ({ name: `${n} ${LONG}`, place: n < 12 ? null : `${n + 1}th` }));
    screen.more = "and 4 more";
    await say(message);
    await see("999:00");
    await see("and 4 more");
    await shot("playing");
    await fits(page);

    const end = sample("end");
    Object.assign(end.screen, {
      name: LONG,
      winner: `${LONG} wins`,
      prize: "$9,999,999,999,999.99",
      pot: "$9,999,999,999,999.99 pot, split 30 / 20 / 10 / 10 / 10 / 5 / 5 / 5 / 5",
      played: "24 played",
      rows: Array.from({ length: 20 }, (_, n) => ({ place: `${n + 1}`, name: LONG, prize: n < 9 ? "$9,999,999,999,999.99" : null })),
      more: "and 4 more",
    });
    await say(end);
    await see("24 played");
    await shot("end");
    await fits(page);
    // One word, which can't go on in the next line as it is.
    end.screen.winner = `${"M".repeat(40)} wins`;
    await say(end);
    await see(end.screen.winner);
    await shot("word");
    await fits(page);
  },

  async tooOld({ open }) {
    const { page } = await open({ block: "**/*.wasm" });
    await page.getByText("This TV is too old to show Poker Tracker").waitFor({ state: "visible", timeout: 10_000 });
    await page.context().close();
  },
};

/** What the clock says, in seconds. */
async function seconds(page) {
  const [minutes, rest] = (await page.locator(".clock").innerText()).split(":").map(Number);
  return minutes * 60 + rest;
}

async function standsStill(page, expected) {
  assert.equal(await seconds(page), expected);
  await page.waitForTimeout(1_500);
  assert.equal(await seconds(page), expected);
}

/**
 * Fails if any text is wider than its place, unless it ends in "…" there, if any
 * is outside its box or the screen, or if two are on top of each other.
 */
async function fits(page) {
  const problems = await page.evaluate(async () => {
    await document.fonts.ready;
    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
    const problems = [];
    const inside = (a, b) =>
      a.left >= b.left - 1 && a.right <= b.right + 1 && a.top >= b.top - 1 && a.bottom <= b.bottom + 1;
    /** Without its padding at the sides. */
    const within = (box) => {
      const { left, top, right, bottom } = box.getBoundingClientRect();
      const style = getComputedStyle(box);
      return { left: left + parseFloat(style.paddingLeft), top, right: right - parseFloat(style.paddingRight), bottom };
    };
    const screen = { left: 0, top: 0, right: innerWidth, bottom: innerHeight };
    const texts = new Map();
    const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    while (walk.nextNode()) {
      const node = walk.currentNode;
      if (!node.data.trim() || ["SCRIPT", "STYLE"].includes(node.parentElement.tagName)) continue;
      let place = node.parentElement;
      while (getComputedStyle(place).display === "inline") place = place.parentElement;
      texts.set(place, (texts.get(place) ?? "") + node.data);
      const range = document.createRange();
      range.selectNodeContents(node);
      const { width } = range.getBoundingClientRect();
      const room = place.getBoundingClientRect().width;
      const isCut = getComputedStyle(place).textOverflow === "ellipsis";
      if (!isCut && width > room + 1) problems.push(`"${node.data}" is ${width} wide in ${room}`);
      if (isCut && room < parseFloat(getComputedStyle(place).fontSize) * 2) {
        problems.push(`"${node.data}" has only ${room} left`);
      }
    }
    const places = [...texts.keys()];
    for (const place of places) {
      const at = place.getBoundingClientRect();
      if (!inside(at, screen)) problems.push(`"${texts.get(place)}" leaves the screen`);
      const box = place.closest(".box");
      if (box && !inside(at, within(box))) problems.push(`"${texts.get(place)}" leaves its box`);
      const size = parseFloat(getComputedStyle(place).fontSize);
      if (size < innerWidth * 0.012) problems.push(`"${texts.get(place)}" is only ${size} high`);
    }
    for (const row of document.querySelectorAll(".row")) {
      const { height } = row.getBoundingClientRect();
      const size = parseFloat(getComputedStyle(row).fontSize);
      if (height < size * 1.2) problems.push(`a row of ${height} for text of ${size}`);
    }
    places.forEach((a, n) => {
      for (const b of places.slice(n + 1)) {
        if (a.contains(b) || b.contains(a)) continue;
        const [one, two] = [a.getBoundingClientRect(), b.getBoundingClientRect()];
        const across = Math.min(one.right, two.right) - Math.max(one.left, two.left);
        const down = Math.min(one.bottom, two.bottom) - Math.max(one.top, two.top);
        if (across > 1 && down > 1) problems.push(`"${texts.get(a)}" is over "${texts.get(b)}"`);
      }
    });
    return problems;
  });
  assert.deepEqual(problems, []);
}

const chosen = process.argv.slice(2);
for (const name of chosen) assert.ok(cases[name], `There is no case ${name}`);
execFileSync("trunk", ["build", "--release"], { cwd: folder("../tv"), stdio: ["ignore", "ignore", "inherit"] });
mkdirSync(SHOTS, { recursive: true });

// In a folder, as on GitHub Pages.
const server = createServer((request, response) => {
  const path = new URL(request.url, "http://localhost").pathname.replace(/^\/PokerTracker\/tv\//, "") || "index.html";
  try {
    const file = readFileSync(DIST + path);
    response.writeHead(200, { "Content-Type": TYPES[extname(path)] ?? "text/plain" }).end(file);
  } catch {
    response.writeHead(404).end();
  }
});
await new Promise((ready) => server.listen(0, "127.0.0.1", ready));
const address = `http://127.0.0.1:${server.address().port}/PokerTracker/tv/`;

const browser = await chromium.launch({
  channel: "chrome",
  args: ["--autoplay-policy=no-user-gesture-required", "--mute-audio"],
});

async function runAll(viewport) {
  const at = `${viewport.width}x${viewport.height}`;
  for (const [name, test] of Object.entries(cases)) {
    if (chosen.length && !chosen.includes(name)) continue;
    const open = async ({ before, block } = {}) => {
      const context = await browser.newContext({ viewport });
      const page = await context.newPage();
      page.setDefaultTimeout(5_000);
      // The library of Google Cast, which works only on a TV.
      await page.route("https://www.gstatic.com/**", (route) => route.abort());
      if (block) await page.route(block, (route) => route.abort());
      const errors = [];
      if (!block) page.on("pageerror", (error) => errors.push(error));
      if (before) await page.addInitScript(before);
      await page.goto(address);
      if (!block) await page.locator("#not-started").waitFor({ state: "detached" });
      const say = (message) =>
        page.evaluate((text) => window.phoneSays(text), typeof message === "string" ? message : JSON.stringify(message));
      const see = (text) => page.getByText(text, { exact: true }).first().waitFor();
      const shot = (part) =>
        page.screenshot({ path: `${SHOTS}tv-${name}${part ? `-${part}` : ""}-${at}.png` });
      return { page, say, see, shot, errors };
    };
    const opened = await open();
    await test({ ...opened, open });
    if (["elimination", "notStarted", "end", "empty"].includes(name)) await fits(opened.page);
    assert.deepEqual(opened.errors, []);
    await opened.page.context().close();
    console.log(`tv: ${name} at ${at} passed`);
  }
}

try {
  await Promise.all(SIZES.map(runAll));
  console.log("tv: passed");
} finally {
  await browser.close();
  server.close();
}
