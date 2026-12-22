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

/** Tasks 0545 f2 and 0550: [case, link, the `guest` flag of the status (`undefined`: an old status
 * without it), words per language, a form it must not have]. A guest copy shows "hidden" because the
 * flag says so, not because of the value 0.0.0.0; the owner copy keeps its address. */
const CARD_CASES = [
  ["guest card", link(GUEST, GUEST), true, { en: ["hidden"], uk: ["приховано"] }, /0\.0\.0\.0/],
  ["guest card, an address that is not the marker", link(OWNER_IP, OWNER_GW), true, { en: ["hidden"], uk: ["приховано"] }, /192\.0\.2/],
  // Task 0628: a link that nobody read has no address row; "none" would say that it has no address.
  ["unread link", null, false, { en: [], uk: [] }, /Address|Адреса|none|undefined|null/],
  ["owner card", link(OWNER_IP, OWNER_GW), false, { en: [OWNER_IP + "/24"], uk: [OWNER_IP + "/24"] }, /hidden|приховано/],
  ["old status without the flag", link(OWNER_IP, OWNER_GW), undefined, { en: [OWNER_IP + "/24"], uk: [OWNER_IP + "/24"] }, /hidden|приховано/],
];
const LINK_CASES = [
  ["guest link event", link(GUEST, GUEST), true, { en: ["address hidden", "gateway hidden"], uk: ["адресу приховано", "шлюз приховано"] }, /0\.0\.0\.0/],
  ["guest link event, an address that is not the marker", link(OWNER_IP, OWNER_GW), true, { en: ["address hidden", "gateway hidden"], uk: ["адресу приховано", "шлюз приховано"] }, /192\.0\.2/],
  ["owner link event", link(OWNER_IP, OWNER_GW), false, { en: [OWNER_IP, OWNER_GW], uk: [OWNER_IP, OWNER_GW] }, /hidden|приховано/],
];
/** The gateway of the Wi-Fi link card (`wifi.ts`) and of the router hop (`topology.ts`). No
 * gateway: no row, no "hidden". */
const GATEWAY_CASES = [
  ["guest gateway", link(GUEST, GUEST), true, { en: ["hidden"], uk: ["приховано"] }, /0\.0\.0\.0/],
  ["guest gateway, an address that is not the marker", link(OWNER_IP, OWNER_GW), true, { en: ["hidden"], uk: ["приховано"] }, /192\.0\.2\.1/],
  ["owner gateway", link(OWNER_IP, OWNER_GW), false, { en: [OWNER_GW], uk: [OWNER_GW] }, /hidden|приховано/],
  ["old status without the flag", link(OWNER_IP, OWNER_GW), undefined, { en: [OWNER_GW], uk: [OWNER_GW] }, /hidden|приховано/],
  ["no gateway", link(OWNER_IP, undefined), false, { en: [], uk: [] }, /hidden|приховано|undefined/],
  ["unread link", null, false, { en: [], uk: [] }, /hidden|приховано|undefined|null/],
  ["no gateway, guest", link(GUEST, undefined), true, { en: [], uk: [] }, /0\.0\.0\.0|undefined/],
];

/** A status with one Wi-Fi path whose last sample has the link `l`; `guest` is the flag of the status. */
function statusWith(liveStatus, l, guest) {
  const last = { iface: "wlo1", role: "wifi", state: "ok", link: l, net: { ok: 1, of: 1 }, gw: { ok: true, rtt_ms: 3 } };
  const iface = {
    name: "wlo1", role: "wifi", state: "ok", state_since: new Date().toISOString(), last, wifi: null, channel_load: null,
    minutes_count: 0, ticks: 0, gw_fail: 0, net_fail: 0, down_s: 0, open_run: null,
  };
  const status = liveStatus({ ifaces: { wlo1: iface } });
  if (guest !== undefined) status.guest = guest;
  return status;
}

/** The folded details of a path card show the address of its last sample. */
function cardText(ui, liveStatus, l, guest) {
  ui.state.status = statusWith(liveStatus, l, guest);
  ui.cards.renderCards();
  return ui.dom.byId("ifaces").textContent;
}

/** A link event from no address to `l`. The flag is the one of the status. */
function linkEventText(ui, events, liveStatus, l, guest) {
  const { dom, state } = ui;
  state.status = statusWith(liveStatus, l, guest);
  state.events = [event("link_change", { iface: "wlo1", from: link(undefined, undefined), to: l })];
  state.alerts = [];
  state.evFilter = "all";
  events.renderEvents();
  return dom.byId("events").textContent;
}

/** The gateway rows: the Wi-Fi link card and the router hop of the path strip. */
function gatewayText(ui, wifi, topology, liveStatus, l, guest) {
  ui.state.status = statusWith(liveStatus, l, guest);
  wifi.renderWifiLink();
  topology.renderTopology();
  return [ui.dom.byId("wifi-link").textContent, ui.dom.byId("topo").textContent];
}

/** Runs the checks of the hidden address of a card and a link event, and of the gateway, EN and UK. */
async function checkHiddenAddress(ui, events, liveStatus, fail) {
  const [wifi, topology] = [await ui.dist("wifi"), await ui.dist("topology")];
  const gateway = (l, g) => gatewayText(ui, wifi, topology, liveStatus, l, g);
  const tables = [
    [CARD_CASES, (l, g) => [cardText(ui, liveStatus, l, g)]],
    [LINK_CASES, (l, g) => [linkEventText(ui, events, liveStatus, l, g)]],
    [GATEWAY_CASES, gateway],
  ];
  for (const lang of ["en", "uk"]) {
    ui.i18n.setLang(lang);
    for (const [cases, texts] of tables) {
      for (const [what, l, guest, words, bad] of cases) {
        for (const shown of texts(l, guest)) { // each surface alone must show the words
          for (const w of words[lang]) if (!shown.includes(w)) fail(`${what} (${lang}): "${shown}" lacks "${w}"`);
          if (bad.test(shown)) fail(`${what} (${lang}): "${shown}" has ${bad}`);
        }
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
  await checkHiddenAddress(ui, events, liveStatus, fail);
}
