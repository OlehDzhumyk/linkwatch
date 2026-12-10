// Task 0470 UI (docs/design/not-measured-time.md §5): a path with a minute or more not measured
// shows "measured N% of the time" beside its availability, in the report tile and in the session
// list, and the tile hint names every part. The server decides when (`coverage_note_pct`,
// `measured_pct`); without it the page shows nothing new.

/** One measured path of a report with its coverage. */
function path(iface, availability_pct, coverage, coverage_note_pct) {
  return {
    iface, role: iface.startsWith("w") ? "wifi" : "ethernet", ticks: coverage.measured_s, availability_pct, episodes: 0, micro_drops: 0,
    down_s: 0, longest_s: 0, gw_rtt_med: null, net_rtt_med: null, loaded_gw_rtt_med: null, loaded_net_rtt_med: null,
    peak_net_rtt_p95: null, signal_med: null, busy_med: null, retry_rate_per_min: null, stalls: 0, roams: 0, speed_med_mbps: null,
    hours: [], coverage, coverage_note_pct,
  };
}

const LAB = { span_s: 100_800, measured_s: 86_400, no_link_s: 14_400, no_result_s: 0, observer_s: 0, no_data_s: 0 };
const FULL = { span_s: 3600, measured_s: 3600, no_link_s: 0, no_result_s: 0, observer_s: 0, no_data_s: 0 };

/** The availability tile: the sub-line and the hint. */
function checkTile(ui, emptyReport, fail) {
  const { dom, state, i18n } = ui;
  const cases = [
    // [case, language, path, words of the tile (null: no coverage words), words of the hint]
    ["lab case, EN", "en", path("eth0", 99.999, LAB, 85), "measured 85% of the time", "No link or address 4 h 0 min"],
    ["lab case, UK", "uk", path("eth0", 99.999, LAB, 85), "виміряно 85% часу", "Немає з'єднання або адреси 4 год 0 хв"],
    ["fully measured", "en", path("eth0", 99.9, FULL, null), null, null],
    ["older server without coverage", "en", { ...path("eth0", 99.9, FULL, null), coverage_note_pct: undefined }, null, null],
  ];
  for (const [what, lang, iface, want, hint] of cases) {
    i18n.setLang(lang);
    state.selectedSession = "s1";
    state.brushRange = null;
    state.report = emptyReport({ hours: 28, ifaces: [iface] });
    ui.report.renderReport();
    const tile = dom.byId("report-kpis").childNodes[0];
    const text = tile?.textContent ?? "";
    const title = tile?.title ?? "";
    const words = [i18n.t("cov.of_time", { pct: 85 }), "measured", "виміряно"];
    if (want !== null && !text.includes(want)) fail(`report coverage: ${what}: the tile "${text}" lacks "${want}"`);
    if (want === null && words.some((w) => text.includes(w))) fail(`report coverage: ${what}: the tile "${text}" has coverage words`);
    if (hint !== null && !title.includes(hint)) fail(`report coverage: ${what}: the hint "${title}" lacks "${hint}"`);
    if (hint === null && title.includes(i18n.t("cov.tip"))) fail(`report coverage: ${what}: the hint "${title}" has the coverage tip`);
    if (/[{}]/.test(text + title)) fail(`report coverage: ${what}: an unfilled placeholder in "${text}" / "${title}"`);
  }
  i18n.setLang("en");
}

/** A finished session of the list. */
function session(id, measured_pct) {
  return {
    id, current: false, started: new Date(Date.now() - 7_200_000).toISOString(), last_seen: null, host: "h", version: "1",
    point: null, label: id, note: null, duration_s: 7200, availability_pct: 99.5, verdict: null, drops_per_h: null, summary: null,
    ...(measured_pct === undefined ? {} : { measured_pct }),
  };
}

/** The session list shows the measured share only for a session the server marked. */
function checkSessionList(ui, fail) {
  const { dom, state, i18n } = ui;
  i18n.setLang("en");
  state.status = null;
  state.sessions = [session("half", 50), session("full", undefined)];
  ui.sessions.renderSessionList();
  const text = dom.byId("session-list").textContent;
  if (!text.includes("measured 50% of the time")) fail(`session list coverage: "${text}" lacks "measured 50% of the time"`);
  if ((text.match(/of the time/g) ?? []).length !== 1) fail(`session list coverage: only the marked session shows its share: "${text}"`);
  state.sessions = [];
}

/** Runs the coverage checks of the report and the session list (task 0470 UI). */
export function checkReportCoverage(ui, emptyReport, fail) {
  checkTile(ui, emptyReport, fail);
  checkSessionList(ui, fail);
}
