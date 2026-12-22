// Task 0261 UI: the web report numbers come from the measured paths only, and the row of a layer
// that one path named alone says that the router itself is not excluded (ADR 0010), as the
// Markdown report and the support pack do.

/** One path of a report with its tick count and availability. */
function path(iface, ticks, availability_pct) {
  return {
    iface, role: iface.startsWith("w") ? "wifi" : "ethernet", ticks, availability_pct, episodes: 0, micro_drops: 0, down_s: 0,
    longest_s: 0, gw_rtt_med: null, net_rtt_med: null, loaded_gw_rtt_med: null, loaded_net_rtt_med: null, peak_net_rtt_p95: null,
    signal_med: null, busy_med: null, retry_rate_per_min: null, stalls: 0, roams: 0, speed_med_mbps: null, hours: [],
  };
}

/** The availability tile: a configured path with no tick does not set the number. */
function checkAvailability(ui, emptyReport, fail) {
  const { dom, state, i18n } = ui;
  i18n.setLang("en");
  const cases = [
    // [case, paths, the value of the tile, words that must be in the tile, words that must not]
    // Review 0261 r2 f1: two measured paths name the weakest one; one measured path names none.
    ["a cable never plugged and Wi-Fi at 98 %", [path("eth0", 0, 0), path("wlo1", 5000, 98)], "98.00", [], ["eth0", "0.00", "weakest"]],
    ["two measured paths", [path("eth0", 5000, 99.5), path("wlo1", 5000, 98)], "98.00", ["weakest path: wlo1"], ["eth0"]],
    // Task 0295: on a tie the Wi-Fi path wins, as `availability::lowest_path` of the server.
    ["a tie at 100 %", [path("eth0", 5000, 100), path("wlo1", 5000, 100)], "100.00", ["weakest path: wlo1"], ["eth0"]],
    ["no path has a tick", [path("eth0", 0, 0), path("wlo1", 0, 0)], "–", [], ["0.00"]],
  ];
  for (const [what, ifaces, want, has, hasNot] of cases) {
    state.selectedSession = "s1";
    state.brushRange = null;
    state.report = emptyReport({ hours: 2, ifaces });
    ui.report.renderReport();
    const tile = dom.byId("report-kpis").childNodes[0];
    const value = tile?.querySelector(".val")?.textContent ?? "";
    const text = dom.byId("report-kpis").textContent;
    if (!value.startsWith(want)) fail(`report paths: ${what}: the availability tile says "${value}"; want ${want}`);
    for (const w of has) if (!(tile?.textContent ?? "").includes(w)) fail(`report paths: ${what}: the availability tile lacks "${w}" ("${tile?.textContent}")`);
    for (const w of hasNot) if ((tile?.textContent ?? "").includes(w)) fail(`report paths: ${what}: the availability tile has "${w}" ("${tile?.textContent}")`);
    if (/[{}]/.test(text)) fail(`report paths: ${what}: an unfilled placeholder in "${text}"`);
  }
}

/** A network episode of the report; `onePath`: the server value of `one_path_layer` (undefined:
 * an older server sends none). */
function episode(onePath) {
  const at = (s) => new Date(Date.now() - s * 1000).toISOString();
  return {
    iface: "wlo1", role: "wifi", start: at(600), end: at(540), duration_s: 60, state: "wan_down", onset_state: "wan_down",
    cause: "line_problem", origin: "network", band: null, speedtest_active: false, context: [],
    finding: { attribution: "network", confidence: "high", evidence: [], host_s: 0, network_s: 60 },
    network_caused: true, load_provoked: false, ...(onePath === undefined ? {} : { one_path_layer: onePath }),
  };
}

/** The incident row of a one-path layer has the router caveat in each language; others have none. */
function checkOnePathRow(ui, emptyReport, fail) {
  const { dom, state, i18n } = ui;
  const cases = [
    // [language, one_path_layer, words in the row (null: the caveat of that language must be absent)]
    ["en", true, "the router itself is not excluded"],
    ["uk", true, "самого роутера не виключено"],
    ["en", false, null],
    ["en", undefined, null],
  ];
  for (const [lang, onePath, want] of cases) {
    i18n.setLang(lang);
    state.selectedSession = "s1";
    state.brushRange = null;
    state.report = emptyReport({ hours: 2, ifaces: [path("wlo1", 5000, 99)], episodes: [episode(onePath)], network_incidents: 1 });
    ui.report.renderReport();
    const text = dom.byId("incidents").textContent;
    const what = `report one-path row (${lang}, one_path_layer ${onePath})`;
    const caveat = i18n.t("hero.one_path");
    if (want !== null && !text.includes(want)) fail(`${what}: "${text}" lacks "${want}"`);
    if (want === null && text.includes(caveat)) fail(`${what}: "${text}" has the router caveat`);
  }
  i18n.setLang("en");
}

/** Runs the checks of the report paths (task 0261 UI). */
export function checkReportPaths(ui, emptyReport, fail) {
  checkAvailability(ui, emptyReport, fail);
  checkOnePathRow(ui, emptyReport, fail);
}
