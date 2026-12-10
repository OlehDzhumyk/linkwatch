// Task 0461 UI: the live canary health mark (`StatusResponse.canary`, `AlertEntry.canary`) in the
// Now view and in the alert list, in English and in Ukrainian. The server decides the mark; the UI
// only says it. No mark (an older server, or the start check has not ended) shows no line: never
// "healthy".

/** The Now view line of the mark for each status. */
function checkNowLine(ui, liveStatus, fail) {
  const { dom, state, i18n } = ui;
  const absent = {};
  const cases = [
    // [language, mark (absent: no field), words that must be in the line (none: no line), words that must not be in it]
    ["en", { healthy: false, reason: "host_stalled" }, ["Canary not healthy", "ran late or long", "doubt"], ["blame"]],
    ["uk", { healthy: false, reason: "host_stalled" }, ["не в нормі", "запізнився", "сумнівом"], ["звинувач"]],
    ["en", { healthy: false, reason: "host_alert" }, ["Canary not healthy", "host alert"], []],
    ["en", { healthy: false, reason: "readiness_no_go" }, ["Canary not healthy", "NO-GO"], []],
    ["en", { healthy: false, reason: "from_a_newer_version" }, ["Canary not healthy", "from_a_newer_version"], []],
    ["en", { healthy: true }, ["Canary healthy"], ["not healthy"]],
    ["uk", { healthy: true }, ["Канарка в нормі"], ["не в нормі"]],
    ["en", absent, null, []],
    ["en", null, null, []],
  ];
  for (const [lang, canary, has, hasNot] of cases) {
    i18n.setLang(lang);
    const status = liveStatus({ verdict: "wifi_problem" });
    if (canary === absent) delete status.canary;
    else status.canary = canary;
    state.status = status;
    state.liveReport = null;
    state.lastUpdateMs = Date.now();
    state.selectedSession = "s1"; // no event reload from the server
    ui.now.renderHero();
    const box = dom.byId("hero-canary");
    const what = `live canary (${lang}, ${canary === absent ? "absent" : JSON.stringify(canary)})`;
    if (!box) {
      fail(`${what}: the Now view has no canary line element`);
      continue;
    }
    if (has === null) {
      if (!box.hidden || box.textContent) fail(`${what}: a line is shown ("${box.textContent}")`);
      continue;
    }
    const text = box.textContent;
    if (box.hidden) fail(`${what}: the line is hidden`);
    for (const w of has) if (!text.includes(w)) fail(`${what}: "${text}" lacks "${w}"`);
    for (const w of hasNot) if (text.includes(w)) fail(`${what}: "${text}" has "${w}"`);
    if (/[{}]/.test(text)) fail(`${what}: an unfilled placeholder in "${text}"`);
    const warn = /\bwarn\b/.test(box.className);
    if (warn !== (canary.healthy === false)) fail(`${what}: the tone is "${box.className}"`);
  }
  i18n.setLang("en");
}

/** The alert list row of an outage alert with its mark: a mark that is not healthy is never in
 * the bad (network) tone and says the mark; no mark adds no words. */
async function checkAlertRow(ui, fail) {
  const { dom, state, i18n } = ui;
  const events = await ui.dist("events");
  const words = (title) => ({ title, body: title + " body" });
  const cases = [
    // [language, mark, words in the row, words not in the row, tone]
    ["en", { healthy: false, reason: "host_alert" }, ["Canary not healthy", "host alert"], [], "warn"],
    ["uk", { healthy: false, reason: "host_alert" }, ["не в нормі", "сповіщення про стан пристрою"], [], "warn"],
    ["en", { healthy: true }, ["Canary healthy"], ["not healthy"], "bad"],
    ["en", null, [], ["Canary", "canary"], "bad"],
  ];
  for (const [lang, canary, has, hasNot, tone] of cases) {
    i18n.setLang(lang);
    const alert = { at: new Date().toISOString(), kind: "network", verdict: "wifi_problem", en: words("EN alert"), uk: words("UK alert"), canary };
    state.events = [];
    state.alerts = [alert];
    state.evFilter = "important";
    events.renderEvents();
    const row = dom.byId("events").childNodes[0];
    const text = row?.textContent ?? "";
    const what = `alert row (${lang}, ${JSON.stringify(canary)})`;
    for (const w of has) if (!text.includes(w)) fail(`${what}: "${text}" lacks "${w}"`);
    for (const w of hasNot) if (text.includes(w)) fail(`${what}: "${text}" has "${w}"`);
    if (!new RegExp("\\b" + tone + "\\b").test(row?.className ?? "")) fail(`${what}: the tone is "${row?.className}"; want ${tone}`);
  }
  state.alerts = [];
  i18n.setLang("en");
}

/** Review 0435 r2 f8: the UK line of a polluted session says "в цьому сеансі" once. */
function checkUkPolluted(ui, emptyReport, fail) {
  const { dom, state, i18n } = ui;
  i18n.setLang("uk");
  state.selectedSession = "s1";
  state.brushRange = null;
  state.report = emptyReport({ hours: 1, canary: { state: "not_healthy", reason: "observer_polluted" } });
  ui.report.renderReport();
  const text = dom.byId("report-canary").textContent;
  const n = text.split("в цьому сеансі").length - 1;
  if (n > 1) fail(`canary mark (uk, observer_polluted): "в цьому сеансі" ${n} times in "${text}"`);
  i18n.setLang("en");
}

/** Runs the checks of the live canary mark. */
export async function checkCanaryLive(ui, liveStatus, emptyReport, fail) {
  checkNowLine(ui, liveStatus, fail);
  await checkAlertRow(ui, fail);
  checkUkPolluted(ui, emptyReport, fail);
}
