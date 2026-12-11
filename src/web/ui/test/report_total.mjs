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
