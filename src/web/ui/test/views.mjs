// Behaviour checks of the built UI (src/web/ui/dist) on a fake DOM: what a person reads on the
// live surfaces for a given status. Run by `scripts/check-ui.mjs`; `fail(msg)` counts a failure.
// Each case renders through the real module functions, so a check fails when a surface shows
// the wrong text or tone, not when the code is only written another way.

import path from "node:path";
import { pathToFileURL } from "node:url";
import { installFakeDom } from "./fake_dom.mjs";

/** A running session; `over` replaces fields. Timestamps are recent, so the data is fresh. */
export function liveStatus(over = {}) {
  const now = new Date().toISOString();
  return {
    now, session: null, started: now, verdict: "all_ok", verdict_since: now, router_not_excluded: false,
    host_stalled: false, ifaces: {}, dropped_records: 0, isp_hop: null, events_count: 0, speed_count: 0,
    site: false, host: null, router: null, lan: null, ...over,
  };
}

/** Loads the built modules once, on a fresh fake DOM. */
export async function loadUi(root) {
  const dom = installFakeDom(path.join(root, "src/web/ui/index.html"));
  const dist = (m) => import(pathToFileURL(path.join(root, "src/web/ui/dist", m + ".js")).href);
  const [state, cards, sessions, now, live, i18n, report, format] = await Promise.all(
    ["state", "cards", "sessions", "now", "live", "i18n", "report", "format"].map(dist));
  return { dom, dist, state: state.state, cards, sessions, now, live, i18n, report, format };
}

/** A report without samples; `over` replaces fields. */
export function emptyReport(over = {}) {
  return {
    session: "s1", from: null, to: null, hours: 0, verdict: null, verdict_summary: "", verdict_code: "unknown",
    verdict_args: {}, network_incidents: 0, load_incidents: 0, observer_incidents: 0, inconclusive_incidents: 0,
    ifaces: [], episodes: [], findings: [], patterns: [], observer_findings: [],
    observer_trust: { level: "clean", reasons: [] }, session_blinds: [], router: null, lan: null, ...over,
  };
}

/** One interface of the status in `state` since `sinceS` seconds. */
function iface(name, pathState, sinceS) {
  return {
    name, role: "wifi", state: pathState, state_since: new Date(Date.now() - sinceS * 1000).toISOString(), last: null,
    wifi: null, channel_load: null, minutes_count: 0, ticks: 0, gw_fail: 0, net_fail: 0, down_s: 0,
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
    state.status = liveStatus({ verdict: "wifi_problem", host_stalled: stalled, ifaces: { wlo1: iface("wlo1", "link_down", 40), eth0: iface("eth0", "ok", 600) } });
    state.liveReport = emptyReport();
    ui.now.renderNowIncidents();
    const n = dom.byId("now-inc-count").textContent;
    const list = dom.byId("now-incidents").textContent;
    if (n !== want) fail(`open episode: recent incidents count ${n} for a Wi-Fi path down for 40 s${stalled ? " under a host stall" : ""}; want ${want}`);
    if (!stalled && !list.includes("wlo1")) fail(`open episode: the list does not name wlo1 ("${list}")`);
  }
}

/** Runs all view checks. */
export async function runViewTests(root, fail) {
  const ui = await loadUi(root);
  checkStale(ui, fail);
  checkNoDataText(ui, fail);
  checkOpenEpisode(ui, fail);
  return ui;
}
