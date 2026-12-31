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

const NAMESPACE = "urn:x-cast:io.pokertracker";

/** Stands in for Google's library, which works only on a TV. */
const PLAY_CAST = `(${() => {
  const tv = { phones: [], sent: [], closed: 0, listeners: {}, status: null, options: null };
  window.playedTv = tv;
  window.close = () => tv.closed++;
  const context = {
    addCustomMessageListener: (namespace, listener) => (tv.listeners[namespace] = listener),
    addEventListener: (type, listener) => (tv.listeners[type] = listener),
    getSenders: () => tv.phones.map((id) => ({ id })),
    sendCustomMessage: (namespace, to, data) => tv.sent.push([to ?? "all", data]),
    setApplicationState: (status) => (tv.status = status),
    start: (options) => (tv.options = { ...options }),
  };
  window.cast = {
    framework: {
      CastReceiverContext: { getInstance: () => context },
      CastReceiverOptions: class {},
      system: {
        EventType: { SENDER_CONNECTED: "connected", SENDER_DISCONNECTED: "disconnected" },
        MessageType: { JSON: "JSON" },
      },
    },
  };
}})()`;

/** What happens to the TV that `PLAY_CAST` makes. */
const playedTv = (page) => ({
  join: (id) =>
    page.evaluate((id) => {
      window.playedTv.phones.push(id);
      window.playedTv.listeners.connected({ senderId: id });
    }, id),
  leave: (id, reason) =>
    page.evaluate(
      ([id, reason]) => {
        window.playedTv.phones = window.playedTv.phones.filter((other) => other !== id);
        window.playedTv.listeners.disconnected({ senderId: id, reason });
      },
      [id, reason],
    ),
  message: (id, data) =>
    page.evaluate(
      ([namespace, id, data]) => window.playedTv.listeners[namespace]({ senderId: id, data }),
      [NAMESPACE, id, data],
    ),
  /** Since the last time. */
  sent: () => page.evaluate(() => window.playedTv.sent.splice(0)),
  status: () => page.evaluate(() => window.playedTv.status),
  options: () => page.evaluate(() => window.playedTv.options),
  closed: () => page.evaluate(() => window.playedTv.closed),
});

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

  async ranking({ page, say, see, shot }) {
    const message = sample("ranking");
    await say(message);
    for (const text of ["Winter league", "After 8 games", "+$18,500", "−$23,500", "+$20K", "$0"]) await see(text);
    const color = (element) => getComputedStyle(element).backgroundColor;
    const swatches = await page.locator(".swatch").evaluateAll((all, color) => all.map(eval(color)), `(${color})`);
    assert.equal(new Set(swatches).size, 6);
    const lines = await page.locator("polyline").evaluateAll((all) => all.map((one) => getComputedStyle(one).stroke));
    assert.deepEqual([...new Set(lines)].sort(), [...swatches].sort());
    // Dashed over the games that a player missed, as on the phone: three of them did.
    assert.equal(await page.locator("polyline.away").count(), 4);
    assert.equal(await page.locator("polyline:not(.away)").count(), 9);
    assert.deepEqual(await numbers(page), [1, 2, 3, 4, 5, 6, 7, 8]);
    assert.deepEqual(await page.locator(".row .place").allInnerTexts(), ["1", "2", "3", "4", "5", "6"]);
    await shot();
    message.screen.rows[5].color = null;
    await say(message);
    await page.waitForFunction(() => document.querySelectorAll(".swatch").length === 5);
  },

  async longRace({ page, say, see, shot }) {
    const message = sample("ranking");
    message.screen.race.first = 41;
    for (const line of message.screen.race.lines) {
      line.amounts = Array.from({ length: 200 }, (_, n) => Math.round(Math.sin(n / 9 + line.color) * 2_000_000));
      line.played = line.amounts.map(() => true);
    }
    await say(message);
    await see("Winter league");
    const shown = await numbers(page);
    assert.ok(shown.length >= 6 && shown.length <= 12, `${shown}`);
    assert.deepEqual([shown[0], shown.at(-1)], [41, 240]);
    assert.equal(await page.locator("circle").count(), 0);
    await shot();
    await fits(page);
  },

  async oneNight({ page, say, see, shot }) {
    const message = sample("ranking");
    message.screen.race.lines.pop();
    for (const line of message.screen.race.lines) {
      line.amounts = [line.color * 300_000];
      line.played = [true];
    }
    await say(message);
    await see("Winter league");
    assert.deepEqual(await numbers(page), [1]);
    const places = await page.locator("circle").evaluateAll((all) => all.map((one) => one.cx.baseVal.value));
    assert.equal(places.length, 5);
    const [left, right] = await page
      .locator("line.zero")
      .evaluate((line) => [line.x1.baseVal.value, line.x2.baseVal.value]);
    for (const at of places) assert.equal(at, (left + right) / 2);
    await shot();
  },

  /** Nobody won or lost, and a race that only has nights before a player's first. */
  async flatRace({ page, say, see }) {
    const message = sample("ranking");
    message.screen.race.ticks = [[0, "$0"]];
    message.screen.race.lines = [
      { color: 0, amounts: [0, 0], played: [true, true] },
      { color: 1, amounts: [null, null], played: [false, false] },
    ];
    await say(message);
    await see("Winter league");
    await fits(page);
    assert.ok(!(await page.locator("svg").innerHTML()).includes("NaN"));
  },

  async awards({ page, say, see, shot }) {
    const message = sample("awards");
    await say(message);
    for (const text of ["Awards after 8 games", "Best night, 13 Nov", "Diego +$14,000", "Ahead on 5 of 8"]) await see(text);
    assert.equal(await page.locator(".award").count(), 6);
    await shot();
    /** How many there are in each line, from the top. Each line must fill the width. */
    const layout = () =>
      page.locator(".award").evaluateAll((all) => {
        const lines = new Map();
        for (const one of all) {
          const { top, left, right } = one.getBoundingClientRect();
          const line = lines.get(Math.round(top)) ?? { count: 0, left, right };
          lines.set(Math.round(top), { count: line.count + 1, left: Math.min(line.left, left), right: Math.max(line.right, right) });
        }
        for (const { left, right } of lines.values()) {
          if (Math.abs(left - innerWidth * 0.04) > 2 || Math.abs(right - innerWidth * 0.96) > 2) return "a gap";
        }
        return [...lines.values()].map((line) => line.count);
      });
    const all = message.screen.cards;
    const expected = { 5: [1, 3, 2], 4: [1, 2, 2], 3: [1, 3], 2: [1, 2], 1: [1, 1], 0: [1] };
    for (const [count, lines] of Object.entries(expected)) {
      message.screen.cards = all.slice(0, Number(count));
      await say(message);
      await page.waitForFunction((count) => document.querySelectorAll(".award").length === count, Number(count) + 1);
      assert.deepEqual(await layout(), lines);
      await fits(page);
    }
    message.screen.best = null;
    message.screen.cards = all;
    await say(message);
    await page.waitForFunction(() => document.querySelectorAll(".award").length === 5);
    assert.deepEqual(await layout(), [3, 2]);
    const { top, bottom } = await page.locator(".award").evaluateAll((all) => ({
      top: Math.min(...all.map((one) => one.getBoundingClientRect().top)) / innerWidth,
      bottom: Math.max(...all.map((one) => one.getBoundingClientRect().bottom)) / innerWidth,
    }));
    assert.ok(top < 0.13 && bottom > 0.52, `from ${top} to ${bottom}`);
  },

  async longestLeague({ page, say, see, shot }) {
    const ranking = sample("ranking");
    const row = (n) => ({ place: `${n + 1}`, color: n < 6 ? n : null, name: LONG, amount: "+$9,999,999,999", net: 999_999_999_900 });
    Object.assign(ranking.screen, { name: LONG, after: "After 1,000 games", rows: Array.from({ length: 20 }, (_, n) => row(n)), more: "and 4 more" });
    ranking.screen.race.ticks = ranking.screen.race.ticks.map(([at]) => [at, "−R$999T"]);
    await say(ranking);
    await see("and 4 more");
    await shot("ranking");
    await fits(page);

    const awards = sample("awards");
    const three = [LONG, LONG, LONG].join(", ");
    Object.assign(awards.screen, { name: LONG, after: "Awards after 1,000 games" });
    awards.screen.best = { title: "Best night, 13 Nov 2025", who: `${three} +$9,999,999,999`, about: null };
    // Only one who holds it alone has the long text about a comeback.
    for (const card of awards.screen.cards) {
      const isComeback = card.title === "Biggest comeback";
      card.who = isComeback ? LONG : three;
      card.about = isComeback
        ? "From −$9,999,999,999 after game 999 to +$9,999,999,999 after game 1000"
        : "−$9,999,999,999, 13 Nov 2025";
    }
    await say(awards);
    await see("Awards after 1,000 games");
    await shot("awards");
    await fits(page);
  },

  async tellsWhoseCast({ open }) {
    const { page, tv } = await open({ before: PLAY_CAST });
    await tv.join("a");
    assert.deepEqual(await tv.sent(), [["a", { cast: null }]]);
    await tv.message("a", { ...sample("elimination"), cast: "1234" });
    assert.deepEqual(await tv.sent(), [["all", { cast: "1234" }]]);
    assert.equal(await tv.status(), "Poker Tracker 1234");
    await tv.join("b");
    assert.deepEqual(await tv.sent(), [["b", { cast: "1234" }]]);
    await tv.message("b", { ...sample("end"), cast: "5678" });
    assert.deepEqual(await tv.sent(), [["all", { cast: "5678" }]]);
    assert.equal(await tv.status(), "Poker Tracker 5678");
    await tv.message("b", { ...sample("elimination"), cast: "5678" });
    assert.deepEqual(await tv.sent(), []);
    // In case the phone wasn't listening yet when it joined.
    await tv.message("a", { ask: "cast" });
    assert.deepEqual(await tv.sent(), [["a", { cast: "5678" }]]);
    await page.getByText("Level 3", { exact: true }).waitFor();
    assert.deepEqual(await tv.options(), { disableIdleTimeout: true, skipPlayersLoad: true, customNamespaces: { [NAMESPACE]: "JSON" } });
    await page.context().close();
  },

  async staysWithoutPhone({ open }) {
    const { page, tv } = await open({ before: PLAY_CAST });
    await tv.join("a");
    await tv.join("b");
    await tv.message("a", sample("elimination"));
    await tv.leave("a", "REQUESTED_BY_SENDER");
    await tv.leave("b", "ERROR");
    const before = await seconds(page);
    await page.waitForTimeout(1_500);
    assert.ok((await seconds(page)) < before);
    assert.equal(await tv.closed(), 0);
    await page.context().close();
  },

  async closesAlone({ open }) {
    const { page, tv } = await open({ before: PLAY_CAST, clock: true });
    const hours = (count) => page.clock.fastForward(count * 3_600_000);
    await tv.join("a");
    await tv.join("b");
    await hours(5);
    await tv.leave("a", "ERROR");
    await hours(5);
    assert.equal(await tv.closed(), 0, "with a phone");
    await tv.leave("b", "ERROR");
    await hours(3.98);
    assert.equal(await tv.closed(), 0, "before its time");
    await tv.join("a");
    await hours(5);
    assert.equal(await tv.closed(), 0, "with a phone back");
    await tv.leave("a", "ERROR");
    await hours(4.01);
    assert.equal(await tv.closed(), 1);
    await page.context().close();
  },

  async tooOld({ open }) {
    const { page } = await open({ block: "**/*.wasm" });
    await page.getByText("This TV is too old to show Poker Tracker").waitFor({ state: "visible", timeout: 10_000 });
    await page.context().close();
  },
};

/** The numbers of the games below the chart. */
async function numbers(page) {
  return (await page.locator("text.game").allTextContents()).map(Number);
}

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
      if (node.parentElement.closest("svg")) {
        const at = node.parentElement.getBoundingClientRect();
        const size = parseFloat(getComputedStyle(node.parentElement).fontSize) * node.parentElement.getScreenCTM().a;
        if (!inside(at, node.parentElement.closest("svg").getBoundingClientRect())) problems.push(`"${node.data}" leaves the chart`);
        if (size < innerWidth * 0.018) problems.push(`"${node.data}" is only ${size} high`);
        continue;
      }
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
    const open = async ({ before, block, clock } = {}) => {
      const context = await browser.newContext({ viewport });
      const page = await context.newPage();
      page.setDefaultTimeout(5_000);
      // The library of Google Cast, which works only on a TV.
      await page.route("https://www.gstatic.com/**", (route) => route.abort());
      if (block) await page.route(block, (route) => route.abort());
      const errors = [];
      if (!block) page.on("pageerror", (error) => errors.push(error));
      if (clock) await page.clock.install();
      if (before) await page.addInitScript(before);
      await page.goto(address);
      if (!block) await page.locator("#not-started").waitFor({ state: "detached" });
      const say = (message) =>
        page.evaluate((text) => window.phoneSays(text), typeof message === "string" ? message : JSON.stringify(message));
      const see = (text) => page.getByText(text, { exact: true }).first().waitFor();
      const shot = (part) =>
        page.screenshot({ path: `${SHOTS}tv-${name}${part ? `-${part}` : ""}-${at}.png` });
      return { page, say, see, shot, errors, tv: playedTv(page) };
    };
    const opened = await open();
    await test({ ...opened, open });
    if (["elimination", "notStarted", "end", "empty", "ranking", "oneNight", "awards"].includes(name)) await fits(opened.page);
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
