// docs/FAILURE-SCENARIOS.md rows F5-F7 (task 0152 batch 3): the web UI when the live feed stops,
// when an API request fails, and when the language changes. Each function name starts with
// `fs_f<nn>_`: tools/check-scenarios.py links the row to it.

const tick = () => new Promise((r) => setTimeout(r, 0));

/** F5: the live feed stops. The header says "reconnecting", the page connects again after 1, 2,
 * 4 ... s (at most 30 s; an open feed starts again at 1 s), and data older than 60 s shows the
 * stale badge. */
export function fs_f05_live_feed_stall_reconnects_with_backoff_and_shows_stale(ui, liveStatus, fail) {
  const { dom, state, i18n, live } = ui;
  i18n.setLang("en");
  const feeds = [];
  globalThis.EventSource = class {
    static CLOSED = 2;
    constructor() { this.readyState = 0; feeds.push(this); }
    addEventListener() {}
    close() { this.readyState = 2; }
  };
  const realSetTimeout = globalThis.setTimeout;
  const delays = [];
  globalThis.setTimeout = (fn, ms, ...rest) => {
    if (fn === live.connect) {
      delays.push(ms);
      return 0;
    }
    return realSetTimeout(fn, ms, ...rest);
  };
  try {
    state.status = liveStatus();
    state.lastUpdateMs = Date.now();
    live.connect();
    feeds.at(-1).onopen();
    if (dom.byId("conn-txt").textContent !== i18n.t("conn.live")) fail(`F5: an open feed says "${dom.byId("conn-txt").textContent}"`);
    for (let i = 0; i < 7; i++) {
      const feed = feeds.at(-1);
      feed.readyState = 2;
      feed.onerror();
      if (i === 0) {
        const txt = dom.byId("conn-txt").textContent;
        if (txt !== i18n.t("conn.reconnecting")) fail(`F5: a closed feed says "${txt}"; want "${i18n.t("conn.reconnecting")}"`);
        if (!/\bdown\b/.test(dom.byId("conn").className)) fail(`F5: the connection dot is "${dom.byId("conn").className}" after the feed closed`);
      }
      live.connect(); // the retry timer fires
    }
    const want = [1000, 2000, 4000, 8000, 16000, 30000, 30000];
    if (delays.join(",") !== want.join(",")) fail(`F5: the reconnect delays are ${delays.join(", ")} ms; want ${want.join(", ")}`);
    feeds.at(-1).onopen();
    feeds.at(-1).readyState = 2;
    feeds.at(-1).onerror();
    if (delays.at(-1) !== 1000) fail(`F5: after a feed opened again the next delay is ${delays.at(-1)} ms; want 1000`);
  } finally {
    globalThis.setTimeout = realSetTimeout;
  }
  // [age of the newest data in s, badge shown]
  for (const [ageS, stale] of [[30, false], [61, true]]) {
    state.lastUpdateMs = Date.now() - ageS * 1000;
    live.updateStaleState();
    if (dom.byId("now-stale").hidden === stale) fail(`F5: data ${ageS} s old: the stale badge is ${stale ? "hidden" : "shown"}`);
    const txt = dom.byId("conn-txt").textContent;
    if ((txt === i18n.t("conn.stale")) !== stale) fail(`F5: data ${ageS} s old: the header says "${txt}"`);
  }
  state.lastUpdateMs = Date.now();
  live.updateStaleState();
}

/** F6: a failed report request (500, 429) shows an error with a retry button, never "Analysing"
 * for ever; the retry loads the report. A failed minutes request (the history of the timeline)
 * shows its error with a retry button. A 401 opens the sign-in page: `signin.mjs` (task 0440). */
export async function fs_f06_api_errors_show_an_error_with_retry(ui, emptyReport, fail) {
  const { dom, state, i18n } = ui;
  i18n.setLang("en");
  const answer = (status, body = null) => {
    globalThis.fetch = async () => ({ ok: status === 200, status, json: async () => body });
  };
  for (const status of [500, 429]) {
    state.selectedSession = "s1";
    state.report = null;
    ui.report.renderReport();
    answer(status);
    await ui.report.loadReport();
    const kpis = dom.byId("report-kpis");
    const text = kpis.textContent;
    if (!text.includes(i18n.t("err.report"))) fail(`F6: a ${status} on the report shows "${text}"; want the error`);
    if (text.includes(i18n.t("report.analyzing"))) fail(`F6: a ${status} on the report stays on "${i18n.t("report.analyzing")}"`);
    const retry = kpis.querySelector("button");
    if (!retry || retry.textContent !== i18n.t("err.retry")) {
      fail(`F6: a ${status} on the report has no retry button`);
      continue;
    }
    answer(200, emptyReport({ hours: 1 }));
    for (const fn of retry.listeners.click ?? []) fn();
    await tick();
    await tick();
    if (state.report === null || dom.byId("report-kpis").textContent.includes(i18n.t("err.report"))) fail(`F6: the retry after a ${status} did not load the report`);
  }
  const timeline = await ui.dist("timeline");
  state.minutes = {};
  answer(500);
  await timeline.loadMinutes();
  const tl = dom.byId("timelines");
  if (!tl.textContent.includes(i18n.t("tl.load_err")) || !tl.querySelector("button")) fail(`F6: a 500 on the minutes shows "${tl.textContent}"; want the error and a retry button`);
}

/** F7: a language change renders the open views again in place, in the new language: the chosen
 * session, the event filter and an open section stay. The 390 px layout needs a browser; this
 * test has no layout. */
export async function fs_f07_language_switch_renders_in_place(ui, liveStatus, emptyReport, fail) {
  const { dom, state, i18n } = ui;
  const events = await ui.dist("events");
  const words = (title) => ({ title, body: title });
  const alert = { at: new Date().toISOString(), kind: "network", verdict: "wifi_problem", en: words("EN alert"), uk: words("UK alert"), canary: null };
  const render = () => {
    ui.now.renderHero();
    ui.report.renderReport();
    events.renderEvents();
    ui.live.updateStaleState();
  };
  i18n.setLang("en");
  state.status = liveStatus({ verdict: "wifi_problem" });
  state.lastUpdateMs = Date.now();
  state.live = true;
  state.selectedSession = "s1";
  state.evFilter = "outages";
  state.report = emptyReport({ hours: 1, verdict: "wifi_problem", verdict_code: "wifi_problem", verdict_summary: "x", canary: { state: "healthy" } });
  state.events = [];
  state.alerts = [alert];
  dom.byId("findings-disc").open = true;
  render();
  i18n.setLang("uk");
  render();
  const checks = [
    ["hero title", dom.byId("hero-title").textContent, i18n.t("verdict.wifi_problem")],
    ["connection", dom.byId("conn-txt").textContent, i18n.t("conn.live")],
    ["canary line of the report", dom.byId("report-canary").textContent, i18n.t("report.canary.healthy")],
  ];
  for (const [what, got, want] of checks) if (got !== want) fail(`F7: after the switch to UK the ${what} is "${got}"; want "${want}"`);
  if (!dom.byId("events").textContent.includes("UK alert")) fail(`F7: after the switch to UK the event list is "${dom.byId("events").textContent}"`);
  if (state.selectedSession !== "s1" || state.evFilter !== "outages") fail(`F7: the switch changed the session or the filter (${state.selectedSession}, ${state.evFilter})`);
  if (!dom.byId("findings-disc").open) fail("F7: the switch closed an open section");
  i18n.setLang("en");
  state.alerts = [];
}

/** Runs the checks of rows F5-F7. */
export async function runScenarioF(ui, liveStatus, emptyReport, fail) {
  fs_f05_live_feed_stall_reconnects_with_backoff_and_shows_stale(ui, liveStatus, fail);
  await fs_f06_api_errors_show_an_error_with_retry(ui, emptyReport, fail);
  await fs_f07_language_switch_renders_in_place(ui, liveStatus, emptyReport, fail);
}
