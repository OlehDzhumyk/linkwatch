// Task 0326 round 2b (ADR 0013 D4 rule 3): the incident list of the report starts with the start
// of the kept data, in English and in Ukrainian, and only when data was cut.

/** The report of a session whose data starts at `from` (the finding of the session loader). */
function keptReport(emptyReport, from) {
  const ep = { iface: "wlo1", start: "2026-03-02T00:00:00Z", end: "2026-03-02T00:10:00Z", duration_s: 600, origin: "network",
    speedtest_active: false, cause: "lan_problem", state: "lan_down", onset_state: "lan_down", context: [],
    finding: { attribution: "network", confidence: "medium", evidence: [], blinded: [] }, network_caused: true, load_provoked: false };
  const findings = from
    ? [{ code: "f_data_kept_from", args: { from, rule: "window" }, text: `The data of this report starts at ${from} (rule: window).` }]
    : [];
  return emptyReport({ hours: 1, episodes: [ep], findings });
}

/** Runs the checks of the kept-data line. */
export function checkKeptFrom(ui, emptyReport, fail) {
  const { dom, state, i18n } = ui;
  const from = "2026-03-02 00:00 UTC";
  // [language, report start, words the first line must have, or null for no line]
  const cases = [["en", from, "Incidents from " + from], ["uk", from, "Збої з " + from], ["en", null, null]];
  for (const [lang, start, want] of cases) {
    i18n.setLang(lang);
    state.selectedSession = "s1";
    state.brushRange = null;
    state.report = keptReport(emptyReport, start);
    ui.report.renderReport();
    const first = dom.byId("incidents").childNodes[0]?.textContent ?? "";
    const all = dom.byId("incidents").textContent;
    if (want && !first.includes(want)) fail(`kept data (${lang}): the first incident line is "${first}", not "${want}"`);
    if (!want && (all.includes("Incidents from") || all.includes("Збої з"))) fail(`kept data: a report with no cut shows the line ("${all}")`);
  }
  i18n.setLang("en");
}
