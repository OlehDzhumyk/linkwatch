// The start check card of the Now view (task 0419 round 2, docs/design/first-run.md §4, §6): what
// a person reads for a given `status.first_run` and live report. Run by `views.mjs`.

const COMMAND = "sudo -u linkwatch linkwatch --config /etc/linkwatch/linkwatch.toml check";
const XSS = "<img src=x onerror=alert(1)>";

/** A finished check with level `go`; `over` replaces fields. */
function startCheck(over = {}) {
  return { level: "go", at: new Date().toISOString(), items: [], lines: [], ...over };
}

/** `status.first_run` of a finished check; `over` replaces fields. */
function firstRun(over = {}) {
  return { phase: "done", check: startCheck(), baseline_at: "2026-01-01T10:15:00Z", baseline_ready: false, can_recheck: true, ...over };
}

const item = (over = {}) => ({ code: "power_save", spoils: "Wi-Fi delay", evidence: "power save is on", fix: "turn power save off", blocking: false, ...over });

function reportRow(iface, role, over = {}) {
  return {
    iface, role, ticks: 900, availability_pct: 99.95, episodes: 0, micro_drops: 0, down_s: 0, longest_s: 0,
    gw_rtt_med: 2, net_rtt_med: 12, signal_med: null, hours: [], ...over,
  };
}

/** Renders the first screen and gives the card as a person reads it. */
function render(env, over, report = null) {
  const { ui, liveStatus } = env;
  ui.state.status = liveStatus(over);
  ui.state.liveReport = report;
  ui.state.lastUpdateMs = Date.now();
  ui.state.selectedSession = "s1"; // no event reload from the server in these checks
  ui.now.renderHero();
  return card(env);
}

function card(env) {
  const box = env.ui.dom.byId("first-run");
  if (!box) throw new Error("index.html has no #first-run card");
  const shown = !box.hidden;
  const all = shown ? box.all() : [];
  return {
    box, shown, all,
    text: shown ? box.textContent : "",
    lines: all.map((e) => e.textContent),
    buttons: all.filter((e) => e.tagName === "BUTTON"),
    button: (label) => all.find((e) => e.tagName === "BUTTON" && e.textContent === label),
  };
}

const click = (e) => { for (const fn of e.listeners.click ?? []) fn({ currentTarget: e }); };
const count = (text, part) => text.split(part).length - 1;
const tick = () => new Promise((r) => setImmediate(r));

/** Row 8: no card when the server sends `first_run: null`, also after a card was shown. */
function checkNull(env, fail) {
  if (!render(env, { first_run: firstRun() }).shown) fail("first run: no card for a finished check");
  const gone = render(env, { first_run: null });
  if (gone.shown) fail("first run: the card stays when first_run is null");
}

/** Row 12: an older service sends no `first_run` field at all. */
function checkOlderService(env, fail) {
  render(env, { first_run: firstRun() });
  const { first_run: _gone, ...older } = env.liveStatus();
  env.ui.state.status = older;
  env.ui.now.renderHero();
  if (card(env).shown) fail("first run: a card for an older service without the field");
}

/** Row 6 and the path with no role: a path without data says so; the others show numbers. */
function checkBaseline(env, fail) {
  const { t } = env.ui.i18n;
  const paths = { eth0: { name: "eth0", role: "ethernet" }, usb0: { name: "usb0", role: null }, wlan0: { name: "wlan0", role: "wifi" } };
  const ready = firstRun({ baseline_ready: true });
  const eth = reportRow("eth0", "ethernet");
  const usb = reportRow("usb0", null, { availability_pct: 98.5, episodes: 2, longest_s: 180, gw_rtt_med: null });
  const noData = "Wi-Fi (wlan0): no data yet. This path has not answered since the start.";
  const empty = reportRow("wlan0", "wifi", { ticks: 0, availability_pct: 0, gw_rtt_med: null, net_rtt_med: null });
  for (const [what, rows] of [["no report row", [eth, usb]], ["ticks = 0", [eth, usb, empty]]]) {
    const view = render(env, { first_run: ready, ifaces: paths }, env.emptyReport({ ifaces: rows }));
    if (!view.lines.includes(noData)) fail(`first run: ${what}: wlan0 has no "no data" line ("${view.text}")`);
    if (/NaN|undefined|null|(^|[^\d.])0(\.00)? ?%/.test(view.text)) fail(`first run: ${what}: NaN or 0 % in "${view.text}"`);
    const wantEth = "Cable (eth0): answered 99.95% of the time, no outages. Router replies in 2.0 ms, internet in 12 ms.";
    if (!view.lines.includes(wantEth)) fail(`first run: ${what}: the eth0 line is missing ("${view.text}")`);
    const wantUsb = "usb0: answered 98.50% of the time; outages: 2, longest 3 min. Router replies in no value, internet in 12 ms.";
    if (!view.lines.includes(wantUsb)) fail(`first run: ${what}: the line of a path with no role is wrong ("${view.text}")`);
  }
  const weak = reportRow("wlan0", "wifi", { signal_med: -80 });
  const wifi = render(env, { first_run: ready, ifaces: paths }, env.emptyReport({ ifaces: [weak] }));
  if (!wifi.lines.some((l) => l.startsWith("Wi-Fi (wlan0): answered") && l.endsWith(" Signal -80 dBm."))) fail(`first run: no signal on the Wi-Fi line ("${wifi.text}")`);

  const early = render(env, { first_run: firstRun(), ifaces: paths }, env.emptyReport({ ifaces: [eth] }));
  const watching = t("first_run.watching", { t: env.ui.format.fmtTimeShort("2026-01-01T10:15:00Z") });
  if (!early.lines.includes(watching) || early.text.includes("eth0")) fail(`first run: a baseline before 15 min ("${early.text}")`);
  const waiting = render(env, { first_run: ready, ifaces: paths });
  if (!waiting.lines.includes(t("first_run.wait_report"))) fail(`first run: no wait text without a report ("${waiting.text}")`);
}

/** Row 13: check texts are text, never markup. */
function checkInjection(env, fail) {
  const check = startCheck({
    level: "no_go",
    items: [item({ evidence: XSS, blocking: true })],
    lines: [{ level: "warn", name: "n", detail: XSS, fix: XSS }],
  });
  const view = render(env, { first_run: firstRun({ check }) });
  if (count(view.text, XSS) !== 3) fail(`first run: the check texts are not shown as text ("${view.text}")`);
  if (view.all.some((e) => e.tagName === "IMG")) fail("first run: a check text became an element");
}

/** Row 11 and the item order: the level sentence, the top action, every fix line, FAIL first. */
function checkItemsAndLines(env, fail) {
  const { t } = env.ui.i18n;
  const check = startCheck({
    items: [item(), item({ code: "usb", fix: "turn USB autosuspend off" })],
    lines: [
      { level: "warn", name: "power save", detail: "on", fix: "iw dev wlan0 set power_save off" },
      { level: "fail", name: "wlan0", detail: "no IPv4 address", fix: null },
    ],
  });
  const view = render(env, { first_run: firstRun({ check }) });
  if (!view.lines.includes(t("first_run.go"))) fail(`first run: level go has no sentence ("${view.text}")`);
  const order = [t("first_run.top"), "turn power save off", t("first_run.also"), "turn USB autosuspend off", t("first_run.lines", { n: 2 }),
    "FAIL wlan0: no IPv4 address", "WARN power save: on", "fix: iw dev wlan0 set power_save off"];
  const at = order.map((s) => view.text.indexOf(s));
  if (at.some((p, i) => p < 0 || (i > 0 && p < at[i - 1]))) fail(`first run: items and lines are wrong or out of order (${at}): "${view.text}"`);
  if (!view.text.includes("Spoils: Wi-Fi delay") || !view.text.includes("Found: power save is on")) fail(`first run: no spoils or evidence ("${view.text}")`);
  // The person opened the lines block; the next sample must not close it.
  view.all.find((e) => e.tagName === "DETAILS").open = true;
  env.ui.now.renderHero();
  if (!card(env).all.find((e) => e.tagName === "DETAILS")?.open) fail("first run: the open lines block closes at the next update");
  for (const [level, key] of [["go_with_caveats", "first_run.caveats"], ["no_go", "first_run.no_go"]]) {
    const other = render(env, { first_run: firstRun({ check: startCheck({ level }) }) });
    if (!other.lines.includes(t(key))) fail(`first run: level ${level} has no sentence ("${other.text}")`);
  }
}

/** Rows 4 and 9 (UI side): button or command by phase and access; the command shows once. */
function checkControls(env, fail) {
  const { t } = env.ui.i18n;
  const again = t("first_run.again");
  const kept = startCheck();
  // [case, first_run, button, commands, sentence]
  const cases = [
    ["running", { phase: "running", check: null }, false, 0, "first_run.running"],
    ["running again, no control", { phase: "running", check: kept, can_recheck: false }, false, 0, "first_run.running"],
    ["done, owner", {}, true, 0, "first_run.go"],
    ["done, no control", { can_recheck: false }, false, 1, "first_run.no_control"],
    ["timed out, hung", { phase: "timed_out", check: null, can_recheck: false }, false, 1, "first_run.timed_out"],
    ["timed out, ended", { phase: "timed_out", check: null }, true, 1, "first_run.timed_out"],
  ];
  for (const [what, over, button, commands, key] of cases) {
    const view = render(env, { first_run: firstRun(over) });
    if (view.buttons.some((b) => b.textContent === again) !== button) fail(`first run: ${what}: the button is ${button ? "missing" : "shown"}`);
    if (count(view.text, COMMAND) !== commands) fail(`first run: ${what}: the command shows ${count(view.text, COMMAND)} times; want ${commands}`);
    if (!view.lines.includes(t(key))) fail(`first run: ${what}: no "${key}" text ("${view.text}")`);
    if (what === "timed out, hung" && view.text.includes(t("first_run.no_control"))) fail("first run: a hung run says twice what to run");
  }
}

/** The card is below the hero words and never changes them (0270 and 0435 own them). */
function checkHeroUnchanged(env, fail) {
  const words = () => ["hero-title", "verdict-explain", "hero-next-text"].map((id) => env.ui.dom.byId(id).textContent);
  const since = new Date().toISOString();
  const status = { verdict: "all_ok", verdict_since: since, now: since };
  render(env, { ...status, first_run: null });
  const without = words();
  const view = render(env, { ...status, first_run: firstRun({ check: startCheck({ level: "no_go", items: [item({ blocking: true })] }) }) });
  if (!view.shown) fail("first run: no card for a no_go check");
  if (words().join("|") !== without.join("|")) fail(`first run: the card changes the hero words ("${words()}")`);
}

/** "Hide" lasts for this service start only, also after a page reload. */
async function checkHide(env, fail) {
  const { ui } = env;
  const real = globalThis.localStorage;
  const store = new Map();
  globalThis.localStorage = { getItem: (k) => store.get(k) ?? null, setItem: (k, v) => store.set(k, String(v)), removeItem: (k) => store.delete(k) };
  try {
    const status = { first_run: firstRun({ baseline_at: "2026-02-02T08:15:00Z" }) };
    const hide = render(env, status).button(ui.i18n.t("first_run.hide"));
    if (!hide) return fail("first run: no Hide button");
    click(hide);
    if (card(env).shown) fail("first run: Hide does not hide the card");
    if (render(env, status).shown) fail("first run: the hidden card comes back at the next update");
    (await ui.dist("first_run", 1)).renderFirstRun(); // a second instance: a reloaded page
    if (card(env).shown) fail("first run: a reload shows the card that was hidden for this start");
    if (!render(env, { first_run: firstRun({ baseline_at: "2026-02-02T09:00:00Z" }) }).shown) fail("first run: a new service start shows no card");
  } finally {
    globalThis.localStorage = real;
  }
}

/** Without this the card says "Checking…" until the next status poll: a running check and a
 * started "Check again" ask for a new status. */
async function checkStatusWanted(env, fail) {
  const { bus } = await env.ui.dist("state");
  const { setTimeout: realTimeout, fetch: realFetch } = globalThis;
  let wanted = 0;
  const seen = () => { wanted += 1; };
  const timers = [];
  bus.addEventListener("status-wanted", seen);
  globalThis.setTimeout = (fn, ms) => (ms === 5000 ? timers.push(fn) : realTimeout(fn, ms));
  globalThis.fetch = async () => ({ ok: true, status: 202, headers: { get: () => null }, json: async () => ({ phase: "running" }) });
  try {
    render(env, { first_run: firstRun({ phase: "running", check: null }) });
    for (const fn of timers) fn();
    if (wanted !== 1) fail(`first run: a running check asks ${wanted} times for a new status; want 1`);
    wanted = 0;
    const button = render(env, { first_run: firstRun() }).button(env.ui.i18n.t("first_run.again"));
    if (!button) return fail("first run: no Check again button");
    click(button);
    for (let k = 0; k < 5; k++) await tick();
    if (wanted !== 1) fail(`first run: Check again asks ${wanted} times for a new status; want 1`);
  } finally {
    bus.removeEventListener("status-wanted", seen);
    Object.assign(globalThis, { setTimeout: realTimeout, fetch: realFetch });
  }
}

/** Row 3 (UI side): a 429 says when to try again, then gives the button back. */
async function checkRateLimit(env, fail) {
  const { t } = env.ui.i18n;
  const { setTimeout: realTimeout, fetch: realFetch } = globalThis;
  const realNow = Date.now;
  const posts = [];
  let timers = [];
  globalThis.fetch = async (url, opts) => {
    posts.push(`${opts?.method} ${url}`);
    return { ok: false, status: 429, headers: { get: (h) => (h.toLowerCase() === "retry-after" ? "20" : null) }, json: async () => ({ error: "wait" }) };
  };
  try {
    const button = render(env, { first_run: firstRun() }).button(t("first_run.again"));
    if (!button) return fail("first run: no Check again button");
    globalThis.setTimeout = (fn, ms) => (ms === 1000 ? timers.push(fn) : realTimeout(fn, ms));
    click(button);
    for (let k = 0; k < 5; k++) await tick();
    if (posts.join() !== "POST /api/start-check") fail(`first run: Check again sends "${posts}"`);
    const waiting = card(env).button(t("first_run.again_wait", { s: 20 }));
    if (!waiting?.disabled) fail(`first run: after a 429 the card says "${card(env).buttons.map((b) => b.textContent)}"`);
    const later = realNow() + 21_000;
    Date.now = () => later;
    env.ui.state.lastUpdateMs = later;
    const due = timers;
    timers = [];
    for (const fn of due) fn();
    const free = card(env).button(t("first_run.again"));
    if (!free || free.disabled) fail("first run: the button does not come back after the wait");
  } finally {
    Object.assign(globalThis, { setTimeout: realTimeout, fetch: realFetch });
    Date.now = realNow;
  }
}

/** Row 15 and the UK UI: translated card words, English check texts marked as English. */
function checkUkrainian(env, fail) {
  const { i18n } = env.ui;
  i18n.setLang("uk");
  try {
    const check = startCheck({ items: [item()], lines: [{ level: "fail", name: "wlan0", detail: "no IPv4 address", fix: "join a network" }] });
    const view = render(env, { first_run: firstRun({ check }) });
    if (!view.text.includes("Перевірка під час запуску") || !view.text.includes("Спершу зробіть це:")) fail(`first run: no Ukrainian card words ("${view.text}")`);
    const english = view.all.filter((e) => e.getAttribute("lang") === "en").map((e) => e.textContent).join("|");
    for (const part of ["turn power save off", "Wi-Fi delay", "power save is on", "no IPv4 address", "join a network"]) {
      if (!english.includes(part)) fail(`first run: "${part}" is not marked lang="en" (${english})`);
    }
    if (/[А-Яа-яІіЇїЄє]/.test(english)) fail(`first run: Ukrainian words are marked as English (${english})`);
  } finally {
    i18n.setLang("en");
  }
}

/** Runs the card checks. `env`: the loaded UI and the fixtures of `views.mjs`. */
export async function runFirstRunTests(env, fail) {
  const { status, liveReport } = env.ui.state;
  // Each case alone: a missing element or key fails its case and does not hide the others.
  for (const check of [checkNull, checkOlderService, checkBaseline, checkInjection, checkItemsAndLines, checkStatusWanted, checkControls, checkHeroUnchanged, checkHide, checkUkrainian, checkRateLimit]) {
    try {
      await check(env, fail);
    } catch (e) {
      fail(`first run: ${check.name} threw: ${e.message}`);
    }
  }
  Object.assign(env.ui.state, { status, liveReport }); // the later checks need a status
}
