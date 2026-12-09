// Task 0435: the canary health mark of the report, in English and in Ukrainian. A mark that is not
// healthy says "not healthy" with its reason and does not blame the network; healthy and unknown
// say so; a reason code of a newer version shows as its code.

/** Runs the checks of the canary mark line of the report. */
export function checkCanaryMark(ui, emptyReport, fail) {
  const { dom, state, i18n } = ui;
  const cases = [
    // [language, mark, words that must be in the line, words that must not be in it]
    ["en", { state: "healthy" }, ["Canary healthy"], ["not healthy", "unknown"]],
    ["en", { state: "unknown" }, ["Canary health unknown"], ["not healthy"]],
    ["en", { state: "not_healthy", reason: "host_alert" }, ["Canary not healthy", "a host alert was near", "doubt"], ["blame"]],
    ["en", { state: "not_healthy", reason: "readiness_no_go" }, ["Canary not healthy", "NO-GO"], []],
    ["en", { state: "not_healthy", reason: "observer_polluted" }, ["Canary not healthy", "polluted"], []],
    ["en", { state: "not_healthy", reason: "from_a_newer_version" }, ["Canary not healthy", "from_a_newer_version"], []],
    ["uk", { state: "healthy" }, ["Канарка в нормі"], ["не в нормі"]],
    ["uk", { state: "unknown" }, ["Стан канарки невідомий"], ["не в нормі"]],
    ["uk", { state: "not_healthy", reason: "host_alert" }, ["не в нормі", "сповіщення про стан пристрою", "сумнівом"], ["звинувач"]],
    ["uk", { state: "not_healthy", reason: "host_stalled" }, ["не в нормі", "запізнився"], []],
  ];
  for (const [lang, canary, has, hasNot] of cases) {
    i18n.setLang(lang);
    state.selectedSession = "s1";
    state.brushRange = null;
    state.report = emptyReport({ hours: 1, canary });
    ui.report.renderReport();
    const box = dom.byId("report-canary");
    const text = box.textContent;
    const what = `canary mark (${lang}, ${canary.state}/${canary.reason ?? "-"})`;
    if (box.hidden) fail(`${what}: the line is hidden`);
    for (const w of has) if (!text.includes(w)) fail(`${what}: "${text}" lacks "${w}"`);
    for (const w of hasNot) if (text.includes(w)) fail(`${what}: "${text}" has "${w}"`);
    if (/[{}]/.test(text)) fail(`${what}: an unfilled placeholder in "${text}"`);
    const warn = box.className.includes("warn");
    if (warn !== (canary.state === "not_healthy")) fail(`${what}: the tone is "${box.className}"`);
  }
  // A polluted session with a network headline (the headline does not yield to the mark): the
  // line next to it must not say that the network is not blamed. It says to doubt the answer.
  for (const lang of ["en", "uk"]) {
    i18n.setLang(lang);
    state.report = emptyReport({
      hours: 1, verdict: "wifi_problem", verdict_code: "wifi_problem", verdict_summary: "Wi-Fi problem",
      observer_trust: { level: "polluted", reasons: [] }, canary: { state: "not_healthy", reason: "observer_polluted" },
    });
    ui.report.renderReport();
    const text = dom.byId("report-canary").textContent;
    const forbidden = lang === "en" ? /does not blame|not blame|no blame/i : /не звинувачує|не винна/i;
    if (forbidden.test(text)) fail(`canary mark (${lang}, polluted session): "${text}" says the network is not blamed`);
    const doubt = lang === "en" ? "with doubt" : "з сумнівом";
    if (!text.includes(doubt)) fail(`canary mark (${lang}, polluted session): "${text}" lacks "${doubt}"`);
  }
  i18n.setLang("en");
  // No report yet: no mark.
  state.report = null;
  ui.report.renderReport();
  if (!dom.byId("report-canary").hidden) fail("canary mark: shown before the report is there");
  i18n.setLang("en");
}
