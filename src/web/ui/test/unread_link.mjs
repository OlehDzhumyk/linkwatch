// Task 0628: a link that nobody read (`null`) is not "no link", and its failed probes put no fault on
// the router, the provider or the internet. Run by `views.mjs`.

const LINK = { present: true, up: true, carrier: true };
const ok = { ok: true, rtt_ms: 3 };
const lost = { ok: false, err: "timeout" };

/** A status with one Wi-Fi path; the last tick has the link `link` and the probes of `answers`. */
function statusWith(liveStatus, link, answers) {
  const state = answers ? "ok" : link ? "wan_down" : "unknown";
  const p = answers ? ok : lost;
  const last = { iface: "wlo1", role: "wifi", state, link, gw: p, isp: p, net: { ok: answers ? 3 : 0, of: 3 } };
  const iface = {
    name: "wlo1", role: "wifi", state, state_since: new Date().toISOString(), last, wifi: null, channel_load: null,
    minutes_count: 0, ticks: 0, gw_fail: 0, net_fail: 0, down_s: 0, open_run: null,
  };
  const check = { level: "go", at: new Date().toISOString(), items: [], lines: [] };
  const first_run = { phase: "done", check, baseline_at: "2026-01-01T10:15:00Z", baseline_ready: true, can_recheck: true };
  return liveStatus({ ifaces: { wlo1: iface }, first_run });
}

/** The tones of the provider and internet boxes in the path strip of Details. */
async function checkHops(ui, liveStatus, fail) {
  const topology = await ui.dist("topology");
  const rows = [
    ["read, answers", LINK, true, "ok"],
    ["read, no answer", LINK, false, "bad"],
    ["unread, answers", null, true, "ok"],
    ["unread, no answer", null, false, "neutral"],
  ];
  for (const [what, link, answers, want] of rows) {
    ui.state.status = statusWith(liveStatus, link, answers);
    topology.renderTopology();
    const boxes = ui.dom.byId("topo").all().filter((e) => /(^| )hop-box /.test(e.className));
    const tones = boxes.slice(-2).map((e) => e.className.replace("hop-box ", ""));
    if (tones.length !== 2 || tones.some((tone) => tone !== want)) fail(`path strip (${what}): ${tones.join(", ")}, not ${want}`);
  }
}

/** The start check card: only a read link without carrier is "not connected". */
function checkNotConnected(ui, liveStatus, emptyReport, fail) {
  const rows = [["no carrier", { ...LINK, carrier: false }, true], ["unread", null, false]];
  for (const [what, link, want] of rows) {
    ui.state.status = statusWith(liveStatus, link, false);
    ui.state.liveReport = emptyReport();
    ui.now.renderHero();
    const text = ui.dom.byId("first-run").textContent;
    const said = ui.i18n.t("first_run.not_connected_wifi", { path: "Wi-Fi (wlo1)" });
    if (text.includes(said) !== want) fail(`start check card (${what}): "${text}"`);
  }
}

export async function checkUnreadLink(ui, liveStatus, emptyReport, fail) {
  ui.i18n.setLang("en");
  await checkHops(ui, liveStatus, fail);
  checkNotConnected(ui, liveStatus, emptyReport, fail);
  ui.state.status = null;
  ui.state.liveReport = null;
}
