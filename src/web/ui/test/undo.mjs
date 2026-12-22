// Task 0573: a new measurement at home waits 5 s, with "Cancel" (docs/design/home-mode.md §8 item 7). The
// numbers are the rows of the state table in tasks/0573-undo-in-place-of-the-dialog-at-home.md. The fake
// service below answers as `lw-web` `api/undo.rs` does, on the clock that the test moves.

import { readFileSync } from "node:fs";
import path from "node:path";
import { Browser, flush, runOnPages } from "./home.mjs";

const WAIT_EN = (n) => `Desk: the new measurement starts in ${n} s.`;
const STARTS = "Desk: the new measurement starts now.";
const STARTED = "Desk: the new measurement has started.";
const CANCELLED = "Desk: the new measurement is cancelled. The running one goes on.";
const LATE = "Desk: too late to cancel, the new measurement has started.";

/** The service: one switch, and the live stream that says each change of it. */
class Service {
  constructor(over = {}) {
    Object.assign(this, { home: true, access: "owner", end: "started", startMs: 1500, sw: null, ids: 0, sent: [], answers: {}, now: () => 0, stream: null }, over);
  }
  /** Time goes on in the service, with or without a page. */
  tick() {
    const { sw } = this;
    if (sw?.state === "waits" && this.now() >= sw.ends) this.set({ ...sw, state: ["no_access", "not_home"].includes(this.end) ? this.end : "starts" });
    if (this.sw?.state === "starts" && this.now() >= sw.ends + this.startMs) this.set({ ...sw, state: this.end });
  }
  set(sw) {
    this.sw = sw;
    this.stream?.say();
  }
  view() {
    const { sw } = this;
    return { id: sw.id, point: sw.point, state: sw.state, ...(sw.state === "waits" && { left_ms: sw.ends - this.now() }), ...(sw.state === "failed" && { error: "disk full" }) };
  }
  handle(p, b) {
    this.tick();
    const active = ["waits", "starts"].includes(this.sw?.state);
    switch (p) {
      case "/api/control": {
        const undo = { available: this.home, ...(this.sw && { switch: this.view() }) };
        return [200, { enabled: this.access === "owner", access: this.access, known_points: [], site: false, point: "Hall", started: null, ...(this.access === "owner" && { undo }) }];
      }
      case "/api/control/session":
        if (b.undo && !this.home) return [409, { error: "the undo works only on the home network: ask first" }];
        if (active) return [409, { error: "another switch is in progress" }];
        if (!b.undo) return [200, { session: "s2" }];
        this.set({ id: ++this.ids, point: b.point ?? null, state: "waits", ends: this.now() + 5000 });
        return [202, this.view()];
      case "/api/control/cancel":
        if (this.sw?.id === b.id && this.sw.state === "waits") this.set({ ...this.sw, state: "cancelled" });
        if (this.sw?.id === b.id && this.sw.state === "cancelled") return [200, this.view()];
        return [409, { error: "the new measurement has already started" }];
      case "/api/home": return [403, { error: "no home mode in this check" }];
      default: throw new Error("unexpected request " + p);
    }
  }
  async fetch(p, init = {}) {
    const body = init.body && JSON.parse(init.body);
    this.sent.push({ path: p, body });
    // The answer of this moment: a slow one can be old when it comes. "lost": the service did it, no answer.
    const [status, answer] = this.answers[p] === "off" ? [0] : this.handle(p, body);
    const how = this.answers[p];
    if (typeof how === "function") await how();
    if (!status || how === "lost") throw new TypeError("network");
    return { ok: status < 300, status, json: async () => structuredClone(answer) };
  }
  posts() {
    return this.sent.filter((s) => s.body).map((s) => s.path.replace("/api/control/", "") + " " + JSON.stringify(s.body));
  }
  reads() {
    return this.sent.filter((s) => s.path === "/api/control").length;
  }
}

/** A page with the measurement dialog, the bar and the live stream. `live` false: the stream does not open. */
class Page extends Browser {
  async open(service, { live = true, ...rest } = {}) {
    service.now = () => this.now;
    service.stream = null;
    await super.open(service, { tab: "map", ...rest });
    const [measure, undo, feed] = await Promise.all(["measure", "undo", "live"].map(this.load));
    this.undo = undo;
    this.changes = 0;
    this.said = [];
    this.bus.addEventListener("session-change", () => { this.changes += 1; });
    const page = this;
    globalThis.EventSource = class {
      static CLOSED = 2;
      listeners = {};
      addEventListener(type, f) { this.listeners[type] = f; }
      close() {}
      say() { if (page.state.live) this.listeners.control({ data: "{}" }); }
      constructor() { service.stream = this; page.stream = this; }
    };
    const say = this.el("undo-say");
    const set = say.replaceChildren.bind(say);
    say.replaceChildren = (...ns) => { set(...ns); if (say.textContent && say.textContent !== this.said.at(-1)) this.said.push(say.textContent); };
    // As main.ts does it.
    undo.initUndo();
    measure.initMeasure();
    await measure.loadControl();
    feed.connect();
    if (live) this.stream.onopen();
    await flush();
    return this;
  }
  /** The service lives on the same clock, and its stream speaks at the time of a change. */
  async wait(s) {
    for (let i = 0; i < Math.round(s * 10); i++) {
      await super.wait(0.1);
      this.service.tick();
      await flush();
    }
  }
  seen(id) {
    const box = id.startsWith("undo-") ? ["undo-bar"] : ["meas-confirm-text"].includes(id) ? ["meas-confirm"] : [];
    if (/^meas-(start|yes|no|confirm|dlg-msg|confirm-text)$/.test(id) && !this.el("meas-dialog").open) return false;
    return [id, ...box].every((i) => !this.el(i).hidden);
  }
  bar() {
    return this.text("undo-text");
  }
  /** Chooses "Desk" and presses the button that goes on. */
  async start() {
    this.el("meas-open").focus();
    await this.click("meas-open");
    this.el("meas-point-text").value = "Desk";
    const label = this.el("meas-start").textContent;
    await this.click("meas-start");
    // A browser moves the focus in the event `close`, which the fake dialog does not have.
    if (!this.el("meas-dialog").open) for (const f of this.el("meas-dialog").listeners.close) f({});
    return label;
  }
  hide(hidden) {
    document.hidden = hidden;
    for (const f of document.listeners.visibilitychange) f({});
    return flush();
  }
}

const open = (root, service, opts) => new Page(root).open(service, opts);

/** Rows 1 and 9: no question, the time, the start. A screen reader hears each state once. */
async function atHome(root, ok) {
  const s = new Service();
  const b = await open(root, s);
  ok(!b.bar(), "no switch: no bar");
  ok(await b.start() === "Start", "1: at home the button says Start");
  ok(s.posts().join() === 'session {"point":"Desk","undo":true}' && !b.el("meas-dialog").open, "1: one request and no question, got " + s.posts());
  ok(b.bar() === WAIT_EN(5) && b.el("undo-btn").textContent === "Cancel", "1: the bar says " + b.bar());
  ok(document.activeElement === b.el("undo-btn"), "1: the focus is on Cancel");
  for (const n of [4, 3, 2, 1]) {
    await b.wait(1);
    ok(b.bar() === WAIT_EN(n), `1: after ${5 - n} s the bar says ${b.bar()}`);
  }
  await b.wait(1);
  ok(b.bar() === STARTS && b.el("undo-btn").getAttribute("aria-disabled") === "true", "9: at 5 s the bar says " + b.bar());
  await b.click("undo-btn");
  ok(s.posts().length === 1 && b.bar() === STARTS, "9: Cancel does nothing then: " + s.posts());
  await b.wait(2);
  ok(b.bar() === STARTED && b.changes === 1, `9: then "${b.bar()}", and the page reads the new session: ${b.changes}`);
  ok(b.said.join("|") === [WAIT_EN(5), STARTS, STARTED].join("|"), "a screen reader hears each state once, got " + b.said.join("|"));
  ok(document.activeElement === b.el("undo-btn"), "9: the focus stays on the button");
  await b.wait(11);
  ok(!b.bar() && document.activeElement === b.el("meas-open"), "9: the good news closes itself, and the focus goes back");
}

/** Row 2: the question of today, with the service that says so before or after the press. */
async function notHome(root, ok) {
  for (const left of [false, true]) {
    const s = new Service({ home: false });
    const b = await open(root, s);
    if (left) {
      // The page still believes that it is at home.
      s.home = true;
      await b.click("meas-open");
      s.home = false;
      b.el("meas-point-text").value = "Desk";
      await b.click("meas-start");
    } else ok(await b.start() === "Continue", "2: not at home the button says Continue");
    ok(b.text("meas-confirm-text").includes("at Hall") && b.text("meas-confirm-text").includes("at Desk"), "2: the question, got " + b.text("meas-confirm-text"));
    ok(s.posts().length === (left ? 1 : 0) && !b.bar(), "2: nothing starts before the answer: " + s.posts());
    await b.click("meas-yes");
    ok(s.posts().at(-1) === 'session {"point":"Desk"}' && !b.el("meas-dialog").open && !b.bar(), "2: Yes sends the request of today, got " + s.posts().at(-1));
  }
}

/** Rows 4 to 6: the cancel, a double press, a late one. */
async function cancels(root, ok) {
  let s = new Service();
  let b = await open(root, s);
  await b.start();
  await b.wait(4);
  // Two presses while the answer is slow, and a third one right after it.
  let release;
  s.answers["/api/control/cancel"] = () => new Promise((r) => { release = r; });
  b.press("undo-btn");
  b.press("undo-btn");
  await flush();
  release();
  await flush();
  await b.click("undo-btn");
  ok(s.posts().slice(1).join() === 'cancel {"id":1}', "5: a double press sends one cancel, got " + s.posts());
  ok(b.bar() === CANCELLED && b.el("undo-btn").textContent === "Close", "4: the bar says " + b.bar());
  ok(b.said.at(-1) === CANCELLED && document.activeElement === b.el("undo-btn"), "4: a screen reader hears it, and the focus stays");
  await b.wait(3);
  ok(s.sw.state === "cancelled" && b.changes === 0, "4: nothing starts: " + s.sw.state);
  await b.click("undo-btn");
  ok(!b.bar() && document.activeElement === b.el("meas-open"), "4: Close closes the bar, and the focus goes back");

  // Row 6: the page counts 1 s more, but the service has begun.
  s = new Service();
  b = await open(root, s);
  await b.start();
  await b.wait(3.5);
  s.sw.ends = b.now;
  s.startMs = 3000;
  await b.click("undo-btn");
  ok(b.bar() === LATE && b.said.at(-1) === LATE, "6: a late cancel says " + b.bar());
  await b.wait(4);
  ok(b.bar() === LATE && s.sw.state === "started" && b.changes === 1, "6: and the new measurement goes on: " + b.bar());

  // No answer: the text says so, and a new press tries again.
  s = new Service();
  b = await open(root, s);
  await b.start();
  await b.wait(1);
  s.answers["/api/control/cancel"] = "off";
  await b.click("undo-btn");
  ok(b.bar().startsWith(WAIT_EN(4) + " Not cancelled: no answer"), "4: no answer to the cancel: " + b.bar());
  delete s.answers["/api/control/cancel"];
  await b.wait(1);
  await b.click("undo-btn");
  ok(b.bar() === CANCELLED, "4: a new press cancels: " + b.bar());

  // The second press on "Start" comes when "Cancel" has the focus.
  s = new Service();
  b = await open(root, s);
  await b.start();
  await b.click("undo-btn");
  await b.wait(0.4);
  await b.click("undo-btn");
  ok(s.posts().length === 1 && b.bar() === WAIT_EN(5), "a double press on Start does not cancel, got " + s.posts());
  await b.wait(0.1);
  await b.click("undo-btn");
  ok(b.bar() === CANCELLED, "after 500 ms Cancel works: " + b.bar());
}

/** Each owner page shows the switch of another browser; without the live stream too. */
async function otherBrowsers(root, ok) {
  const ask = (s) => s.handle("/api/control/session", { point: "Desk", undo: true });
  for (const live of [true, false]) {
    const s = new Service();
    const b = await open(root, s, { live });
    b.el("meas-open").focus();
    const reads = s.reads();
    await b.wait(60);
    ok(live ? s.reads() === reads : s.reads() - reads <= 31, `an idle page asks ${s.reads() - reads} times in 60 s (live stream: ${live})`);
    ask(s);
    await b.wait(live ? 0.1 : 2);
    ok(b.bar().startsWith("Desk: the new measurement starts in "), `the page sees the switch of another browser (live stream: ${live}), got "${b.bar()}"`);
    ok(document.activeElement === b.el("meas-open"), "it does not take the focus");
    await b.click("undo-btn");
    ok(s.sw.state === "cancelled" && b.bar() === CANCELLED, "4: this page can cancel it: " + b.bar());
    // The person pressed the button here, so it has the focus when the bar closes.
    b.el("undo-btn").focus();
    await b.wait(11);
    ok(!b.bar() && document.activeElement === b.el("menu-btn"), "the bar closes and the focus is not lost: " + document.activeElement?.id);
    // The other way: another browser cancels.
    ask(s);
    await b.wait(2);
    s.handle("/api/control/cancel", { id: 2 });
    await b.wait(1);
    ok(b.bar() === CANCELLED, `4: another browser cancelled (live stream: ${live}): ${b.bar()}`);
  }
  // Row 8.
  const s = new Service();
  const b = await open(root, s);
  s.stream = null;
  s.handle("/api/control/session", { point: "Hall", undo: true });
  await b.start();
  ok(b.text("meas-dlg-msg").startsWith("Another new measurement waits") && !b.seen("meas-confirm-text") && b.bar().startsWith("Hall: "), "8: the dialog says that one waits: " + b.text("meas-dlg-msg"));
  // A guest and a reader learn nothing, and do not ask.
  const guest = await open(root, new Service({ access: "view" }), { live: false });
  const reads = guest.service.reads();
  await guest.wait(30);
  ok(guest.service.reads() === reads && !guest.bar(), "a guest page does not ask");
}

/** Rows 10, 13 and 15: what did not start stays until a person closes it, also on a page that opens later. */
async function notStarted(root, ok) {
  const words = {
    failed: "Desk: the new measurement did not start: disk full",
    no_access: "Desk: the new measurement did not start. The device that asked for it has no access now.",
    not_home: "Desk: the new measurement did not start. The device that asked for it is not in the home network now.",
  };
  for (const [end, text] of Object.entries({ ...words, unknown: "Desk: no answer yet. Look at the point that is measured now." })) {
    const s = new Service({ end });
    let b = await open(root, s);
    await b.start();
    await b.wait(60);
    ok(b.bar() === text && b.said.at(-1) === text && b.el("undo-bar").classList.contains("bad"), `${end}: the bar says "${b.bar()}"`);
    b = await open(root, s);
    ok(b.bar() === text, `${end}: a page that opens later says "${b.bar()}"`);
    await b.wait(1);
    await b.click("undo-btn");
    s.stream.say();
    await b.wait(5);
    ok(!b.bar(), `${end}: Close closes it: ${b.bar()}`);
  }
  // Good news is only for a page that saw the switch wait.
  const s = new Service();
  s.sw = { id: 9, point: "Desk", state: "started" };
  ok(!(await open(root, s)).bar(), "9: a page that opens later does not show the start");
}

/** Rows 14 and 16: a restart, a page that sleeps, a clock that is wrong, old and lost answers. */
async function edges(root, ok) {
  let s = new Service();
  let b = await open(root, s);
  await b.start();
  await b.wait(2);
  s.answers["/api/control"] = "off";
  s.sw = null;
  await b.wait(5);
  ok(b.bar() === STARTS, "14: no answer: the page waits for the service: " + b.bar());
  delete s.answers["/api/control"];
  await b.wait(2);
  ok(b.bar() === "Desk: the new measurement did not start, because linkwatch restarted.", "14: after a restart the bar says " + b.bar());

  // The page had no network: the switch started, and a later one took its place.
  s = new Service();
  b = await open(root, s);
  await b.start();
  await b.wait(2);
  s.answers["/api/control"] = "off";
  s.sw = null;
  await b.wait(20);
  delete s.answers["/api/control"];
  await b.wait(2);
  ok(!b.bar(), "14: a page without a network for 20 s does not speak of a restart: " + b.bar());

  s = new Service();
  b = await open(root, s);
  await b.start();
  await b.hide(true);
  const reads = s.reads();
  await b.wait(60);
  ok(s.reads() === reads, "16: a hidden page does not ask");
  await b.hide(false);
  ok(s.reads() === reads + 1 && b.bar() === STARTED, "16: back: the state of now, " + b.bar());

  s = new Service();
  b = await open(root, s);
  await b.start();
  await b.hide(true);
  await b.wait(60);
  s.sw = null; // A later switch without an undo took the place.
  await b.hide(false);
  ok(!b.bar(), "16: a page that slept does not speak of a restart: " + b.bar());

  s = new Service();
  b = await open(root, s);
  await b.start();
  b.clockSet = 3_600_000;
  await b.wait(2);
  ok(b.bar() === WAIT_EN(3), "a clock that changes does not change the time: " + b.bar());

  // A reading from before the request comes after its answer.
  s = new Service();
  b = await open(root, s);
  let release;
  s.answers["/api/control"] = () => new Promise((r) => { release = r; });
  void b.undo.readUndo();
  await flush();
  const old = release;
  delete s.answers["/api/control"];
  await b.start();
  old();
  await flush();
  ok(b.bar() === WAIT_EN(5), "an old answer does not hide the bar: " + b.bar());

  // The service took the request, but its answer is lost.
  s = new Service();
  b = await open(root, s);
  s.answers["/api/control/session"] = "lost";
  await b.start();
  ok(b.bar() === WAIT_EN(5) && !b.el("meas-dialog").open && s.posts().length === 1, "a lost answer: the page finds its switch: " + b.bar());
  s = new Service();
  b = await open(root, s);
  s.answers["/api/control/session"] = "off";
  await b.start();
  ok(!b.bar() && b.text("meas-dlg-msg").startsWith("Not switched: no answer") && !b.el("meas-start").disabled, "no answer and no switch: the dialog says it: " + b.text("meas-dlg-msg"));
}

/** The second click of a double click on "Start a measurement" must not press "Start". */
async function doubleClick(root, ok) {
  const s = new Service();
  const b = await open(root, s);
  await b.wait(1);
  await b.click("meas-open");
  await b.wait(0.2);
  let stopped = false;
  const click = () => {
    stopped = false;
    const ev = { type: "click", detail: 2, timeStamp: performance.now(), target: b.el("meas-start"), preventDefault() {}, stopImmediatePropagation() { stopped = true; } };
    for (const f of b.el("meas-dialog").listeners.click) if (!stopped) f(ev);
  };
  click();
  ok(stopped, "a double click opens the dialog and does not start");
  await b.wait(1);
  click();
  ok(!stopped, "a new click counts");
}

/** The words of the spec in Ukrainian, a change of the language, and the start of the page (`main.ts`). */
async function languages(root, ok) {
  const b = await open(root, new Service(), { lang: "uk" });
  ok(await b.start() === "Почати" && b.bar() === "Desk: новий замір почнеться через 5 с.", "uk: the bar says " + b.bar());
  ok(b.el("undo-btn").textContent === "Скасувати", "uk: the button");
  b.i18n.setLang("en");
  b.undo.renderUndo();
  ok(b.bar() === WAIT_EN(5), "the bar follows the language");
  const main = readFileSync(path.join(root, "src/web/ui/dist/main.js"), "utf8");
  ok(/^ {4}initUndo\(\);$/m.test(main) && /^ {8}renderUndo\(\);$/m.test(main), "main.js starts the bar and draws it again in the new language");
}

export const runUndoTests = (root, fail) =>
  runOnPages("undo", [atHome, notHome, cancels, otherBrowsers, notStarted, edges, doubleClick, languages], root, fail);
