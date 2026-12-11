// Task 0507: the API sends the newest 100 episodes and the total. The incident badge of the report
// says "100 of 120" (and the Ukrainian text) when the list is cut, the plain count when it is not,
// and the brush text names the list and the total.

const BASE = Date.parse("2026-03-02T00:00:00Z");

/** `n` one-minute-apart outages of 10 s, newest first, as the API sends them. */
function episodes(n) {
  return Array.from({ length: n }, (_, i) => {
    const start = BASE + (n - 1 - i) * 60_000;
    return { iface: "wlo1", role: "wifi", start: new Date(start).toISOString(), end: new Date(start + 10_000).toISOString(),
      duration_s: 10, origin: "network", speedtest_active: false, cause: "lan_problem", state: "lan_down", onset_state: "lan_down",
      context: [], finding: { attribution: "network", confidence: "medium", evidence: [], blinded: [] }, network_caused: true,
      one_path_layer: false, load_provoked: false, band: null };
  });
}

/** Runs the checks of the incident badge. */
export function checkReportTotal(ui, emptyReport, fail) {
  const { dom, state, i18n } = ui;
  // The brush covers the 10 oldest listed outages: minutes 0..9 of the list.
  const brush = [BASE, BASE + 9 * 60_000 + 5_000];
  // [language, rows sent, total, brush, badge]
  const cases = [
    ["en", 55, 55, null, "55"],
    ["en", 100, 100, null, "100"],
    ["en", 100, 120, null, "100 of 120"],
    ["uk", 100, 120, null, "100 з 120"],
    ["en", 55, 55, brush, "10 / 55"],
    ["en", 100, 120, brush, "10 / 100 in the list, 120 in all"],
    ["uk", 100, 120, brush, "10 / 100 у списку, усього 120"],
  ];
  for (const [lang, rows, total, br, want] of cases) {
    i18n.setLang(lang);
    state.selectedSession = "s1";
    state.brushRange = br;
    state.report = emptyReport({ hours: 2, episodes: episodes(rows), episodes_total: total });
    ui.report.renderReport();
    const got = dom.byId("inc-count").textContent;
    if (got !== want) fail(`incident badge (${lang}, ${rows} of ${total}, brush ${br ? "on" : "off"}): "${got}", not "${want}"`);
  }
  state.brushRange = null;
  i18n.setLang("en");
}

// Task 0510: the Now badge counts the network-caused episodes of the whole session
// (`network_episodes_total`), not of the cut list of 100, and adds each open network run once.

/** A running status with one open network run on `wlo1` since 30 s. */
function statusWithRun(liveStatus) {
  const since = new Date(Date.now() - 30_000).toISOString();
  return liveStatus({ verdict: "wifi_problem", ifaces: { wlo1: {
    name: "wlo1", role: "wifi", state: "link_down", state_since: since, last: null, wifi: null, channel_load: null,
    minutes_count: 0, ticks: 0, gw_fail: 0, net_fail: 0, down_s: 0, open_run: { origin: "network", since } } } });
}

/** Runs the checks of the Now badge. */
export function checkNowTotal(ui, liveStatus, emptyReport, fail) {
  const { dom, state } = ui;
  // The newest 100 of 120: 40 of them network-caused; 60 in the whole session.
  const cut = episodes(100).map((e, i) => ({ ...e, network_caused: i % 5 < 2 }));
  // A closed network episode on wlo1 that ends after the open run started: the run is the same outage.
  const now = Date.now();
  const covering = { ...cut[0], start: new Date(now - 60_000).toISOString(), end: new Date(now - 5_000).toISOString() };
  // Review 0510 f1: the covering network episode of wlo1 is older than the newest 100 (all of the
  // observer); the path row sends its end.
  const observer = episodes(100).map((e) => ({ ...e, origin: "observer", network_caused: false }));
  const lastEnd = [{ iface: "wlo1", network_last_end: new Date(now - 5_000).toISOString() }];
  // [case, status, episodes, total, network total, badge, path rows]
  const cases = [
    ["cut list, no open run", liveStatus(), cut, 120, 60, "60"],
    ["cut list, one open network run", statusWithRun(liveStatus), cut, 120, 60, "61"],
    ["cut list, the open run is a listed closed episode", statusWithRun(liveStatus), [covering, ...cut.slice(1)], 120, 60, "60"],
    ["cut list, the open run is a closed episode not in the list", statusWithRun(liveStatus), observer, 101, 1, "1", lastEnd],
    ["whole list of 55", liveStatus(), episodes(55), 55, 55, "55"],
    ["whole list of 55, one open network run", statusWithRun(liveStatus), episodes(55), 55, 55, "56"],
  ];
  for (const [what, status, eps, total, net, want, ifaces = []] of cases) {
    state.status = status;
    state.lastUpdateMs = Date.now();
    state.liveReport = emptyReport({ ifaces, episodes: eps, episodes_total: total, network_episodes_total: net });
    ui.now.renderNowIncidents();
    const got = dom.byId("now-inc-count").textContent;
    if (got !== want) fail(`Now badge: ${what}: "${got}", not "${want}"`);
  }
  checkNowListOnCut(ui, liveStatus, emptyReport, fail);
  state.liveReport = null;
}

/** Review 0510 f2: the newest 100 hold no network incident, 20 older ones do. The badge says
 * "20"; the list does not say "no network incidents in this session" but names the 20. */
function checkNowListOnCut(ui, liveStatus, emptyReport, fail) {
  const { dom, state, i18n } = ui;
  const observer = episodes(100).map((e) => ({ ...e, origin: "observer", network_caused: false }));
  // [language, text that must be in the list]
  const cases = [
    ["en", "No network incident in the newest 100 episodes. Older network incidents not in the list: 20."],
    ["uk", "Серед 100 найновіших епізодів мережевих інцидентів немає. Старіших мережевих інцидентів поза списком: 20."],
  ];
  for (const [lang, want] of cases) {
    i18n.setLang(lang);
    state.status = liveStatus();
    state.lastUpdateMs = Date.now();
    state.liveReport = emptyReport({ episodes: observer, episodes_total: 120, network_episodes_total: 20 });
    ui.now.renderNowIncidents();
    const badge = dom.byId("now-inc-count").textContent;
    const text = dom.byId("now-incidents").textContent;
    if (badge !== "20") fail(`Now list on a cut list (${lang}): badge "${badge}", not "20"`);
    if (text.includes(i18n.t("now.no_incidents"))) fail(`Now list on a cut list (${lang}): says "${text}"`);
    if (!text.includes(want)) fail(`Now list on a cut list (${lang}): lacks "${want}" ("${text}")`);
  }
  i18n.setLang("en");
}

/** Task 0510 (review 0507 f1): a brush range on old episodes that are not in the cut list does
 * not say "no episodes in this session"; a whole list with an empty range still says it. */
export function checkBrushOnCutList(ui, emptyReport, fail) {
  const { dom, state, i18n } = ui;
  const before = [BASE - 3600_000, BASE - 1800_000]; // before the oldest listed episode
  // [language, rows sent, total, says "no episodes in this session", text that must be in the list]
  const cases = [
    ["en", 100, 120, false, "Older episodes are not in the list"],
    ["uk", 100, 120, false, "Старіших епізодів у ньому немає"],
    ["en", 55, 55, true, "No outage or stall episodes detected in this session."],
  ];
  for (const [lang, rows, total, saysEmpty, want] of cases) {
    i18n.setLang(lang);
    const empty = i18n.t("report.inc_empty");
    state.selectedSession = "s1";
    state.brushRange = before;
    state.report = emptyReport({ hours: 2, episodes: episodes(rows), episodes_total: total });
    ui.report.renderReport();
    const text = dom.byId("incidents").textContent;
    if (text.includes(empty) !== saysEmpty) fail(`brush before the list (${lang}, ${rows} of ${total}): "${text}"`);
    if (!text.includes(want)) fail(`brush before the list (${lang}, ${rows} of ${total}): lacks "${want}" ("${text}")`);
  }
  state.brushRange = null;
  i18n.setLang("en");
}
