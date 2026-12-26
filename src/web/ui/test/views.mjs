// Behaviour checks of the built UI (src/web/ui/dist) on a fake DOM: what a person reads on the
// live surfaces for a given status. Run by `scripts/check-ui.mjs`; `fail(msg)` counts a failure.
// Each case renders through the real module functions, so a check fails when a surface shows
// the wrong text or tone, not when the code is only written another way.

import { readFileSync } from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { installFakeDom } from "./fake_dom.mjs";
import { runSignInTests } from "./signin.mjs";
import { runFirstRunTests } from "./first_run.mjs";
import { checkClock } from "./clock.mjs";
import { checkKeptFrom } from "./kept_from.mjs";
import { checkBrushOnCutList, checkNowTotal, checkReportTotal } from "./report_total.mjs"; // tasks 0507, 0510
import { checkCanaryMark } from "./canary.mjs";
import { checkCanaryLive } from "./canary_live.mjs";
import { checkReportPaths } from "./report_paths.mjs";
import { checkReportCoverage } from "./report_coverage.mjs";
import { runScenarioF } from "./scenarios_f.mjs";
import { checkEventKinds } from "./event_kinds.mjs";
import { checkGuestRows } from "./guest_rows.mjs"; // task 0491
import { checkUnreadLink } from "./unread_link.mjs"; // task 0628
import { checkSpectrumLabels } from "./spectrum.mjs";
import { checkWifiLink } from "./wifi_link.mjs"; // task 0557
import { checkEvidenceLoad } from "./evidence_load.mjs";
import { checkStatsBound } from "./stats_bound.mjs";
import { checkStatsBoot } from "./stats_boot.mjs";
import { runPlaybookTests } from "./playbooks.mjs";
import { runAccessTests } from "./access.mjs"; // task 0569
import { runHomeTests } from "./home.mjs";
import { runUndoTests } from "./undo.mjs"; // task 0573

/** A running session; `over` replaces fields. Timestamps are recent, so the data is fresh. */
export function liveStatus(over = {}) {
  const now = new Date().toISOString();
  return {
    now, session: null, started: now, verdict: "all_ok", verdict_since: now, router_not_excluded: false,
    host_stalled: false, ifaces: {}, dropped_records: 0, isp_hop: null, events_count: 0, speed_count: 0,
    site: false, host: null, router: null, lan: null, outage_alert: null, first_run: null, ...over,
  };
}

/** Loads the built modules once, on a fresh fake DOM. */
export async function loadUi(root) {
  const dom = installFakeDom(path.join(root, "src/web/ui/index.html"));
  // `copy`: a second instance of the module, for a check that needs its first-load state.
  const dist = (m, copy = 0) => import(pathToFileURL(path.join(root, "src/web/ui/dist", m + ".js")).href + (copy ? "?" + copy : ""));
  const [state, cards, sessions, now, live, i18n, report, format] = await Promise.all(
    ["state", "cards", "sessions", "now", "live", "i18n", "report", "format"].map((m) => dist(m)));
  const readDist = async (m) => readFileSync(path.join(root, "src/web/ui/dist", m + ".js"), "utf8");
  return { dom, dist, readDist, state: state.state, cards, sessions, now, live, i18n, report, format };
}

/** A report without samples; `over` replaces fields. */
export function emptyReport(over = {}) {
  return {
    session: "s1", from: null, to: null, hours: 0, verdict: null, verdict_summary: "", verdict_code: "unknown",
    verdict_args: {}, network_incidents: 0, load_incidents: 0, observer_incidents: 0, inconclusive_incidents: 0,
    ifaces: [], episodes: [], episodes_total: 0, findings: [], patterns: [], observer_findings: [],
    observer_trust: { level: "clean", reasons: [] }, canary: { state: "unknown" }, session_blinds: [], router: null, lan: null, ...over,
  };
}

/** One interface of the status in `state` since `sinceS` seconds. `run`: the open run the
 * monitor sends (task 0379), `[origin, sinceS]` or null. */
function iface(name, pathState, sinceS, run = null) {
  const ago = (s) => new Date(Date.now() - s * 1000).toISOString();
  return {
    name, role: "wifi", state: pathState, state_since: ago(sinceS), last: null,
    wifi: null, channel_load: null, minutes_count: 0, ticks: 0, gw_fail: 0, net_fail: 0, down_s: 0,
    open_run: run ? { origin: run[0], since: ago(run[1]) } : null,
  };
}

/** Task 0269: data older than the stale limit is never shown as live. */
function checkStale(ui, fail) {
  const { dom, state } = ui;
  state.status = liveStatus({ verdict: "router_problem" });
  state.liveReport = null;
  state.control = { enabled: true };
  for (const id of ["switch-pt-btn", "meas-open"]) dom.byId(id).disabled = false;
  const lastMs = Date.now() - 300_000;
  state.lastUpdateMs = lastMs;
  ui.live.updateStaleState();
  ui.cards.renderHeader();
  ui.now.renderHero();
  const tones = /\b(ok|warn|bad|info)\b/;
  const heroCls = dom.byId("hero").className;
  if (tones.test(heroCls)) fail(`stale: the hero keeps its live tone ("${heroCls}") 5 min after the last data`);
  const pillCls = dom.byId("verdict").className;
  if (tones.test(pillCls)) fail(`stale: the header pill keeps its live tone ("${pillCls}")`);
  const since = dom.byId("hero-since").textContent;
  const at = ui.format.fmtTimeShort(new Date(lastMs).toISOString());
  if (!since.includes(at) || since === ui.i18n.t("hero.since", { t: ui.format.fmtTimeShort(state.status.verdict_since) })) {
    fail(`stale: the hero does not say when the last data came (${at}); it says "${since}"`);
  }
  for (const id of ["switch-pt-btn", "meas-open"]) {
    if (!dom.byId(id).disabled) fail(`stale: the control button #${id} stays enabled without fresh data`);
  }
  state.lastUpdateMs = Date.now();
  ui.live.updateStaleState();
  ui.now.renderHero();
  if (!/\bbad\b/.test(dom.byId("hero").className)) fail("stale: fresh data does not give the hero its live tone back");
  for (const id of ["switch-pt-btn", "meas-open"]) {
    if (dom.byId(id).disabled) fail(`stale: #${id} stays disabled after fresh data came`);
  }
}

/** Task 0269: the empty report text follows the cause (young session or no records). */
function checkNoDataText(ui, fail) {
  const { dom, state } = ui;
  const hint = ui.i18n.t("report.no_data_hint");
  const cases = [[3 * 3600, false, "a 3 h session without records"], [20, true, "a session of 20 s"]];
  for (const [ageS, wantHint, what] of cases) {
    state.selectedSession = "__live__";
    state.status = liveStatus({ started: new Date(Date.now() - ageS * 1000).toISOString() });
    state.report = emptyReport({ hours: ageS / 3600 });
    ui.report.renderReport();
    const text = dom.byId("report-kpis").textContent;
    if (text.includes(hint) !== wantHint) fail(`no data: ${what} ${wantHint ? "lacks" : "says"} "${hint}" (text: "${text}")`);
  }
}

/** Task 0269: a bad path that lasts is listed under recent incidents while it lasts. */
function checkOpenEpisode(ui, fail) {
  const { dom, state } = ui;
  const cases = [[false, "1"], [true, "0"]];
  for (const [stalled, want] of cases) {
    const run = [stalled ? "observer" : "network", 40];
    state.status = liveStatus({ verdict: "wifi_problem", host_stalled: stalled, ifaces: { wlo1: iface("wlo1", "link_down", 40, run), eth0: iface("eth0", "ok", 600) } });
    state.liveReport = emptyReport();
    ui.now.renderNowIncidents();
    const n = dom.byId("now-inc-count").textContent;
    const list = dom.byId("now-incidents").textContent;
    if (n !== want) fail(`open episode: recent incidents count ${n} for a Wi-Fi path down for 40 s${stalled ? " under a host stall" : ""}; want ${want}`);
    if (!stalled && !list.includes("wlo1")) fail(`open episode: the list does not name wlo1 ("${list}")`);
  }
}

/** Task 0379: the Now view lists the open run that the monitor sends and counts only a network
 * run. A run of our own load or of the measuring host is a neutral row; a path out of the verdict
 * is not listed. An old report episode of another origin never covers a network run after it.
 * Task 0401: of the report episodes, only those with `network_caused` are listed and counted. */
function checkOpenRunOrigin(ui, fail) {
  const { dom, state } = ui;
  const loadEp = { iface: "wlo1", start: new Date(Date.now() - 600_000).toISOString(), end: new Date(Date.now() - 597_000).toISOString(),
    duration_s: 3, origin: "network", speedtest_active: true };
  const obsEp = { ...loadEp, origin: "observer", speedtest_active: false };
  const reportEp = (name, attribution, network_caused) => ({ ...loadEp, iface: name, speedtest_active: false, cause: "internet_problem",
    state: "wan_down", onset_state: "wan_down", context: [], finding: { attribution, confidence: "low" }, network_caused, load_provoked: false });
  // [case, verdict, ifaces, report episodes, count, names in the list, names not in the list]
  const cases = [
    ["cable never plugged, verdict all_ok", "all_ok", { eth0: iface("eth0", "link_down", 10_800, ["not_in_verdict", 10_800]), wlo1: iface("wlo1", "ok", 10_800) }, [], "0", [], ["eth0"]],
    ["our speed test on wlo1 now", "single_path", { wlo1: iface("wlo1", "wan_down", 20, ["own_load", 20]) }, [], "0", ["wlo1"], []],
    ["USB Wi-Fi reset", "wifi_problem", { wlo1: iface("wlo1", "link_down", 30, ["observer", 30]), eth0: iface("eth0", "ok", 600) }, [], "0", ["wlo1"], []],
    ["outage after our speed test, old report", "single_path", { wlo1: iface("wlo1", "wan_down", 600, ["network", 597]) }, [loadEp], "1", ["wlo1"], []],
    ["outage after a host stall, old report", "single_path", { wlo1: iface("wlo1", "wan_down", 600, ["network", 597]) }, [obsEp], "1", ["wlo1"], []],
    ["one network and one inconclusive report episode", "all_ok", {}, [reportEp("wlo1", "network", true), reportEp("eth0", "inconclusive", false)], "1", ["wlo1"], ["eth0"]],
  ];
  for (const [what, verdict, ifaces, episodes, want, named, absent] of cases) {
    state.status = liveStatus({ verdict, ifaces });
    state.liveReport = emptyReport({ episodes });
    state.lastUpdateMs = Date.now();
    ui.now.renderNowIncidents();
    const n = dom.byId("now-inc-count").textContent;
    const list = dom.byId("now-incidents");
    if (n !== want) fail(`open run: ${what}: recent incidents count ${n}; want ${want}`);
    for (const name of named) if (!list.textContent.includes(name)) fail(`open run: ${what}: the list does not name ${name} ("${list.textContent}")`);
    for (const name of absent) if (list.textContent.includes(name)) fail(`open run: ${what}: the list names ${name} ("${list.textContent}")`);
    const bad = list.querySelectorAll(".inc-item.bad").length;
    if (bad !== Number(want)) fail(`open run: ${what}: ${bad} rows in the bad tone; want ${want}`);
  }
}

/** Task 0393 f3: a sample asks for the status again only while a listed run is open; a path out
 * of the verdict can stay so for the whole session. Task 0397: an origin that the page does not
 * know is not listed, so it does not poll. */
function checkOpenRunPoll(ui, fail) {
  const { state } = ui;
  let feed = null;
  globalThis.EventSource = class {
    constructor() { feed = this; }
    addEventListener() {}
    close() {}
  };
  let asked = 0;
  globalThis.fetch = async (url) => {
    asked += Number(String(url).includes("/api/status"));
    return { ok: false, status: 503, json: async () => null };
  };
  ui.live.connect();
  const sample = JSON.stringify({ type: "sample", ts: new Date().toISOString(), iface: "wlo1", role: "wifi", state: "ok",
    net: { ok: 3, of: 3, rtt_ms: 15 } });
  // The cases without a poll come first: a poll holds the next one back for some seconds.
  for (const [origin, want] of [["not_in_verdict", 0], ["a_newer_origin", 0], ["observer", 1]]) {
    state.status = liveStatus({ ifaces: { wlo1: iface("wlo1", "ok", 600), eth0: iface("eth0", "link_down", 600, [origin, 600]) } });
    asked = 0;
    feed.onmessage({ data: sample });
    if (asked !== want) fail(`open run poll: ${asked} status requests for a ${origin} run; want ${want}`);
  }
}

/** A support pack for the provider audience with the given readiness; `over` replaces fields. */
function supportPack(readiness) {
  return {
    generated_at: new Date().toISOString(), audience: "isp", lang: "en", redaction: "standard", title: "T",
    verdict_headline: "H", methodology: [], ruled_out: { items: [] }, asks: [], findings: [], session_limits: [],
    points: [], incidents: [], incidents_total: 0, security_notes: [], free_text_notes: [], short_text: "ticket text",
    readiness: { level: "low", warnings: ["W"], warning_codes: [], do_not_file_isp_line_ticket: false, suggested_audience: null,
      choose_recipient: false, ...readiness },
  };
}

const tick = () => new Promise((r) => setTimeout(r, 0));

/** Task 0279: a Wi-Fi or observer verdict warns first and does not preselect the provider. */
async function checkSupportDialog(ui, fail) {
  const { dom, state } = ui;
  const support = await ui.dist("support");
  support.initSupportDialog();
  // Task 0376: the dialog reads only `choose_recipient` (`pack_rules::readiness`), no warning code.
  const cases = [
    ["a Wi-Fi-only fault", { do_not_file_isp_line_ticket: true, suggested_audience: "landlord", warning_codes: ["warn_isp_line_healthy_wifi_only"], choose_recipient: true }, true],
    ["an observer verdict", { warning_codes: ["warn_observer_polluted"], choose_recipient: true }, true],
    ["a disturbed host with another warning code", { warning_codes: ["warn_host_renamed"], choose_recipient: true }, true],
    ["a line fault", {}, false],
    ["a line fault with the observer code", { warning_codes: ["warn_observer_polluted"] }, false],
  ];
  for (const [what, readiness, warnFirst] of cases) {
    globalThis.fetch = async () => ({ ok: true, status: 200, json: async () => supportPack(readiness) });
    state.selectedSession = "s1";
    dom.byId("support-dialog").close();
    support.openSupportDialog(["s1"]);
    for (let k = 0; k < 5; k++) await tick();
    const aud = dom.byId("sup-audience").value;
    const warnShown = !dom.byId("sup-warnings").hidden;
    const text = dom.byId("sup-text").value;
    if (warnFirst) {
      if (aud === "isp") fail(`support: ${what} preselects the provider (ISP) as the audience`);
      if (!warnShown) fail(`support: ${what} shows no warning first`);
      if (text) fail(`support: ${what} shows the provider ticket text before an audience is chosen`);
    } else if (aud !== "isp" || text !== "ticket text") {
      fail(`support: ${what} does not open for the provider with its ticket text (audience "${aud}")`);
    }
  }
}

/** Task 0763: the dialog sends no level until the person chooses one, shows the level of the pack,
 * keeps a choice when the audience changes, and forgets it when it opens again. */
async function checkSupportLevel(ui, fail) {
  const { dom, state } = ui;
  const support = await ui.dist("support");
  const control = state.control;
  const asked = [];
  globalThis.fetch = async (url) => {
    const q = new URL(url, "http://localhost").searchParams;
    asked.push(q);
    const audience = q.get("audience");
    // A stand-in for the server: the test reads only that the dialog repeats its answer.
    const redaction = q.get("redact") ?? (audience === "admin" ? "standard" : "strict");
    return { ok: true, status: 200, json: async () => ({ ...supportPack({}), audience, redaction }) };
  };
  const settle = async () => { for (let k = 0; k < 5; k++) await tick(); };
  const open = async (id) => {
    dom.byId("support-dialog").close();
    support.openSupportDialog([id]);
    await settle();
  };
  const choose = async (id, value) => {
    dom.byId(id).value = value;
    for (const fn of dom.byId(id).listeners.change ?? []) fn();
    await settle();
  };
  // `sent`: the level in the request and in both downloads; `shown`: the level in the list.
  const want = (step, sent, shown) => {
    const level = (id) => new URL(dom.byId(id).href, "http://localhost").searchParams.get("redact");
    const got = [asked.at(-1).get("redact"), level("sup-dl-md"), level("sup-dl-html"), dom.byId("sup-redact").value];
    if (got.join() !== [sent, sent, sent, shown].join()) fail(`support level: ${step}: sent and shown are "${got}", not "${sent}" and "${shown}"`);
  };
  state.control = { ...control, enabled: true };
  await open("s1");
  want("opened", null, "strict");
  await choose("sup-audience", "admin");
  want("audience before a choice", null, "standard");
  await choose("sup-audience", "landlord");
  want("audience back before a choice", null, "strict");
  await choose("sup-redact", "standard");
  want("a choice", "standard", "standard");
  await choose("sup-audience", "isp");
  want("audience after a choice", "standard", "standard");
  await choose("sup-lang", "uk");
  want("language after a choice", "standard", "standard");
  await open("s2");
  want("opened for another session", null, "strict");
  await choose("sup-redact", "none");
  want("none with control", "none", "none");
  state.control = { ...control, enabled: false };
  await choose("sup-audience", "landlord");
  want("none after control is gone", null, "strict");
  state.control = control;
}

/** The limits as `/api/limits` sends them (the Rust constants). */
const LIMITS = {
  avail_good_pct: 99.9, avail_poor_pct: 99, signal_good_dbm: -65, signal_weak_dbm: -75, busy_crowded_pct: 50,
  busy_congested_pct: 70, drops_noticeable_per_h: 1, drops_bad_per_h: 5, micro_drops_tolerated: 3,
};

function reportIface(over) {
  return {
    iface: "wlo1", role: "wifi", ticks: 3600, availability_pct: 99.95, episodes: 0, micro_drops: 0, down_s: 0, longest_s: 0,
    gw_rtt_med: 2, net_rtt_med: 12, loaded_gw_rtt_med: null, loaded_net_rtt_med: null, peak_net_rtt_p95: null,
    signal_med: -74.6, busy_med: null, retry_rate_per_min: null, stalls: 0, roams: 0, speed_med_mbps: null, hours: [], ...over,
  };
}

function compareRow(over) {
  return {
    id: "a", label: "A", host: "h", point: null, from: new Date(Date.now() - 7200e3).toISOString(), to: new Date().toISOString(),
    hours: 2, iface: "wlo1", bands: [], availability_pct: 99.9, outages: 0, micro_drops: 0, stalls: 0, outages_per_h: 0,
    micro_per_h: 0, gw_rtt_med: null, net_rtt_med: null, loaded_net_rtt_med: null, signal_med: -74.6, speed_med_mbps: null,
    retry_rate_per_min: null, observer_incidents: 0, measured: true, rf: null, ...over,
  };
}

/** Task 0361: a signal near the weak limit prints as `verdict::printed_dbm`; the compare table
 * shows no span as no hours and the real observer count; advice actions get the limit tokens. */
async function checkPrintedDbm(ui, fail) {
  const { dom, state } = ui;
  (await ui.dist("status")).setLimits(LIMITS);
  state.selectedSession = "__live__";
  state.status = liveStatus({ started: new Date(Date.now() - 7200e3).toISOString() });
  state.report = emptyReport({ hours: 2, ifaces: [reportIface({})] });
  ui.report.renderReport();
  const kpis = dom.byId("report-kpis").textContent;
  if (!kpis.includes("-74.6dBm")) fail(`dBm: the report signal tile of -74.6 dBm does not print -74.6 ("${kpis}")`);

  const empty = compareRow({ id: "b", label: "B", from: null, to: null, hours: 0, measured: false, signal_med: null, observer_incidents: 3 });
  const rep = { tolerance_s: 2, network_matches: [], clock_warnings: [], clock_warnings_msg: [], sessions: [compareRow({ not_ranked: true }), empty],
    overlap_hours: 0, findings: [], findings_msg: [],
    // Task 0222: a drop that only a polluted observer saw has its own label, not "Partly".
    correlated: [{ start: new Date().toISOString(), end: new Date().toISOString(), kind: "not_confirmed", detail: "", affected: ["A"], unaffected: ["B"] }] };
  globalThis.fetch = async () => ({ ok: true, status: 200, json: async () => rep });
  ui.sessions.initSessions();
  state.compareSel = ["a", "b"];
  for (const fn of dom.byId("cmp-btn").listeners.click ?? []) fn();
  for (let k = 0; k < 5; k++) await tick();
  const rows = dom.byId("compare-body").querySelectorAll("tr").map((r) => r.childNodes.map((c) => c.textContent));
  const rowOf = (key) => rows.find((r) => r[0] === ui.i18n.t(key)) ?? [];
  if (rowOf("report.wifi_med")[1] !== "-74.6 dBm") fail(`dBm: the compare table prints ${rowOf("report.wifi_med")[1]} for -74.6 dBm`);
  const pills = dom.byId("compare-body").querySelectorAll("span.pill").map((p) => p.textContent).join(", ");
  const wantPills = [ui.i18n.t("cmp.not_ranked"), ui.i18n.t("cmp.k_not_confirmed")].join(", ");
  if (pills !== wantPills) fail(`compare: the column mark and the incident label are "${pills}", not "${wantPills}"`);
  const [, headA, headB] = rows[0] ?? [];
  const mark = ui.i18n.t("cmp.not_ranked");
  if (!headA?.includes(mark) || headB?.includes(mark)) fail(`compare: the column heads are "${headA}" and "${headB}"; only the first is not ranked`);
  if (rowOf("cmp.hours")[2] !== "–") fail(`compare: a session without a span shows "${rowOf("cmp.hours")[2]}" hours`);
  if (rowOf("report.obs_inc")[2] !== "3") fail(`compare: a session without ticks shows "${rowOf("report.obs_inc")[2]}" observer incidents, not 3`);

  state.advice = { items: [{ code: "wifi_weak", title: "T", severity: "warn", category: "wifi", evidence: "E", recommendation: "R", args: { iface: "wlo1", dbm: "-80" } }] };
  (await ui.dist("audit")).renderAdvice();
  const rec = dom.byId("advice-list").querySelector("div.advice-rec")?.textContent ?? "";
  if (!rec.includes("−75")) fail(`advice: the action text does not fill the limit token ("${rec}")`);
}

/** The stall view on every live surface (task 0364; review 0364 Opus r1 f1): a surface that
 * uses `verdictLabel` in place of `liveLabel` shows a red layer name and fails here. */
function checkStallView(ui, fail) {
  const { dom, state } = ui;
  const want = ui.i18n.t("headline.live_host_stalled");
  for (const verdict of ["router_problem", "wifi_problem", "line_problem"]) {
    state.status = liveStatus({ verdict, host_stalled: true });
    state.liveReport = null;
    state.lastUpdateMs = Date.now();
    ui.cards.renderHeader();
    ui.sessions.renderSessionList();
    ui.now.renderHero();
    const pill = dom.byId("verdict");
    const row = dom.byId("session-list").querySelector("span.pill");
    const hero = dom.byId("hero-title");
    const views = [["header pill (cards.ts)", pill.textContent, pill.className],
      ["live session row (sessions.ts)", row?.textContent, row?.className ?? ""],
      ["hero (now.ts)", hero.textContent, dom.byId("hero").className]];
    for (const [where, text, cls] of views) {
      if (text !== want) fail(`stall view: ${where} shows "${text}" for ${verdict} with the stall mark; want "${want}"`);
      if (/\bbad\b/.test(cls)) fail(`stall view: ${where} has the tone "bad" for ${verdict} with the stall mark (a network fault)`);
    }
  }
}

/** Task 0377 (owner decision: keep the UI copy): `printedDbm` gives the strings of the shared table
 * `dbm-parity.json`. The Rust test in `crates/lw-core/src/verdict/dbm.rs` checks `printed_dbm`
 * against the same table, so a change of either rule fails one of the two tests. */
async function checkPrintedDbmParity(ui, fail) {
  const status = await ui.dist("status");
  const table = JSON.parse(readFileSync(new URL("./dbm-parity.json", import.meta.url), "utf8"));
  if (LIMITS.signal_weak_dbm !== table.weak_dbm) fail(`dBm parity: the table has the weak limit ${table.weak_dbm}; the UI test ${LIMITS.signal_weak_dbm}`);
  status.setLimits(LIMITS);
  for (const [dbm, want] of table.rows) {
    const got = status.printedDbm(dbm);
    if (got !== want) fail(`dBm parity: the UI prints ${dbm} as "${got}"; the Rust rule prints "${want}"`);
  }
}

/** Task 0269 r1 F2: a change of the stale state colours the live session row again at once. */
function checkStaleSessionRow(ui, fail) {
  const { dom, state } = ui;
  state.status = liveStatus({ verdict: "router_problem" });
  state.liveReport = null;
  state.lastUpdateMs = Date.now();
  ui.live.updateStaleState();
  ui.sessions.renderSessionList();
  const tone = () => dom.byId("session-list").querySelector("span.pill")?.className ?? "";
  state.lastUpdateMs = Date.now() - 300_000;
  ui.live.updateStaleState();
  if (/\bbad\b/.test(tone())) fail(`stale: the live session row keeps its live tone ("${tone()}") when data goes stale`);
  state.lastUpdateMs = Date.now();
  ui.live.updateStaleState();
  if (!/\bbad\b/.test(tone())) fail(`stale: the live session row does not get its colour back with fresh data ("${tone()}")`);
}

/** Task 0269 r1 F3: while data is stale, no open run is shown as live. Link down since 30 min,
 * the last data came 29 min ago: no "still open (30 min)". Choice: the run is hidden. */
function checkStaleOpenRun(ui, fail) {
  const { dom, state } = ui;
  state.status = liveStatus({ verdict: "wifi_problem", ifaces: { wlo1: iface("wlo1", "link_down", 1800, ["network", 1800]), eth0: iface("eth0", "ok", 3600) } });
  state.liveReport = emptyReport();
  state.lastUpdateMs = Date.now();
  ui.live.updateStaleState();
  ui.now.renderNowIncidents();
  state.lastUpdateMs = Date.now() - 1740_000;
  ui.live.updateStaleState();
  const list = dom.byId("now-incidents").textContent;
  const open = ui.i18n.t("now.open_run", { state: "", t: "", d: "" }).replace(/[^a-z]+/gi, " ").trim().split(" ").pop();
  if (list.includes("wlo1") || (open && list.includes(open))) fail(`stale: an open run is shown as live while data is stale ("${list}")`);
  if (dom.byId("now-inc-count").textContent !== "0") fail(`stale: the incident count still counts the open run (${dom.byId("now-inc-count").textContent})`);
  state.lastUpdateMs = Date.now();
  ui.live.updateStaleState();
}

/** Tasks 0390 and 0628: the hero of a session that measured nothing or almost nothing shows its own
 * title with the warn tone and the sentence with the limit filled in, never a healthy one or a raw
 * `{pct}`. */
function checkLittleMeasured(ui, fail) {
  const { dom, state } = ui;
  for (const [code, args] of [["little_measured", { pct: "5" }], ["little_read", { pct: "5" }], ["nothing_read", {}]]) {
    state.status = liveStatus({ verdict: "unknown" });
    state.liveReport = emptyReport({ verdict: "unknown", verdict_code: code, verdict_args: args });
    state.lastUpdateMs = Date.now();
    ui.live.updateStaleState();
    ui.now.renderHero();
    const title = dom.byId("hero-title").textContent;
    const want = ui.i18n.t(`headline.${code}`);
    if (title !== want || title === `headline.${code}`) fail(`${code}: the hero title is "${title}"`);
    if (!/\bwarn\b/.test(dom.byId("hero").className)) fail(`${code}: the hero tone is "${dom.byId("hero").className}"`);
    const sentence = dom.byId("verdict-explain").textContent;
    if (sentence !== ui.i18n.t(`vc.${code}`, args) || (args.pct && !sentence.includes("5%"))) {
      fail(`${code}: the hero sentence is "${sentence}"`);
    }
  }
}

/** Task 0420: the event list has a line for each alert, in the UI language. */
async function checkOutageAlert(ui, fail) {
  const { dom, state } = ui;
  const events = await ui.dist("events");
  const words = (title) => ({ title, body: title + " body" });
  const alert = { at: new Date().toISOString(), kind: "network", verdict: "wifi_problem", en: words("EN alert"), uk: words("UK alert") };
  for (const [lang, want] of [["en", "EN alert"], ["uk", "UK alert"]]) {
    ui.i18n.setLang(lang);
    state.events = [];
    state.alerts = [alert];
    state.evFilter = "important";
    events.renderEvents();
    if (!dom.byId("events").textContent.includes(want)) fail(`outage alert (${lang}): the event list has no line "${want}"`);
  }
  ui.i18n.setLang("en");
  state.alerts = [];
}

/** One interface with a sample, for the first screen (task 0270). */
function sampled(name, role, pathState, over = {}) {
  const sample = {
    iface: name, role, state: pathState, link: { carrier: true, gateway: "192.0.2.1" }, gw: { ok: true, rtt_ms: 3 },
    isp: { ok: true, rtt_ms: 12 }, net: { ok: 3, of: 3, rtt_ms: 18 }, dns: { ok: true, rtt_ms: 20 }, ...over,
  };
  return { ...iface(name, pathState, 60), role, last: sample };
}

const DEAD = { gw: { ok: false }, isp: { ok: false }, net: { ok: 0, of: 3 }, dns: { ok: false } };

/** Renders the first screen for a status and a live report. */
function firstScreen(ui, status, report = null) {
  ui.state.status = liveStatus(status);
  ui.state.liveReport = report;
  ui.state.lastUpdateMs = Date.now();
  ui.state.selectedSession = "s1"; // no event reload from the server in these checks
  ui.now.renderHero();
  const text = (id) => ui.dom.byId(id)?.textContent ?? "";
  const hops = (ui.dom.byId("strip")?.querySelectorAll("span.chip-hop") ?? []).map((h) => [h.textContent, h.className]);
  return { text, hops };
}

/** Task 0270 test 1 (and hard case "one path only"): plain words first, numbers in Details. */
function checkFirstScreenWifi(ui, fail) {
  const { t } = ui.i18n;
  const ifaces = { wlo1: sampled("wlo1", "wifi", "lan_down", DEAD), eth0: sampled("eth0", "ethernet", "ok") };
  const report = emptyReport({ verdict: "wifi_problem", verdict_code: "x", verdict_summary: "wlo1 weak: -79 dBm" });
  const view = firstScreen(ui, { verdict: "wifi_problem", ifaces }, report);
  const first = view.text("verdict-explain");
  if (/wlo1|eth0|dBm|\bms\b/.test(first) || first !== t("hero.live.wifi_problem")) fail(`first screen: the Wi-Fi sentence is "${first}"`);
  if (view.text("hero-next-text") !== t("next.wifi_problem")) fail(`first screen: Wi-Fi next step is "${view.text("hero-next-text")}"`);
  if (!view.text("hero-report").includes("-79 dBm")) fail(`first screen: Details lacks the report sentence ("${view.text("hero-report")}")`);
  const strip = view.hops.map((h) => h[0]).join("|");
  if (/wlo1|eth0|dBm|\bms\b|192\.0/.test(strip)) fail(`first screen: the strip shows names or numbers ("${strip}")`);
  if (!ui.dom.byId("topo").textContent.includes("wlo1")) fail("first screen: Details lacks the interface names");
  const one = firstScreen(ui, { verdict: "line_problem", router_not_excluded: true, ifaces: { wlo1: ifaces.wlo1 } });
  if (one.text("hero-next-text") !== t("next.line_problem") + " " + t("next.one_path")) fail(`first screen: one path next step is "${one.text("hero-next-text")}"`);
  if (one.hops.some((h) => h[0] === t("strip.cable"))) fail("first screen: one path shows a Cable hop");
}

/** Task 0270 test 2: one alert line in the hero (also without ntfy), no second banner. */
function checkFirstScreenAlert(ui, fail) {
  const { t } = ui.i18n;
  const words = { title: "Alert title", body: "Alert body 60 s" };
  const uk = { title: "Назва сповіщення", body: "Текст сповіщення 60 с" };
  const at = new Date().toISOString();
  for (const [kind, key] of [["network", "hero.alert_open"], ["host_stalled", "hero.alert_open_host"]]) {
    const view = firstScreen(ui, { verdict: "internet_problem", outage_alert: { at, kind, verdict: "internet_problem", en: words, uk } });
    const line = view.text("hero-alert");
    if (line !== t(key, { t: ui.format.fmtTimeShort(at) }) || ui.dom.byId("hero-alert")?.hidden) fail(`first screen: ${kind} alert line is "${line}"`);
    if (ui.dom.byId("outage-alert")) fail("first screen: the separate alert banner is still on the page");
    if (!view.text("hero-alert-text").includes(words.body)) fail("first screen: Details lacks the alert text");
  }
  ui.i18n.setLang("uk");
  const ukView = firstScreen(ui, { verdict: "internet_problem", outage_alert: { at, kind: "network", verdict: "internet_problem", en: words, uk } });
  const full = ukView.text("hero-alert-text");
  if (!full.includes(uk.body) || full.includes(words.body)) fail(`first screen: UK Details alert text is "${full}"`);
  ui.i18n.setLang("en");
  firstScreen(ui, { verdict: "all_ok" });
  if (!ui.dom.byId("hero-alert")?.hidden) fail("first screen: the alert line stays after the recovery");
}

/** Task 0270 test 3 and the first seconds: the past outage under "All OK", none while unknown. */
function checkFirstScreenOutage(ui, fail) {
  const { t } = ui.i18n;
  const ago = (s) => new Date(Date.now() - s * 1000).toISOString();
  const episode = { iface: "wlo1", start: ago(840), end: ago(120), duration_s: 720, cause: "internet_problem", network_caused: true };
  const view = firstScreen(ui, { verdict: "all_ok" }, emptyReport({ verdict: "all_ok", episodes: [episode] }));
  const line = view.text("hero-last");
  if (view.text("hero-title") !== t("verdict.all_ok")) fail(`first screen: title after an outage is "${view.text("hero-title")}"`);
  const want = t("hero.last_outage_recent", { layer: t("verdict.internet_problem"), t: ui.format.fmtTimeShort(episode.start), d: ui.format.fmtDur(720), ago: ui.format.fmtDur(120) });
  if (line !== want) fail(`first screen: last outage line is "${line}"`);
  const start = firstScreen(ui, { verdict: "unknown", verdict_since: null, ifaces: { wlo1: sampled("wlo1", "wifi", "unknown", DEAD) } });
  if (start.text("hero-next-text") !== t("next.unknown")) fail(`first screen: first seconds next step is "${start.text("hero-next-text")}"`);
  if (!ui.dom.byId("hero-last")?.hidden) fail("first screen: an outage line shows before the first answer");
  if (start.hops.some((h) => /\b(bad|warn)\b/.test(h[1]))) fail(`first screen: the first seconds blame a hop (${start.hops.map((h) => h[1])})`);
}

/** Task 0270 test 4: a host stall blames no network. */
function checkFirstScreenStall(ui, fail) {
  const { t } = ui.i18n;
  const ifaces = { wlo1: sampled("wlo1", "wifi", "lan_down", DEAD), eth0: sampled("eth0", "ethernet", "wan_down", DEAD) };
  const view = firstScreen(ui, { verdict: "internet_problem", host_stalled: true, ifaces });
  if (view.text("hero-next-text") !== t("next.canary_bad")) fail(`first screen: stall next step is "${view.text("hero-next-text")}"`);
  const [device, ...rest] = view.hops;
  if (!/\bbad\b/.test(device?.[1] ?? "")) fail("first screen: the stalled device is not red");
  const red = rest.filter((h) => !/\bneutral\b/.test(h[1]));
  if (!rest.length || red.length) fail(`first screen: stall view colours the network (${red.map((h) => h.join(" "))})`);
  if (ui.dom.byId("topo").querySelectorAll("span.link-tag.bad").length) fail("first screen: stall view has a red path in Details");
}

/** Task 0270 (review r1 f1): a partial failure on the hop that the headline names stays warned. */
function checkFirstScreenNamedHop(ui, fail) {
  const { t } = ui.i18n;
  const rows = [["internet_problem", "now.internet", { net: { ok: 0, of: 3 } }], ["line_problem", "now.provider", { isp: { ok: false } }],
    ["upstream_problem", "now.internet", { net: { ok: 0, of: 3 } }], ["upstream_problem", "now.provider", { isp: { ok: false } }]];
  // Task 0770: no path proves that the router answered, so the router is a suspect too, never green.
  rows.push(["router_or_beyond", "now.router", { gw: { ok: false }, net: { ok: 0, of: 3 } }]);
  for (const [verdict, hop, broken] of rows) {
    const ifaces = { wlo1: sampled("wlo1", "wifi", "wan_down", broken), eth0: sampled("eth0", "ethernet", "ok") };
    const got = firstScreen(ui, { verdict, ifaces }).hops.find((h) => h[0] === t(hop))?.[1];
    if (!/\bwarn\b/.test(got ?? "")) fail(`first screen: ${verdict} shows the ${hop} hop as "${got}"`);
  }
}

/** Task 0770: a router that is not proven to answer gets no "call the provider". */
function checkFirstScreenRouterOrBeyond(ui, fail) {
  const { t } = ui.i18n;
  const ifaces = { wlo1: sampled("wlo1", "wifi", "wan_down", DEAD), eth0: sampled("eth0", "ethernet", "wan_down", DEAD) };
  const view = firstScreen(ui, { verdict: "router_or_beyond", ifaces });
  const got = ["hero-title", "verdict-explain", "hero-next-text"].map((id) => view.text(id));
  const want = ["verdict", "hero.live", "next"].map((k) => t(k + ".router_or_beyond"));
  if (got.join("|") !== want.join("|")) fail(`first screen: router_or_beyond shows ${got.join(" | ")}`);
  if (/provider/i.test(got.join(" "))) fail(`first screen: router_or_beyond names the provider: ${got.join(" | ")}`);
}

/** Task 0270 test 5: a DNS failure under a Wi-Fi headline is not a second warning. */
function checkFirstScreenDns(ui, fail) {
  const { t } = ui.i18n;
  const ifaces = { wlo1: sampled("wlo1", "wifi", "dns_down", { dns: { ok: false } }), eth0: sampled("eth0", "ethernet", "ok", { dns: { ok: false } }) };
  const view = firstScreen(ui, { verdict: "wifi_problem", ifaces });
  const net = view.hops.find((h) => h[0] === t("now.internet"));
  if (!net || /\b(warn|bad)\b/.test(net[1])) fail(`first screen: the Internet hop under a Wi-Fi headline is "${net?.[1]}"`);
  if (!ui.dom.byId("topo").textContent.includes(t("now.dns_fail_short"))) fail("first screen: Details lacks the DNS failure");
}

/** Runs all view checks. */
export async function runViewTests(root, fail) {
  const ui = await loadUi(root);
  checkStallView(ui, fail);
  checkStale(ui, fail);
  checkNoDataText(ui, fail);
  checkOpenEpisode(ui, fail);
  checkOpenRunOrigin(ui, fail);
  checkOpenRunPoll(ui, fail);
  await checkSupportDialog(ui, fail);
  await checkSupportLevel(ui, fail);
  await checkPrintedDbm(ui, fail);
  await checkPrintedDbmParity(ui, fail);
  checkStaleSessionRow(ui, fail);
  checkStaleOpenRun(ui, fail);
  checkLittleMeasured(ui, fail);
  checkKeptFrom(ui, emptyReport, fail);
  checkReportTotal(ui, emptyReport, fail);
  checkNowTotal(ui, liveStatus, emptyReport, fail);
  checkBrushOnCutList(ui, emptyReport, fail);
  checkCanaryMark(ui, emptyReport, fail);
  await checkCanaryLive(ui, liveStatus, emptyReport, fail);
  checkReportPaths(ui, emptyReport, fail);
  checkReportCoverage(ui, emptyReport, fail);
  checkClock(ui, fail);
  await checkOutageAlert(ui, fail);
  await runScenarioF(ui, liveStatus, emptyReport, fail);
  await checkEventKinds(ui, fail);
  await checkGuestRows(ui, fail);
  await checkUnreadLink(ui, liveStatus, emptyReport, fail);
  await checkSpectrumLabels(ui, fail); // task 0486 r3
  await checkWifiLink(ui, fail);
  await checkEvidenceLoad(ui, fail);
  await checkStatsBound(ui, fail); // task 0487
  await checkStatsBoot(ui, fail); // task 0531
  await runPlaybookTests(ui, root, liveStatus, fail); // task 0433
  // Each case alone: a missing key or element fails its case and does not hide the others.
  for (const check of [checkFirstScreenWifi, checkFirstScreenAlert, checkFirstScreenOutage, checkFirstScreenStall, checkFirstScreenNamedHop, checkFirstScreenRouterOrBeyond, checkFirstScreenDns]) {
    try {
      check(ui, fail);
    } catch (e) {
      fail(`first screen: ${check.name} threw: ${e.message}`);
    }
  }
  await runFirstRunTests({ ui, liveStatus, emptyReport }, fail);
  ui.state.selectedSession = "__live__";
  await runAccessTests(ui, fail);
  await runSignInTests(ui, fail);
  // Last: they install pages of their own.
  await runHomeTests(root, fail); // task 0572
  await runUndoTests(root, fail);
  return ui;
}
