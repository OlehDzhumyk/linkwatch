// Task 0531: the Statistics panel loads when the page opens (no session picked, no click), again
// every 5 minutes, shows a loading line until the first answer and the error state with retry on
// failure. The last period choice wins when answers come in another order.

const tick = () => new Promise((r) => setTimeout(r, 0));
const FIVE_MINUTES_MS = 300_000;

/** The answer of `GET /api/stats` for `period`; `from` tells the answers apart. */
function stats(period) {
  return {
    period, from: "from-" + period, to: "2026-03-07", days: { total: 7, measured: 7, incomplete: 0, not_measured: 0, today: 0 },
    paths: [], outages: [], outages_more: 0, worst_hours: [], change: null, newer_skipped: 0,
    blame: { network_s: 60, observer_s: 0, inconclusive_s: 0, canary_not_healthy_s: 0, canary_unknown_s: 0 },
  };
}

/** A fake fetch. `answer(url)` gives a response or a promise; every URL is kept in `urls`. */
function fakeFetch(answer) {
  const urls = [];
  const fn = async (url) => {
    urls.push(String(url));
    return answer(String(url));
  };
  return { fn, urls };
}

const periodOf = (url) => new URL(url, "http://x").searchParams.get("period");
const ok = (period) => ({ ok: true, status: 200, json: async () => stats(period) });
const failed = { ok: false, status: 500, json: async () => ({}) };

/** Runs `startStats` with the real clock replaced by a recorder of `setInterval`. */
function withIntervals(run) {
  const real = { set: globalThis.setInterval, clear: globalThis.clearInterval };
  const timers = [];
  globalThis.setInterval = (fn, ms) => { timers.push({ fn, ms, cleared: false }); return timers.length; };
  globalThis.clearInterval = (id) => { if (timers[id - 1]) timers[id - 1].cleared = true; };
  return run(timers).finally(() => { globalThis.setInterval = real.set; globalThis.clearInterval = real.clear; });
}

async function settle() { for (let i = 0; i < 5; i++) await tick(); }

/** The page opens: no session is picked and nothing is clicked. */
async function checkFirstLoad(ui, panel, fail) {
  const { dom, i18n } = ui;
  const fetched = fakeFetch((u) => ok(periodOf(u)));
  globalThis.fetch = fetched.fn;
  dom.byId("stats-body").replaceChildren();
  panel.startStats();
  await settle();
  if (!fetched.urls.some((u) => u.startsWith("/api/stats?period=week"))) fail(`stats boot: no request of /api/stats?period=week (got ${JSON.stringify(fetched.urls)})`);
  const text = dom.byId("stats-body").textContent;
  if (!text.includes("from-week")) fail(`stats boot: the panel is not filled without a click: "${text}"`);
  i18n.setLang("en");
}

/** A held answer: the panel says "loading" (EN, then UK after a language change), then fills. */
async function checkLoadingLine(ui, panel, fail) {
  const { dom, i18n } = ui;
  let release;
  const held = new Promise((r) => { release = r; });
  globalThis.fetch = fakeFetch(() => held.then(() => ok("week"))).fn;
  i18n.setLang("en");
  dom.byId("stats-body").replaceChildren();
  panel.startStats();
  await settle();
  const en = dom.byId("stats-body").textContent;
  if (!en.includes("Loading")) fail(`stats boot: no loading line before the first answer: "${en}"`);
  i18n.setLang("uk");
  panel.refreshStats();
  const uk = dom.byId("stats-body").textContent;
  if (!uk.includes("Завантаження")) fail(`stats boot (uk): the loading line does not follow the language: "${uk}"`);
  release();
  await settle();
  const done = dom.byId("stats-body").textContent;
  if (done.includes("Завантаження") || !done.includes("from-week")) fail(`stats boot: the loading line stays after the answer: "${done}"`);
  i18n.setLang("en");
}

/** A failed first load shows the error state; its retry button asks again and fills the panel. */
async function checkFailureAndRetry(ui, panel, fail) {
  const { dom } = ui;
  let healthy = false;
  const fetched = fakeFetch((u) => (healthy ? ok(periodOf(u)) : failed));
  globalThis.fetch = fetched.fn;
  dom.byId("stats-body").replaceChildren();
  panel.startStats();
  await settle();
  const body = dom.byId("stats-body");
  const retry = body.all().find((e) => e.tagName === "BUTTON");
  if (!retry || !body.textContent.includes("Could not load the statistics")) {
    fail(`stats boot: no error state with retry after a failed load: "${body.textContent}"`);
    return;
  }
  healthy = true;
  for (const fn of retry.listeners.click ?? []) fn({ currentTarget: retry });
  await settle();
  if (!dom.byId("stats-body").textContent.includes("from-week")) fail(`stats boot: retry does not fill the panel: "${dom.byId("stats-body").textContent}"`);
}

/** The period changes while the first load is in flight: the last choice wins, whatever the order. */
async function checkLastChoiceWins(ui, panel, fail) {
  const { dom } = ui;
  const releases = {};
  const fetched = fakeFetch((u) => new Promise((r) => { releases[periodOf(u)] = () => r(ok(periodOf(u))); }));
  globalThis.fetch = fetched.fn;
  dom.byId("stats-body").replaceChildren();
  panel.startStats();
  await settle();
  const sel = dom.byId("stats-period");
  sel.value = "month";
  for (const fn of sel.listeners.change ?? []) fn({ currentTarget: sel });
  await settle();
  releases["month"]?.();
  await settle();
  releases["week"]?.(); // the first answer comes last
  await settle();
  const text = dom.byId("stats-body").textContent;
  if (!text.includes("from-month") || text.includes("from-week")) fail(`stats boot: the last period choice does not win: "${text}"`);
  sel.value = "week";
}

/** One fetcher, one timer: the start sets one 5-minute interval, and it asks again. */
async function checkOneTimer(ui, panel, fail) {
  const { dom } = ui;
  await withIntervals(async (timers) => {
    const fetched = fakeFetch((u) => ok(periodOf(u)));
    globalThis.fetch = fetched.fn;
    dom.byId("stats-body").replaceChildren();
    panel.startStats();
    await settle();
    const before = fetched.urls.length;
    if (timers.length !== 1 || timers[0].ms !== FIVE_MINUTES_MS) fail(`stats boot: expected one ${FIVE_MINUTES_MS} ms timer, got ${JSON.stringify(timers.map((t) => t.ms))}`);
    timers[0]?.fn();
    await settle();
    if (fetched.urls.length !== before + 1) fail(`stats boot: the timer does not ask again (${before} -> ${fetched.urls.length} requests)`);
    if (!dom.byId("stats-body").textContent.includes("from-week")) fail("stats boot: the panel loses its numbers on a timer reload");
  });
}

/** f1: a failed 5-minute refresh keeps the numbers on screen; no error state while numbers show. */
async function checkRefreshFailureKeepsNumbers(ui, panel, fail) {
  const { dom } = ui;
  await withIntervals(async (timers) => {
    let healthy = true;
    globalThis.fetch = fakeFetch((u) => (healthy ? ok(periodOf(u)) : failed)).fn;
    dom.byId("stats-body").replaceChildren();
    panel.startStats();
    await settle();
    if (!dom.byId("stats-body").textContent.includes("from-week")) { fail("stats boot: the first load did not fill the panel"); return; }
    healthy = false;
    timers[0]?.fn();
    await settle();
    const body = dom.byId("stats-body");
    if (!body.textContent.includes("from-week")) fail(`stats boot: a failed refresh removes the numbers: "${body.textContent}"`);
    if (body.textContent.includes("Could not load") || body.all().some((e) => e.tagName === "BUTTON")) fail("stats boot: a failed refresh shows the error state over the numbers");
    healthy = true;
    timers[0]?.fn();
    await settle();
    if (!dom.byId("stats-body").textContent.includes("from-week")) fail("stats boot: the next good refresh does not fill the panel");
  });
}

/** f3: after a failed period change, a language change does not draw the old numbers over the error state. */
async function checkLanguageAfterFailure(ui, panel, fail) {
  const { dom, i18n } = ui;
  let healthy = true;
  globalThis.fetch = fakeFetch((u) => (healthy ? ok(periodOf(u)) : failed)).fn;
  dom.byId("stats-body").replaceChildren();
  panel.startStats();
  await settle();
  const sel = dom.byId("stats-period");
  healthy = false;
  sel.value = "month";
  for (const fn of sel.listeners.change ?? []) fn({ currentTarget: sel });
  await settle();
  i18n.setLang("uk");
  panel.refreshStats();
  const text = dom.byId("stats-body").textContent;
  if (text.includes("from-week")) fail(`stats boot: a language change draws the old numbers over the error state: "${text}"`);
  if (!dom.byId("stats-body").all().some((e) => e.tagName === "BUTTON")) fail("stats boot: the error state with retry is gone after a language change");
  i18n.setLang("en");
  sel.value = "week";
}

/** f3: while a new period loads, a language change does not draw the numbers of the old period. */
async function checkLanguageWhileLoadingNewPeriod(ui, panel, fail) {
  const { dom, i18n } = ui;
  let hold = false;
  let release;
  const held = new Promise((r) => { release = r; });
  globalThis.fetch = fakeFetch((u) => (hold ? held.then(() => ok(periodOf(u))) : ok(periodOf(u)))).fn;
  dom.byId("stats-body").replaceChildren();
  panel.startStats();
  await settle();
  const sel = dom.byId("stats-period");
  hold = true;
  sel.value = "month";
  for (const fn of sel.listeners.change ?? []) fn({ currentTarget: sel });
  await settle();
  i18n.setLang("uk");
  panel.refreshStats();
  const text = dom.byId("stats-body").textContent;
  if (text.includes("from-week")) fail(`stats boot: a language change draws the old period over the loading line: "${text}"`);
  release();
  await settle();
  if (!dom.byId("stats-body").textContent.includes("from-month")) fail("stats boot: the new period does not fill the panel");
  i18n.setLang("en");
  sel.value = "week";
}

/** f2: `startStats()` is called once, as a statement of the body of `main()`, nowhere else. */
function checkMainCallsStartOnce(main, fail) {
  const calls = main.split("\n").filter((l) => /\bstartStats\(/.test(l) && !/^\s*import\b/.test(l));
  if (calls.length !== 1) fail(`stats boot: main.js calls startStats() ${calls.length} times (expected exactly one): ${JSON.stringify(calls)}`);
  const start = main.indexOf("async function main()");
  const end = start < 0 ? -1 : main.indexOf("\n}\n", start);
  const body = start < 0 || end < 0 ? "" : main.slice(start, end);
  if (!/^ {4}startStats\(\);$/m.test(body)) fail("stats boot: startStats() is not a plain statement at the top level of main()");
  const handler = main.slice(main.indexOf("function onSessionChange"), main.indexOf("async function main()"));
  if (/startStats|loadStats/.test(handler)) fail("stats boot: onSessionChange loads the statistics (they are of all sessions)");
  if (/session-selected[\s\S]{0,400}(startStats|loadStats)/.test(main)) fail("stats boot: the session-selected handler loads the statistics");
}

/** Runs the checks of the start of the Statistics panel. `dist` is the loader of built modules. */
export async function checkStatsBoot(ui, fail) {
  const panel = await ui.dist("stats");
  const realFetch = globalThis.fetch;
  try {
    await withIntervals(async () => {
      if (typeof panel.startStats !== "function") {
        fail("stats boot: stats.js has no startStats(): nothing loads the panel when the page opens");
        return;
      }
      const checks = [checkFirstLoad, checkLoadingLine, checkFailureAndRetry, checkLastChoiceWins, checkOneTimer,
        checkRefreshFailureKeepsNumbers, checkLanguageAfterFailure, checkLanguageWhileLoadingNewPeriod];
      for (const [i, check] of checks.entries()) {
        // A fresh module for each check: what an earlier check showed is not in its first-load state.
        const fresh = await ui.dist("stats", 100 + i);
        fresh.initStats();
        await check(ui, fresh, fail);
      }
      const main = await ui.readDist("main");
      checkMainCallsStartOnce(main, fail);
    });
  } finally {
    globalThis.fetch = realFetch;
    ui.i18n.setLang("en");
  }
}
