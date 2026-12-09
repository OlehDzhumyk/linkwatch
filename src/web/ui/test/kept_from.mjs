// Task 0326 round 2b (ADR 0013 D4 rules 1 and 3), review r1 f5: the incident list of the report
// starts with the start of the kept data, and a cut outage shows "before <time>" and a
// lower-bound duration, in English and in Ukrainian; nothing of it when no data was cut.

const KEPT = "2026-03-02T00:00:00Z";

/** A report with one outage; `cut`: the data starts at KEPT and the outage is cut there. */
function keptReport(emptyReport, cut) {
  const blinded = cut ? [{ element: "timing", by: "monitor_gap", msg: { code: "b_data_kept_from", args: { from: "x" }, text: "x" } }] : [];
  const ep = { iface: "wlo1", start: KEPT, end: "2026-03-02T00:10:00Z", duration_s: 600, origin: "network",
    speedtest_active: false, cause: "lan_problem", state: "lan_down", onset_state: "lan_down", context: [],
    finding: { attribution: "network", confidence: "medium", evidence: [], blinded }, network_caused: true, load_provoked: false };
  return emptyReport({ hours: 1, episodes: [ep], ...(cut ? { kept_from: KEPT } : {}) });
}

/** Runs the checks of the kept-data line and of the cut row. */
export function checkKeptFrom(ui, emptyReport, fail) {
  const { dom, state, i18n } = ui;
  // [language, cut, words of the first line, words of the outage row]; `@` is the kept start.
  const cases = [
    ["en", true, "Incidents from @", "before @"],
    ["uk", true, "Збої з @", "до @"],
    ["en", false, null, null],
  ];
  for (const [lang, cut, lineT, rowT] of cases) {
    i18n.setLang(lang);
    const at = ui.format.fmtTime(KEPT);
    const [line, row] = [lineT?.replace("@", at), rowT?.replace("@", at)];
    state.selectedSession = "s1";
    state.brushRange = null;
    state.report = keptReport(emptyReport, cut);
    ui.report.renderReport();
    const items = dom.byId("incidents").childNodes.map((n) => n.textContent);
    const all = items.join(" | ");
    if (line && !items[0].includes(line)) fail(`kept data (${lang}): the first incident line is "${items[0]}", not "${line}"`);
    if (row && !(items[1] ?? "").includes(row)) fail(`kept data (${lang}): the cut row "${items[1]}" lacks "${row}"`);
    if (cut && !(items[1] ?? "").includes("≥")) fail(`kept data (${lang}): the cut row "${items[1]}" has no lower-bound duration`);
    if (!cut && (items.length !== 1 || all.includes("≥") || all.includes("before"))) fail(`kept data: a report with no cut shows a cut mark ("${all}")`);
  }
  i18n.setLang("en");
}
