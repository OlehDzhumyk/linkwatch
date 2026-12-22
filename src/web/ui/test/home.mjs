// Task 0572: home mode in the UI (docs/design/home-mode.md §3, §6, §8 item 8). The fake service below
// keeps the home network, so a check reads what a person sees and what the page sends.
//
// State table (written before the code). State: that of this request (`GET /api/home`). Choice: "full
// access for everyone" is on. The menu entry "Home mode" opens the same card as the badge.
//
// | State | Choice | host | full key | view key | no key |
// |---|---|---|---|---|---|
// | off | off | no badge. Now: the offer, if there is one and the person did not say "No". Card: "Turn on", or the reason of each network and no button | no badge, no offer. Card: only the measuring computer turns it on; "Devices" | no badge, no menu entry | cannot be (E1) |
// | off | on | cannot be: "off" ends the choice | as host | as host | cannot be |
// | home | off | "Home". Card: names, day, "Turn off", "Devices", the choice ("Only devices that you let in" is selected) | "Home". Card: "Turn off", "Devices"; no choice | "Home". Card without details and buttons | cannot be (E1) |
// | home | on | "Home · open to all". As above with "Full access for everyone" selected and its own "Turn off" | "Home · open to all". Both "Turn off", "Devices" | "Home · open to all". Card: who gets in, no button | "Home · open to all". Both "Turn off", the text that this browser then can need a sign-in; no "Devices" |
// | away | off | "Not home". Card: paused; "Turn off", "Devices"; "Add this Wi-Fi" for a new name of the home router | "Not home". Card: this device is not in the home network; "Turn off", "Devices" | "Not home", no button | cannot be (E2) |
// | away | on | "Home · open to all", with "Not home" beside it. Card: also that nobody gets in without a sign-in now; the choice, its "Turn off" | the same badge; "Turn off" of the choice | the same badge, no button | cannot be (E2) |
// | router_changed | off | "Router changed". Now and card: "Yes, this is my new router", "This is not my router" | "Router changed". Card: only the measuring computer confirms; "Turn off", "Devices" | "Router changed", no button | cannot be (E2) |
// | router_changed | on | "Home · open to all", with "Router changed" beside it. The question says that "Yes" turns the choice off | the same badge; "Turn off" of the choice | the same badge, no button | cannot be (E2) |
// | unknown | off | no badge, no offer. Card (menu): not known now, the reasons, "Turn off", "Devices", the choice | no badge. Card (menu): not known now, "Turn off", "Devices" | nothing | cannot be (E2) |
// | unknown | on | "Home · open to all", with "Not known now" beside it; the choice | the same badge; "Turn off" of the choice | the same badge, no button | cannot be (E2) |
// | no home mode (server without a token, `view = "open"` without a key) | – | nothing, and no request that sends an open reader to the sign-in page | | | |
//
// Hard cases:
//
// | # | Case | The page |
// |---|---|---|
// | 1 | The network changes while the question is open | "Yes" is off and a text says why; the same network again: "Yes" is back |
// | 2 | It changes between the last look and "Yes" (409) | one request with the `seen` of the question; the state of now and a text; no second request |
// | 3 | Two host tabs, the other one turns the mode off | the open card shows "off"; an open question cannot be confirmed |
// | 4 | "No", then a reload | no offer; the card still has "Turn on" |
// | 5 | "Yes" pressed twice; a slow answer | one request |
// | 6 | No answer to a POST | the text says that it can have worked; the state is read again |
// | 7 | An answer to a GET that is older than a POST | dropped |
// | 8 | Access without a key stops and comes back in 30 s | a line on the page, no sign-in page; then the live stream starts again |
// | 9 | It does not come back | the sign-in page once, after 30 s; no request after it |
// | 10 | No answer (Wi-Fi fault of the host) for longer than 30 s | no sign-in page without a 401 |
// | 11 | The person without a key turns the choice off | the sign-in page at the next 401, without a wait |
// | 12 | `view = "open"`: the choice ends | the page stays, as an open reader |
// | 13 | A browser with a key gets a 401 | the sign-in page at once, as before |
// | 14 | A Wi-Fi name with markup | text, no element |
// | 15 | "Yes" for a new router, or a new Wi-Fi name, while the choice is on | the text before and after "Yes" says that the choice ends |
// | 16 | "Full access for everyone" is selected, then "Cancel" | nothing is sent; "Only devices that you let in" is selected again |
// | 17 | A browser without a key opens `#access` | "Now", no menu entry, no `/api/pair*` and no `/api/credentials*` |
// | 18 | A hidden page | no request; back: one at once |
// | 19 | 360 px, dark, keyboard | pictures and a browser run; native buttons and dialog |
// | 20 | Only `/api/home` gives no answer for 16 s | the badge loses its colour, the card says that the state can be old |
// | 21 | A double click on a button that opens a question | the second click does nothing: not "Yes", and the question stays |
// | 22 | `view = "open"`: the key of this browser ends | the page stays, as an open reader |
// | 23 | `/api/home` gives 429 | no answer: the badge and the wait line stay |
// | 24 | A narrow page while the choice is on | the state takes the place of "open to all" only on the host and while it is not old: the state of another device is that of its own request (a VPN), and the home network can be open |
// | 25 | The clock of the computer goes back after a question opened | a new click counts |
// | 26 | The access page sees the 401 before the poll of home mode | as 22 |
// | 27 | `/api/home` gives 403 in the wait of case 8 | the wait ends: this service has no home mode now |

import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { installFakeDom } from "./fake_dom.mjs";

const SAVED = { router_mac: "02:00:5e:00:53:01", ssids: ["TestNet"], confirmed: "2026-12-20", seen: "seen-saved" };
const CABLE = { iface: "eth0", role: "ethernet", ssid: null, router_ip: "192.0.2.1", router_mac: SAVED.router_mac, state: "home", blocker: null, reason: null, next_scan_s: null };
const WIFI = { ...CABLE, iface: "wlan0", role: "wifi", ssid: "TestNet" };
const OFFER = { change: "first", router_mac: SAVED.router_mac, ssids: ["TestNet"], seen: "seen-first", declined: false };
const NEW_MAC = "02:00:5e:00:53:99";

/** What the owner reads in each state. */
const DETAILS = {
  off: { saved: null, bad_file: false, networks: [{ ...CABLE, state: "off" }, { ...WIFI, state: "off" }], offer: OFFER },
  home: { saved: SAVED, bad_file: false, networks: [CABLE, WIFI], offer: { ...OFFER, change: "same", seen: "seen-same" } },
  away: { saved: SAVED, bad_file: false, networks: [{ ...WIFI, ssid: "Cafe", router_mac: NEW_MAC, state: "away" }], offer: { ...OFFER, change: "other_network", router_mac: NEW_MAC, ssids: ["Cafe"], seen: "seen-cafe" } },
  router_changed: { saved: SAVED, bad_file: false, networks: [{ ...WIFI, router_mac: NEW_MAC, state: "router_changed" }], offer: { ...OFFER, change: "new_router", router_mac: NEW_MAC, seen: "seen-new" } },
  unknown: { saved: SAVED, bad_file: false, networks: [{ ...CABLE, router_mac: null, state: "unknown", blocker: "router_unknown", reason: "x" }], offer: null },
};

/** The service as the page meets it: the rights and the `seen` as in `lw-web` `api/home.rs`. */
class Service {
  constructor(state, via, everyone = false, over = {}) {
    Object.assign(this, { state, via, everyone, details: { ...structuredClone(DETAILS[state]), ...over }, access: true, openView: false, sent: [], answers: {} });
  }
  home() {
    const { state, via, everyone, details } = this;
    return structuredClone(via === "view" ? { state, via, everyone } : { state, via, everyone, details });
  }
  posts() {
    return this.sent.filter((s) => s.body).map((s) => JSON.stringify(s.body));
  }
  count(p) {
    return this.sent.filter((s) => s.path === p && !s.body).length;
  }
  post(b) {
    const { details: d } = this;
    if (this.via === "view" || (this.via !== "host" && b.on !== false && b.everyone !== false)) return [403, { error: "host only" }];
    if (b.on === true) {
      if (b.seen !== d.offer?.seen) return [409, { error: "the network changed" }];
      Object.assign(this, { state: "home", everyone: false, details: { ...DETAILS.home, saved: { ...SAVED, router_mac: d.offer.router_mac, ssids: d.offer.ssids } } });
    } else if (b.on === false) Object.assign(this, { state: "off", everyone: false, details: { ...d, saved: null, offer: d.offer && { ...d.offer, change: "first", seen: "seen-first" } } });
    else if (b.decline) d.offer.declined = true;
    else if (b.everyone) {
      if (b.seen !== d.saved?.seen) return [409, { error: "the network changed" }];
      this.everyone = true;
    } else this.everyone = false;
    return [200, this.home()];
  }
  handle(p, body) {
    if (p === "/api/control" && !this.access && this.openView) return [200, { enabled: false, access: "open", known_points: [] }];
    if (!this.access) return [401, { error: "sign in" }];
    switch (p) {
      case "/api/home": return body ? this.post(body) : [200, this.home()];
      case "/api/control": return [200, { enabled: this.via !== "view", access: this.via === "view" ? "view" : "owner", known_points: [] }];
      case "/api/credentials/revoke": return [200, { revoked: 0, everyone_stays: false }];
      case "/api/pair": case "/api/credentials": return this.via === "everyone" ? [403, { error: "no" }] : [200, []];
      default: throw new Error("unexpected request " + p);
    }
  }
  async fetch(p, init = {}) {
    const body = init.body && JSON.parse(init.body);
    this.sent.push({ path: p, body });
    const other = this.answers[p + (body ? " POST" : "")];
    // The answer of this moment: a slow one can be old when it comes.
    let [status, answer] = typeof other === "number" ? [other, { error: "disk full" }] : this.handle(p, body);
    if (typeof other === "function") await other();
    if (status === 0) throw new TypeError("network");
    return { ok: status === 200, status, json: async () => answer };
  }
}

export const flush = async () => { for (let i = 0; i < 60; i++) await Promise.resolve(); };

/** One browser: a fresh copy of the built modules on a fresh page, and a clock that the test moves. */
export class Browser {
  static dir = "";
  static n = 0;
  static start = Date.UTC(2026, 11, 22, 12);
  constructor(root) {
    this.root = root;
    this.now = Browser.start;
    this.timers = [];
    this.left = [];
    /** How far the clock of the computer was set; the time since the page opened does not follow it. */
    this.clockSet = 0;
    this.el = (id) => document.getElementById(id);
  }
  async open(service, { tab = "now", lang = "en" } = {}) {
    installFakeDom(path.join(this.root, "src/web/ui/index.html"));
    document.body = document.createElement("body");
    this.stored = [];
    globalThis.localStorage = { getItem: () => null, setItem: (...a) => this.stored.push(a), removeItem() {} };
    globalThis.location = { pathname: "/", hash: "#" + tab, search: "", replace: (u) => this.left.push(u) };
    globalThis.setTimeout = (f, ms = 0) => { this.timers.push({ f, at: this.now + ms, id: ++Browser.n }); return Browser.n; };
    globalThis.clearTimeout = (id) => { this.timers = this.timers.filter((x) => x.id !== id); };
    Date.now = () => this.now + this.clockSet;
    performance.now = () => this.now - Browser.start;
    this.service = service;
    globalThis.fetch = (u, i) => service.fetch(u, i);
    const dir = path.join(Browser.dir, String(++Browser.n));
    cpSync(path.join(this.root, "src/web/ui/dist"), dir, { recursive: true });
    const load = (m) => import(pathToFileURL(path.join(dir, m + ".js")).href);
    const [{ state, bus }, i18n, access, keyless, home, card, measure, { isOld }, { updateStaleState }] =
      await Promise.all(["state", "i18n", "access", "keyless", "home", "home_card", "measure", "home_text", "live"].map(load));
    this.load = load;
    Object.assign(this, { state, bus, i18n, cardModule: card, isOld, updateStaleState });
    i18n.setLang(lang);
    state.tab = tab;
    state.lastUpdateMs = this.now;
    this.back = 0;
    bus.addEventListener("access-back", () => { this.back += 1; });
    bus.addEventListener("switch-tab", (ev) => { state.tab = ev.detail; access.syncAccess(); });
    // As main.ts does it.
    access.initAccess();
    keyless.initKeyless();
    card.initHome();
    access.syncAccess();
    await measure.loadControl();
    home.startHome();
    await flush();
    return this;
  }
  /** Moves the clock; each timer runs at its time. */
  async wait(s) {
    const end = this.now + s * 1000;
    for (;;) {
      const next = this.timers.filter((x) => x.at <= end).sort((a, b) => a.at - b.at)[0];
      if (!next) break;
      this.timers = this.timers.filter((x) => x !== next);
      this.now = Math.max(this.now, next.at);
      next.f();
      await flush();
    }
    this.now = end;
  }
  /** A person cannot press what is hidden or disabled. */
  press(id) {
    const e = this.el(id);
    if (!this.seen(id) || e.disabled) return false;
    if (e.getAttribute("type") === "radio") {
      if (e.checked) return false;
      e.checked = true;
      for (const f of e.listeners.change ?? []) f({});
    } else for (const f of e.listeners.click ?? []) f({ target: e, stopPropagation() {}, preventDefault() {} });
    return true;
  }
  async click(id) {
    const done = this.press(id);
    await flush();
    return done;
  }
  /** The click number `n` of a mouse at one place. The dialog sees it before its button does. `late`: the
   * page was busy, so it handles the click that many seconds after the person made it. */
  async mouse(id, n, late = 0) {
    let stopped = false;
    const ev = { type: "click", detail: n, timeStamp: performance.now() - late * 1000, target: this.el(id), preventDefault() {}, stopPropagation() {}, stopImmediatePropagation() { stopped = true; } };
    const dialog = ["home-dialog", "acc-all-dialog"].map(this.el).find((d) => d.open);
    if (dialog) for (const f of dialog.listeners.click) if (!stopped) f(ev);
    if (!stopped && id !== "home-dialog") for (const f of this.el(id).listeners.click) f(ev);
    await flush();
  }
  /** Shown on the page. The fake page is flat, so the boxes around an element are named here. */
  seen(id) {
    const box = id.startsWith("home-ask-") ? ["home-ask", "home-dialog"]
      : ["home-only", "home-everyone"].includes(id) ? ["home-choice", "home-card", "home-dialog"]
      : id.startsWith("home-all-") ? ["home-all", "home-card", "home-dialog"]
      : /^home-(on|not-new|off|devices|revoke|close|choice|all|pill|done|error|old|text|note|reasons)$/.test(id) ? ["home-card", "home-dialog"]
      : /^home-now-(yes|no|title|text|error)$/.test(id) ? ["home-now"] : [];
    return [id, ...box].every((i) => (i === "home-dialog" ? this.el(i).open : !this.el(i).hidden));
  }
  text(id) {
    return this.seen(id) ? this.el(id).textContent : "";
  }
  /** The buttons and the choice that a person sees on the card. */
  card() {
    const buttons = ["home-on", "home-not-new", "home-off", "home-devices", "home-revoke", "home-all-off"].filter((id) => this.seen(id)).map((id) => id.slice(5));
    const choice = this.seen("home-choice") ? [this.el("home-everyone").checked ? "[everyone]" : "[only]"] : [];
    return [...buttons, ...choice].join(" ");
  }
  badge() {
    return this.el("home-badge").hidden ? "" : [this.el("home-badge-text").textContent, this.el("home-badge-also").textContent].filter(Boolean).join(" / ");
  }
  /** Opens the card with the badge, or with the menu entry. */
  async openCard() {
    return (await this.click("home-badge")) || this.click("menu-home-link");
  }
}

/** One row for each cell of the state table that shows something: badge; offer on "Now"; menu entry; card. */
const ALL = "Home · open to all";
const CELLS = [
  // state, choice, browser, badge, offer, menu entry, buttons of the card, words of the card
  ["off", false, "host", "", "Is this your home network?", true, "on", "Home mode is off."],
  ["off", false, "full", "", "", true, "devices", "Only the measuring computer turns it on"],
  ["off", false, "view", "", "", false, null, ""],
  ["home", false, "host", "Home", "", true, "off devices [only]", "Wi-Fi “TestNet” and cable, since December 20."],
  ["home", false, "full", "Home", "", true, "off devices", "Wi-Fi “TestNet” and cable, since December 20."],
  ["home", false, "view", "Home", "", false, "", "linkwatch sees this device in the home network"],
  ["home", true, "host", ALL, "", true, "off devices all-off [everyone]", "without a sign-in"],
  ["home", true, "full", ALL, "", true, "off devices all-off", "without a sign-in"],
  ["home", true, "view", ALL, "", false, "", "without a sign-in"],
  ["home", true, "everyone", ALL, "", true, "off all-off", "This browser has full access only through this choice. If you turn the choice off, it can need a sign-in."],
  ["away", false, "host", "Not home", "", true, "off devices [only]", "This is not your home network, so home mode is paused."],
  ["away", false, "full", "Not home", "", true, "off devices", "Only the measuring computer lets in new devices"],
  ["away", false, "view", "Not home", "", false, "", "does not see this device in the home network"],
  ["away", true, "host", ALL + " / Not home", "", true, "off devices all-off [everyone]", "no device gets in without a sign-in until it is"],
  ["away", true, "full", ALL + " / Not home", "", true, "off devices all-off", "without a sign-in"],
  ["away", true, "view", ALL + " / Not home", "", false, "", "without a sign-in"],
  ["router_changed", false, "host", "Router changed", "Router changed", true, "on not-new off devices [only]", "Confirm only if you replaced it."],
  ["router_changed", false, "full", "Router changed", "", true, "off devices", "Only the measuring computer can confirm a new router"],
  ["router_changed", false, "view", "Router changed", "", false, "", "Only the measuring computer can confirm a new router"],
  ["router_changed", true, "host", ALL + " / Router changed", "Router changed", true, "on not-new off devices all-off [everyone]", "no device gets in without a sign-in until it is"],
  ["router_changed", true, "full", ALL + " / Router changed", "", true, "off devices all-off", "without a sign-in"],
  ["router_changed", true, "view", ALL + " / Router changed", "", false, "", "without a sign-in"],
  ["unknown", false, "host", "", "", true, "off devices [only]", "Cable: The hardware address (MAC) of the router is not known now."],
  ["unknown", false, "full", "", "", true, "off devices", "does not know now"],
  ["unknown", false, "view", "", "", false, null, ""],
  ["unknown", true, "host", ALL + " / Home: not known", "", true, "off devices all-off [everyone]", "does not know now if this computer is at home. Until it knows, no device"],
  ["unknown", true, "full", ALL + " / Home: not known", "", true, "off devices all-off", "without a sign-in"],
  ["unknown", true, "view", ALL + " / Home: not known", "", false, "", "without a sign-in"],
];

async function cells(root, ok) {
  for (const [state, everyone, via, badge, offer, menu, card, words] of CELLS) {
    const b = await new Browser(root).open(new Service(state, via, everyone));
    const cell = `${state}, everyone ${everyone ? "on" : "off"}, ${via}`;
    ok(b.badge() === badge, `${cell}: the badge is "${b.badge()}", want "${badge}"`);
    ok(b.text("home-now-title") === offer, `${cell}: the offer is "${b.text("home-now-title")}", want "${offer}"`);
    ok(!b.el("menu-home-link").hidden === menu, `${cell}: the menu entry`);
    // Case 24: on a narrow page this text takes the place of "open to all" (style.css).
    const short = everyone && via === "host" ? { away: "Not home", router_changed: "Router changed", unknown: "Home: not known" }[state] ?? "" : "";
    ok(b.el("home-badge-short").textContent === short, `${cell}: the narrow badge is "${b.el("home-badge-short").textContent}", want "${short}"`);
    ok(b.el("home-badge").getAttribute("aria-label")?.includes(short) ?? !short, `${cell}: a screen reader reads the words of the narrow badge`);
    const opened = await b.openCard();
    ok(opened === (card !== null), `${cell}: the card opens: ${opened}`);
    if (card === null) continue;
    ok(b.card() === card, `${cell}: the card has "${b.card()}", want "${card}"`);
    const text = ["home-text", "home-reasons", "home-all-text", "home-all-me"].map((id) => b.text(id)).join(" ");
    ok(text.includes(words), `${cell}: the card says "${text}", want "${words}"`);
    // Nothing that gives access is ever sent from another device, also not by a hidden button.
    if (via === "host") continue;
    for (const id of ["home-on", "home-everyone", "home-now-yes", "home-ask-yes"]) {
      for (const f of Object.values(b.el(id).listeners).flat()) f({ target: b.el(id) });
      await flush();
      ok(!b.service.posts().length && !b.seen("home-ask-title"), `${cell}: ${id} asks for more access: ${b.service.posts()}`);
    }
  }
}

/** Box 1: the offer, "No" and a reload (case 4), and the set-up. */
async function setUp(root, ok) {
  const s = new Service("off", "host");
  let b = await new Browser(root).open(s);
  await b.click("home-now-no");
  ok(s.posts().join() === '{"decline":true}' && !b.seen("home-now-title") && b.text("home-now-note").includes("Home mode"), "4: No hides the offer and says where home mode is, got " + b.text("home-now-note"));
  b = await new Browser(root).open(s);
  ok(!b.seen("home-now-title") && !b.text("home-now-note"), "4: after a reload there is no offer");
  await b.openCard();
  ok(b.card() === "on" && b.el("home-on").textContent === "Turn on", "4: the card still turns it on, got " + b.card());

  b = await new Browser(root).open(new Service("off", "host"));
  await b.click("home-now-yes");
  ok(b.text("home-ask-title") === "Make this network your home?" && b.text("home-ask-text") === "New devices still ask once.", "set-up: the question");
  const net = b.el("home-ask-net").textContent;
  ok(net === "Wi-Fi“TestNet”, with a passwordCablethe same routerRouter192.0.2.1, 02:00:5e:00:53:01", "2: the question shows the network that is saved, got " + net);
  ok(!b.service.posts().length, "set-up: the offer sends nothing before the question");
  await b.click("home-ask-no");
  ok(!b.el("home-dialog").open && !b.service.posts().length && b.seen("home-now-title"), "set-up: Cancel sends nothing, the offer stays");
  await b.click("home-now-yes");
  // Case 5: two presses while the answer is slow.
  let release;
  b.service.answers["/api/home POST"] = () => new Promise((r) => { release = r; });
  b.press("home-ask-yes");
  ok(!b.press("home-ask-yes") && !b.press("home-ask-no"), "5: a second press does nothing");
  for (const f of b.el("home-ask-yes").listeners.click) f({});
  await flush();
  release();
  await flush();
  ok(b.service.posts().join() === '{"on":true,"seen":"seen-first"}', "5: one request with what the person saw, got " + b.service.posts());
  ok(b.badge() === "Home" && b.text("home-done") === "Home mode is on." && document.activeElement === b.el("home-done") && !b.seen("home-now-title"), "set-up: the badge, the text and its focus");
}

/** Box 2: what cannot be home has a reason and no button. */
async function noHome(root, ok) {
  const net = (blocker, over = {}) => ({ ...WIFI, state: "off", blocker, reason: "server text", ...over });
  const rows = [
    ["no_password", {}, "Wi-Fi “TestNet”: This Wi-Fi has no password, so it cannot be your home network."],
    ["security_unknown", { next_scan_s: 90 }, "The next Wi-Fi scan comes in 2 min at the latest."],
    ["security_unknown", { next_scan_s: null }, "scan_s = 0"],
    ["router_unknown", { role: "ethernet", ssid: null }, "Cable: The hardware address"],
    ["name_unknown", { ssid: null }, "Wi-Fi: The name of this Wi-Fi is hidden"],
  ];
  for (const [blocker, over, words] of rows) {
    const b = await new Browser(root).open(new Service("off", "host", false, { networks: [net(blocker, over)], offer: null }));
    ok(!b.seen("home-now-title"), `2: ${blocker}: no offer`);
    await b.openCard();
    ok(b.card() === "" && b.text("home-reasons").includes(words), `2: ${blocker}: a reason and no button, got "${b.card()}" and "${b.text("home-reasons")}"`);
  }
  let b = await new Browser(root).open(new Service("off", "host", false, { networks: [{ ...CABLE, state: "off" }, net("no_password")], offer: { ...OFFER, ssids: [] } }));
  await b.click("home-now-yes");
  ok(b.text("home-ask-reasons").includes("has no password") && !b.el("home-ask-net").textContent.includes("TestNet"), "2: the question names the Wi-Fi that is not saved, and why");
  b = await new Browser(root).open(new Service("off", "host", false, { networks: [], offer: null }));
  await b.openCard();
  ok(b.text("home-reasons").includes("No network is known now"), "2: no network");
  b = await new Browser(root).open(new Service("off", "host", false, { bad_file: true }));
  ok(!b.seen("home-now-title"), "2: a bad file: no offer on Now");
  await b.openCard();
  ok(b.card() === "on" && b.text("home-text").includes("not valid"), "2: a bad file: the card says so");
}

/** Cases 1, 2, 3: the network is another one than in the question. */
async function changes(root, ok) {
  let b = await new Browser(root).open(new Service("off", "host"));
  const first = b.service.details;
  await b.click("home-now-yes");
  b.service.details = { ...first, offer: { ...OFFER, router_mac: NEW_MAC, seen: "seen-other" } };
  await b.wait(5);
  ok(b.el("home-ask-yes").disabled && b.text("home-ask-changed").includes("not the one shown here"), "1: another network: Yes is off and a text says why");
  ok(b.el("home-ask-net").textContent.includes(SAVED.router_mac) && !b.el("home-ask-net").textContent.includes(NEW_MAC), "1: the question keeps the network that the person read");
  b.service.details = first;
  await b.wait(5);
  ok(!b.el("home-ask-yes").disabled && !b.text("home-ask-changed"), "1: the same network again: Yes is back");

  // It changes after the last poll: the service refuses the `seen` of the question.
  b.service.details = { ...first, offer: { ...OFFER, router_mac: NEW_MAC, seen: "seen-other" } };
  await b.click("home-ask-yes");
  await b.wait(20);
  ok(b.service.posts().join() === '{"on":true,"seen":"seen-first"}', "2: one request, no second one, got " + b.service.posts());
  ok(b.text("home-error").includes("Nothing changed") && b.badge() === "" && b.card() === "on" && !b.seen("home-ask-title"), "2: the text and the state of now");
  await b.click("home-on");
  ok(b.el("home-ask-net").textContent.includes(NEW_MAC), "2: a new question shows the new network");

  // Another tab of the host turns the mode off.
  b = await new Browser(root).open(new Service("home", "host"));
  await b.openCard();
  await b.click("home-everyone");
  ok(b.seen("home-ask-title") && !b.service.posts().length, "3: the choice asks first");
  b.service.post({ on: false });
  await b.wait(5);
  ok(b.el("home-ask-yes").disabled && b.badge() === "", "3: the question cannot be confirmed any more");
  await b.click("home-ask-no");
  ok(b.card() === "on" && b.text("home-text") === "Home mode is off.", "3: the card shows the state of now, got " + b.card());
}

/** Boxes 5, 6, 9 and cases 11, 15, 16: "full access for everyone". */
async function everyone(root, ok) {
  let b = await new Browser(root).open(new Service("home", "host"));
  await b.openCard();
  await b.click("home-everyone");
  ok(b.text("home-ask-text").startsWith("No codes.") && b.text("home-ask-more").includes("a guest, a TV or a camera"), "5: the question says who gets in");
  await b.click("home-ask-no");
  ok(!b.service.posts().length && b.card() === "off devices [only]", "16: Cancel sends nothing and selects the choice of now, got " + b.card());
  await b.click("home-everyone");
  await b.click("home-ask-yes");
  ok(b.service.posts().join() === '{"everyone":true,"seen":"seen-saved"}' && b.badge() === ALL && b.card() === "off devices all-off [everyone]", "5: one question, one request, got " + b.service.posts());
  await b.click("home-only");
  ok(b.service.posts()[1] === '{"everyone":false}' && b.badge() === "Home", "5: the way back is one press");

  for (const [state, over, title] of [
    ["router_changed", {}, "Is this your new router?"],
    ["home", { offer: { ...OFFER, change: "same", ssids: ["TestNet", "TestNet 5G"], seen: "seen-add" } }, "Make this network your home?"],
  ]) {
    b = await new Browser(root).open(new Service(state, "host", true, over));
    await b.openCard();
    if (state === "home") ok(b.el("home-on").textContent === "Add Wi-Fi “TestNet 5G”", "15: the button names the new Wi-Fi, got " + b.el("home-on").textContent);
    await b.click("home-on");
    ok(b.text("home-ask-title") === title && b.text("home-ask-ends").includes("it turns off, also for the same router"), `15: ${state}: before Yes the page says that the choice ends`);
    if (state !== "home") ok(b.el("home-ask-net").textContent.includes("Previous router" + SAVED.router_mac) && b.el("home-ask-net").textContent.includes(NEW_MAC), "15: the question shows the old and the new router");
    await b.click("home-ask-yes");
    ok(b.text("home-done").includes("Full access for everyone is off now") && b.badge() === "Home", `15: ${state}: after Yes too, got ${b.text("home-done")}`);
  }

  b = await new Browser(root).open(new Service("away", "host"));
  await b.openCard();
  await b.click("home-everyone");
  ok(b.text("home-ask-title") === "Give full access to everyone on your home network?", "5: away: the question names the home network, not the network of now");
  await b.click("home-ask-yes");
  ok(b.text("home-done") === "Full access for everyone is on. It starts when linkwatch sees that this computer is at home.", "5: away: when it starts, got " + b.text("home-done"));

  // The access page says who gets in, for the state of now.
  for (const [state, via, words] of [
    ["home", "host", "Everyone on this network has full access. A device whose access you revoke still gets in here."],
    ["home", "full", "Everyone on this network has full access."],
    ["away", "host", "this computer is not at home now, so no device gets in"],
    ["router_changed", "host", "this computer is not at home now, so no device gets in"],
    ["unknown", "host", "does not know now if this computer is at home"],
    ["away", "full", "Everyone on the home network has full access. A device whose access you revoke still gets in there."],
  ]) {
    b = await new Browser(root).open(new Service(state, via, true), { tab: "access" });
    const p = b.el("acc-everyone");
    ok(!p.hidden && p.textContent.includes(words), `6: the access page, ${state}, ${via}: got "${p.textContent}"`);
  }

  // "Turn off" of the mode, then the two ways of the mockup.
  b = await new Browser(root).open(new Service("home", "host"));
  await b.openCard();
  await b.click("home-off");
  ok(b.service.posts().join() === '{"on":false}' && b.card() === "on revoke" && b.el("home-on").textContent === "Turn on again" && b.text("home-done").includes("The devices keep their access"), "4: Turn off is one press, got " + b.card());
  await b.click("home-revoke");
  ok(!b.el("home-dialog").open && b.state.tab === "access" && b.el("acc-all-dialog").open && b.service.posts().length === 1, "4: Revoke all asks its own question on the access page");
}

/** Case 6, 7 and the refusals. */
async function answers(root, ok) {
  let b = await new Browser(root).open(new Service("home", "full"));
  await b.openCard();
  b.service.answers["/api/home POST"] = 0;
  await b.click("home-off");
  await b.wait(11);
  ok(b.text("home-error").includes("can have worked") && b.service.posts().length === 1, "6: no answer: the text says so, no second request");
  b.service.answers["/api/home POST"] = 500;
  await b.click("home-off");
  ok(b.text("home-error").includes("disk full") && b.badge() === "Home", "6: a change that was not saved");
  delete b.service.answers["/api/home POST"];
  b.service.via = "view";
  await b.click("home-off");
  ok(b.text("home-error").includes("may not see or change") && b.card() === "", "6: a browser that lost its rights, got " + b.card());

  // A slow GET from before the change must not bring the old state back.
  b = await new Browser(root).open(new Service("home", "host"));
  await b.openCard();
  let release;
  b.service.answers["/api/home"] = () => new Promise((r) => { release = r; });
  await b.wait(5);
  const old = release;
  delete b.service.answers["/api/home"];
  await b.click("home-off");
  old();
  await flush();
  ok(b.badge() === "" && b.card() === "on revoke", "7: an old answer is dropped, got " + b.badge());
  await b.wait(5);
  ok(b.service.count("/api/home") > 2, "7: the page goes on asking");
}

/** Case 20 and the old data of the whole page: old words have no colour. */
async function oldState(root, ok) {
  let b = await new Browser(root).open(new Service("home", "host"));
  const pill = () => b.el("home-badge-pill").className;
  await b.openCard();
  // The live stream goes on.
  b.state.lastUpdateMs = 1e15;
  b.service.answers["/api/home"] = 500;
  await b.wait(12);
  ok(pill() === "pill ok" && !b.text("home-old"), "20: two missed answers: nothing to say yet");
  await b.wait(5);
  ok(pill() === "pill neutral" && b.badge() === "Home" && b.el("home-badge").getAttribute("aria-label").includes("can be old"), "20: after 16 s the badge loses its colour, got " + pill());
  ok(b.text("home-old").includes("this state can be old"), "20: the card says it");
  delete b.service.answers["/api/home"];
  await b.wait(5);
  ok(pill() === "pill ok" && !b.text("home-old"), "20: an answer brings it back");
  b.service.answers["/api/home"] = 429;
  await b.wait(5);
  ok(b.badge() === "Home", "23: 429 says nothing about the state");
  b.service.answers["/api/home"] = () => new Promise(() => {});
  await b.wait(17);
  ok(pill() === "pill neutral", "20: also while a request hangs");

  // Case 24: this computer can be at home again since the last answer.
  b = await new Browser(root).open(new Service("away", "host", true));
  b.service.answers["/api/home"] = 500;
  const short = () => b.el("home-badge-short").textContent;
  await b.wait(12);
  ok(short() === "Not home", "24: the narrow badge says the state of now");
  await b.wait(5);
  ok(short() === "" && b.badge() === ALL + " / Not home", `24: an old state does not hide "open to all" on a narrow page, got "${short()}"`);

  b = await new Browser(root).open(new Service("home", "host"));
  await b.wait(60);
  ok(b.service.count("/api/home") > 10 && !b.isOld(), "20: home mode answers all the time");
  b.state.lastUpdateMs = b.now - 1e6;
  b.updateStaleState();
  ok(pill() === "pill neutral", "old live data: the badge loses its colour");
}

/** Case 21: each button that is replaced by a question, or by other buttons. */
async function doubleClicks(root, ok) {
  for (const [state, open, first, second] of [
    ["off", true, "home-on", "home-ask-yes"], ["off", false, "home-now-yes", "home-ask-yes"], ["off", false, "home-now-yes", "home-dialog"],
    ["router_changed", true, "home-on", "home-ask-yes"], ["router_changed", true, "home-on", "home-dialog"],
  ]) {
    const b = await new Browser(root).open(new Service(state, "host"));
    if (open) await b.openCard();
    await b.wait(1);
    await b.mouse(first, 1);
    await b.wait(0.3);
    await b.mouse(second, 2);
    ok(!b.service.posts().length && b.seen("home-ask-title"), `21: ${state}: a double click on ${first} reaches ${second}: ${b.service.posts()}`);
    await b.wait(0.3);
    await b.mouse("home-ask-yes", 1);
    ok(b.service.posts().length === 1, `21: ${state}: a new click counts`);
    await b.mouse("home-off", 2);
    ok(b.service.posts().length === 1 && b.badge() === "Home", "21: a double click on Yes does not turn it off again");
  }

  const ask = async () => {
    const b = await new Browser(root).open(new Service("off", "host"));
    await b.wait(1);
    await b.mouse("home-now-yes", 1);
    return b;
  };
  let b = await ask();
  await b.wait(0.9);
  await b.mouse("home-ask-yes", 2, 0.7);
  ok(!b.service.posts().length, "21: the second click comes 0.2 s after the first, but the page handles it after 0.9 s: " + b.service.posts());
  await b.mouse("home-ask-yes", 1);
  ok(b.service.posts().length === 1, "21: after a late click a new one counts");
  b = await ask();
  b.clockSet = -3_600_000;
  await b.wait(1);
  await b.mouse("home-ask-yes", 1);
  ok(b.service.posts().length === 1, "25: the clock went back one hour: a new click counts");

  b = await new Browser(root).open(new Service("home", "host"), { tab: "access" });
  await b.wait(1);
  await b.mouse("acc-all", 1);
  await b.wait(0.3);
  await b.mouse("acc-all-yes", 2);
  ok(!b.service.posts().length && b.el("acc-all-dialog").open, "21: a double click on Revoke all revokes nothing: " + b.service.posts());
  await b.wait(0.3);
  await b.mouse("acc-all-yes", 1);
  ok(b.service.posts().join() === '{"all":true}', "21: Revoke all: a new click counts");
}

/** The start of the page (`main.ts`) is not run here: its text must have each step, once and in order. */
async function wiring(root, ok) {
  const main = readFileSync(path.join(root, "src/web/ui/dist/main.js"), "utf8");
  const part = (from, to) => main.slice(main.indexOf(from), main.indexOf(to, main.indexOf(from)));
  const controls = part("function initControls()", "\n}\n"), start = part("async function main()", "\n}\n");
  ok(/^ {4}initKeyless\(\);$/m.test(controls) && /^ {4}initHome\(\);$/m.test(controls), "main.js starts the card and the wait without a key");
  ok(/loadControl\(\)\.then\([^\n]*startHome\(\);/.test(start), "main.js starts home mode after the first answer about control");
  ok(/^ {4}bus\.addEventListener\("access-back", reconnect\);$/m.test(start), "main.js starts the live stream again when access is back");
  const lang = part('langSel.addEventListener("change"', "\n    });");
  ok(/^ {8}renderHome\(\);$/m.test(lang), "main.js draws home mode again in the new language");
}

/** Cases 8 to 13: the access without a key stops. */
async function stops(root, ok) {
  const keyless = () => new Service("home", "everyone", true);
  let b = await new Browser(root).open(keyless());
  b.service.access = false;
  await b.wait(20);
  ok(!b.left.length && b.seen("keyless-wait") && b.badge() === ALL, "8: a stop shows a line and no sign-in page");
  b.service.access = true;
  await b.wait(3);
  ok(!b.left.length && !b.seen("keyless-wait") && b.back === 1, "8: access is back: the live stream starts again, got " + b.back);
  b.service.access = false;
  await b.wait(28);
  ok(!b.left.length, "9: a second stop has its own 30 s");
  await b.wait(10);
  ok(b.left.join() === "/signin?next=" + encodeURIComponent("/#now"), "9: then the sign-in page, got " + b.left);
  const asked = b.service.sent.length;
  await b.wait(1);
  ok(b.service.sent.length - asked < 3, "9: no request loop");
  await b.wait(60);
  ok(b.left.length === 1, "9: the page leaves once");

  b = await new Browser(root).open(keyless());
  b.service.answers["/api/home"] = 0;
  await b.wait(120);
  ok(!b.left.length && !b.seen("keyless-wait"), "10: no answer is no 401: the page stays");
  delete b.service.answers["/api/home"];
  b.service.access = false;
  await b.wait(6);
  b.service.answers["/api/home"] = 0;
  await b.wait(60);
  ok(!b.left.length && b.seen("keyless-wait"), "10: a fault in the wait: the page goes on");
  await b.click("keyless-sign-in");
  ok(b.left.length === 1, "10: a person can go to the sign-in page at once");

  b = await new Browser(root).open(keyless());
  b.service.access = false;
  await b.wait(6);
  b.service.answers["/api/home"] = 429;
  await b.wait(10);
  ok(b.seen("keyless-wait") && !b.back, "23: 429 is no access: the line stays");

  b = await new Browser(root).open(keyless());
  b.service.access = false;
  await b.wait(6);
  Object.assign(b.service, { access: true, answers: { "/api/home": 403 } });
  await b.wait(3);
  ok(!b.seen("keyless-wait") && b.back === 1 && !b.left.length, "27: 403 ends the wait and the page goes on, got " + b.back);

  b = await new Browser(root).open(keyless());
  await b.openCard();
  // The service gives this answer; the next request has no access.
  const post = b.service.post.bind(b.service);
  b.service.post = (body) => { const r = post(body); b.service.access = false; return r; };
  await b.click("home-all-off");
  await b.wait(6);
  ok(b.service.posts().join() === '{"everyone":false}' && b.left.length === 1, "11: the person who turned it off gets the sign-in page without the wait");

  b = await new Browser(root).open(keyless());
  Object.assign(b.service, { access: false, openView: true });
  await b.wait(45);
  ok(!b.left.length && !b.seen("keyless-wait") && b.badge() === "" && b.state.control.access === "open", "12: with an open view the page stays as a reader");
  const reads = b.service.count("/api/home");
  await b.wait(20);
  ok(b.service.count("/api/home") === reads, "12: a reader does not ask for home mode: the answer is always 401");
  b.service.access = true;
  await b.wait(6);
  ok(b.badge() === ALL, "12: the choice comes back: the badge too");

  for (const via of ["host", "full", "view"]) {
    b = await new Browser(root).open(new Service("home", via));
    Object.assign(b.service, { access: false, openView: true });
    await b.wait(12);
    ok(!b.left.length && b.badge() === "" && b.state.control.access === "open", `22: the key (${via}) ends with an open view: the page stays as a reader`);
    b = await new Browser(root).open(new Service("home", via, true));
    b.service.access = false;
    await b.wait(6);
    ok(b.left.length === 1, `13: a browser with a key (${via}) goes to the sign-in page at once`);
    if (via === "view") continue;
    for (const openView of [true, false]) {
      b = await new Browser(root).open(new Service("home", via), { tab: "access" });
      Object.assign(b.service, { access: false, openView });
      await b.wait(4);
      ok(b.left.length === (openView ? 0 : 1) && (!openView || b.state.tab === "now"), `26: the access page, the key (${via}) ends, ${openView ? "open view: Now, as a reader" : "the sign-in page at once"}, got ${b.state.tab} ${b.left}`);
    }
  }
}

/** Cases 14, 17, 18, a server without home mode, and what stays out of the browser. */
async function edges(root, ok) {
  const evil = "<img src=x>\u202Eevil";
  const b = await new Browser(root).open(new Service("off", "host", false, { networks: [{ ...WIFI, ssid: evil, state: "off" }], offer: { ...OFFER, ssids: [evil] } }));
  await b.click("home-now-yes");
  const net = b.el("home-ask-net");
  ok(net.textContent.includes("“<img src=x>?evil”") && !net.querySelectorAll("img").length, "14: a Wi-Fi name is text without hidden characters, got " + net.textContent);
  await b.click("home-ask-yes");
  ok(!JSON.stringify(b.stored).includes("evil") && b.service.sent.every((s) => s.path.startsWith("/api/") && !/evil|5e/.test(s.path)), "14: no name and no address in the storage or a URL");

  const phone = await new Browser(root).open(new Service("home", "everyone", true), { tab: "access" });
  await phone.wait(10);
  ok(phone.state.tab === "now" && phone.el("menu-access-link").hidden, "17: #access without a key opens Now");
  ok(!phone.service.sent.some((s) => /pair|credentials/.test(s.path)), "17: no request for keys or waiting devices, got " + phone.service.sent.map((s) => s.path));

  document.hidden = true;
  for (const f of document.listeners.visibilitychange) f({});
  await flush();
  phone.service.sent.length = 0;
  await phone.wait(30);
  ok(!phone.service.sent.length, "18: a hidden page asks nothing");
  document.hidden = false;
  for (const f of document.listeners.visibilitychange) f({});
  await flush();
  ok(phone.service.count("/api/home") === 1, "18: back: one request at once");

  const none = new Service("off", "host");
  const handle = none.handle.bind(none);
  none.handle = (p, body) => (p === "/api/home" ? [403, { error: "no token" }] : p === "/api/control" ? [200, { enabled: false, access: "view", known_points: [] }] : handle(p, body));
  const old = await new Browser(root).open(none);
  ok(old.badge() === "" && old.el("menu-home-link").hidden && !old.seen("home-now-title") && !old.left.length, "a server without home mode shows nothing");
}

/** The texts of the spec in Ukrainian, and the change of the language on an open card. */
async function languages(root, ok) {
  const b = await new Browser(root).open(new Service("home", "host", true), { lang: "uk" });
  await b.openCard();
  ok(b.badge() === "Удома · доступ усім" && b.text("home-text") === "Wi-Fi «TestNet» і кабель, з 20 грудня.", "uk: the badge and the card, got " + b.text("home-text"));
  b.i18n.setLang("en");
  b.cardModule.renderHome();
  ok(b.badge() === ALL && b.text("home-text").endsWith("since December 20."), "uk: an open card follows the language");
}

/** Runs each check on pages of its own; the clock and the globals come back after them. */
export async function runOnPages(name, checks, root, fail) {
  const keep = { fetch: globalThis.fetch, location: globalThis.location, setTimeout: globalThis.setTimeout, clearTimeout: globalThis.clearTimeout };
  const now = Date.now, monotonic = performance.now;
  Browser.dir = mkdtempSync(path.join(os.tmpdir(), "linkwatch-ui-"));
  writeFileSync(path.join(Browser.dir, "package.json"), '{"type":"module"}');
  try {
    for (const check of checks) {
      try {
        await check(root, (good, what) => { if (!good) fail(`${name} (${check.name}): ${what}`); });
      } catch (e) {
        fail(`${name}: ${check.name} threw: ${e.stack}`);
      }
    }
  } finally {
    Date.now = now;
    performance.now = monotonic;
    Object.assign(globalThis, keep);
    rmSync(Browser.dir, { recursive: true, force: true });
  }
}

export const runHomeTests = (root, fail) =>
  runOnPages("home mode", [cells, setUp, noHome, changes, everyone, answers, oldState, doubleClicks, stops, edges, languages, wiring], root, fail);
