// Task 0491: a guest gets a `security` event without its detail and a `note` event without its
// text. The event line must not end in ": " and must not be blank.

// A cycle with views.mjs: `liveStatus` is a function declaration, bound before any check runs.
import { liveStatus } from "./views.mjs";

function event(kind, over) {
  return { v: 1, run: "r1", seq: 1, ts: new Date().toISOString(), type: "event", kind, ...over };
}

/** [case, event, words the line has, a form it must not have]. */
const CASES = [
  ["security, guest copy", event("security", { detector: "evil_twin", severity: "medium", iface: "wlo1", detail: "" }), ["evil_twin", "wlo1"], /wlo1\s*:/],
  ["security, owner copy", event("security", { detector: "evil_twin", severity: "medium", detail: "unknown BSSID" }), ["evil_twin]: unknown BSSID"], /:\s*:/],
  ["note, guest copy", event("note", { text: "" }), ["(hidden)"], /undefined/],
];

/** A link with an address (documentation range); `0.0.0.0` is the value of a guest copy. */
function link(ipv4, gateway) {
  return { present: true, up: true, carrier: true, ipv4, prefix_len: 24, gateway };
}

const OWNER_IP = "192.0.2.10";
const OWNER_GW = "192.0.2.1";
const GUEST = "0.0.0.0";

/** Review 0545 f2: [case, link, words per language, a form it must not have]. A guest copy shows
 * "hidden", never the marker 0.0.0.0; the owner copy keeps its address. */
const CARD_CASES = [
  ["guest card", link(GUEST, GUEST), { en: ["hidden"], uk: ["приховано"] }, /0\.0\.0\.0/],
  ["owner card", link(OWNER_IP, OWNER_GW), { en: [OWNER_IP + "/24"], uk: [OWNER_IP + "/24"] }, /hidden|приховано/],
];
const LINK_CASES = [
  ["guest link event", link(GUEST, GUEST), { en: ["address hidden", "gateway hidden"], uk: ["адресу приховано", "шлюз приховано"] }, /0\.0\.0\.0/],
  ["owner link event", link(OWNER_IP, OWNER_GW), { en: [OWNER_IP, OWNER_GW], uk: [OWNER_IP, OWNER_GW] }, /hidden|приховано/],
];

/** The folded details of a path card show the address of its last sample. */
function cardText(ui, liveStatus, l) {
  const { dom, state, cards } = ui;
  const last = { iface: "wlo1", role: "wifi", link: l, net: { ok: 1, of: 1 } };
  const iface = {
    name: "wlo1", role: "wifi", state: "ok", state_since: new Date().toISOString(), last, wifi: null, channel_load: null,
    minutes_count: 0, ticks: 0, gw_fail: 0, net_fail: 0, down_s: 0, open_run: null,
  };
  state.status = liveStatus({ ifaces: { wlo1: iface } });
  cards.renderCards();
  return dom.byId("ifaces").textContent;
}

/** A link event from no address to `l`. */
function linkEventText(ui, events, l) {
  const { dom, state } = ui;
  state.events = [event("link_change", { iface: "wlo1", from: link(undefined, undefined), to: l })];
  state.alerts = [];
  state.evFilter = "all";
  events.renderEvents();
  return dom.byId("events").textContent;
}

/** Runs the checks of the hidden address of a card and a link event, EN and UK. */
function checkHiddenAddress(ui, events, liveStatus, fail) {
  for (const lang of ["en", "uk"]) {
    ui.i18n.setLang(lang);
    for (const [cases, text] of [[CARD_CASES, (l) => cardText(ui, liveStatus, l)], [LINK_CASES, (l) => linkEventText(ui, events, l)]]) {
      for (const [what, l, words, bad] of cases) {
        const shown = text(l);
        for (const w of words[lang]) if (!shown.includes(w)) fail(`${what} (${lang}): "${shown}" lacks "${w}"`);
        if (bad.test(shown)) fail(`${what} (${lang}): "${shown}" has ${bad}`);
      }
    }
  }
  ui.i18n.setLang("en");
  ui.state.status = null;
}

/** Runs the checks of the guest copies of the event lines. */
export async function checkGuestRows(ui, fail) {
  const { dom, state, i18n } = ui;
  const events = await ui.dist("events");
  i18n.setLang("en");
  for (const [what, env, words, bad] of CASES) {
    state.events = [env];
    state.alerts = [];
    state.evFilter = "all";
    events.renderEvents();
    const text = dom.byId("events").textContent;
    for (const w of words) if (!text.includes(w)) fail(`event line (${what}): "${text}" lacks "${w}"`);
    if (bad.test(text)) fail(`event line (${what}): "${text}" has ${bad}`);
  }
  state.events = [];
  checkHiddenAddress(ui, events, liveStatus, fail);
}
