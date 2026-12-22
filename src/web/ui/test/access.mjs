// Task 0569: the access page (`#access`, docs/design/home-mode.md §5). The fake service below keeps
// the waiting devices and the keys, so a check reads what a person sees and what the page sends.
//
// Hard cases (written before the code). "Let in" = the button; "off" = disabled.
//
// | # | Case | The page |
// |---|---|---|
// | 1 | Two devices wait, no code typed | both in the list with "Reject"; no "Let in" in the list; the one "Let in" is off |
// | 2 | Two devices wait, the code of the second | names the second only; approve sends the `id` of the second |
// | 3 | The matched device leaves before "Let in" (the next list lacks its id) | no match, "Let in" off, text "does not wait any more"; never "nobody got access": another owner can have let it in |
// | 4 | It leaves between two lists | approve answers 404: the text says so, no match, nobody is let in, no second request |
// | 4b | "Let in" works, but the answer is lost; a second one gets 404 | the text sends the person to the list below |
// | 5 | A list that was asked for before the match lacks the device | the match stays (the list is older) |
// | 6 | The code changes after a match | no match and "Let in" off in the same event |
// | 7 | The answer for the old code comes after the change | ignored |
// | 8 | "Let in" is pressed twice | one request |
// | 8b | A revoke is pressed twice | one request |
// | 9 | match 404 or 400 | "No waiting device shows this code." |
// | 10 | approve 409 | the text names both causes (it has access already, the list is full) |
// | 11 | approve 403 | full: only the measuring computer; view: load the page again |
// | 11b | approve 403 with a cause | `not_home`: the home network and the two commands, no new sign-in; `old_sign_in`: load the page again |
// | 12 | 429 (plain text body) | "wait a minute" |
// | 13 | 401 | the sign-in page, once (`client.signInOn`) |
// | 14 | No network, or a 200 without its body | the text says so; the last list stays; the next poll clears it |
// | 15 | `K7MQ`, `k7 mq`, `k7mq-`, `o` for `0` | one match request; the service reads the letters |
// | 16 | 3, 5, 6 or 7 characters | no request |
// | 17 | A phone (own key `full`) | no "Full access"; the text says who gives it; "Revoke" for view keys and the own key only |
// | 18 | The host (own key `host`) | "Full access" is a choice, "View only" is the default and comes back after each device, also when the code changes while an approval runs |
// | 18b | "Reject" beside "Let in" while the list is older than the match | it rejects the matched device |
// | 18c | A rejected address is not blocked (a proxy on the host) | the text does not promise 10 minutes |
// | 18d | A key let other devices in | its row names them before "Revoke": they lose access too; no note without a button |
// | 18e | A device is rejected in its row, no code matched | "View only" is back; a code typed for another device stays |
// | 19 | A person revokes the own key | the request names it; the next list answers 401: the sign-in page |
// | 20 | "Revoke all" | one question, then one request; "Cancel" sends nothing; the host key stays in the list |
// | 21 | A list with 1 key (the own) and with 36 | a text for "no other device"; 36 rows |
// | 22 | No key is the own one (an old cookie, a proxy that adds the token) | the text names each cause |
// | 23 | The page is left or hidden | no request; back: one list at once |
// | 23b | The page is not sure yet if this browser has a key (task 0572) | no request for a list before the answer of `/api/home` |
// | 23c | A person ends the own key while everyone has full access (task 0572) | the page asks again who it is and goes to "Now" |
// | 24 | A guest or no key types `#access` | the view "Now", no menu entry, no request for a list |
// | 25 | A label, name or Wi-Fi name with markup | text, no element |
// | 26 | An answer with a `code` (a proxy that adds the token) | the code is not on the page |
// | 27 | Long name at 360 px; keyboard only | CSS `overflow-wrap`; native buttons, form and dialog; each button names its device |

const PHONE = { id: "id-phone", label: "Safari, iPhone", ip: "192.0.2.34", path: { iface: "wlan0", network: "home" }, age_s: 20 };
const LAPTOP = { id: "id-laptop", label: "Firefox, Windows", ip: "192.0.2.41", path: { iface: "eth0", network: null }, age_s: 65 };
const key = (name, kind, over = {}) => ({ name, kind, created: "2026-12-01", made_by: "access", label: "Firefox, Linux", last_used: "2026-12-20", own: false, ...over });
const HOST_KEY = key("host-a1b2", "host", { own: true });
const PHONE_KEY = key("phone-c3d4", "full", { own: true, label: "Chrome, Android" });
const GUEST_KEY = key("guest-e5f6", "view", { label: "Safari, iPad" });
const FULL_KEY = key("laptop-g7h8", "full");

const flush = async () => { for (let i = 0; i < 40; i++) await Promise.resolve(); };

/** The service as the page meets it. `codes`: code head → device. `answers[path]` replaces the next
 * answers: a status, or a function that gives a promise of one. */
class Service {
  constructor(keys, waiting, codes = {}) {
    Object.assign(this, { keys, waiting, codes, sent: [], answers: {}, access: "owner" });
  }
  /** How this browser got in: "everyone" is a browser without a key (task 0572). */
  home() {
    const own = this.keys.find((k) => k.own)?.kind ?? "full";
    return { state: "home", via: this.via ?? (this.access === "view" ? "view" : own), everyone: this.everyone === true };
  }
  posts(path) {
    return this.sent.filter((s) => s.path === path).map((s) => s.body);
  }
  handle(path, body) {
    switch (path) {
      case "/api/control": return [200, { enabled: true, access: this.access, known_points: [] }];
      case "/api/home": return this.access === "open" ? [401, { error: "no" }] : [200, this.home()];
      case "/api/pair": return [200, structuredClone(this.waiting)];
      case "/api/credentials": return [200, structuredClone(this.keys)];
      case "/api/pair/match": {
        const d = this.codes[body.code.toLowerCase().slice(0, 4)];
        return d ? [200, structuredClone(d)] : [404, { error: "no waiting sign-in with this code" }];
      }
      case "/api/pair/approve": return [200, { name: "guest-new", kind: body.kind }];
      case "/api/pair/reject": return [200, { rejected: true, blocked: true }];
      case "/api/credentials/revoke": return [200, { revoked: 1, everyone_stays: false }];
      default: throw new Error("unexpected request " + path);
    }
  }
  async fetch(path, init = {}) {
    const body = init.body && JSON.parse(init.body);
    this.sent.push({ path, body });
    let [status, answer] = this.handle(path, body);
    const other = this.answers[path];
    if (other !== undefined) {
      const o = typeof other === "function" ? await other() : other;
      if (o === 0) throw new TypeError("network");
      if (Array.isArray(o)) [status, answer] = o;
      else if (o) [status, answer] = [o, { error: "server text " + o }];
    }
    return { ok: status === 200, status, json: async () => { if (answer === undefined) throw new SyntaxError(); return answer; } };
  }
}

/** The page in a browser: what a person does, and what a person can see. */
class Page {
  constructor(ui, access) {
    Object.assign(this, { ui, access, timers: [] });
    this.el = (id) => ui.dom.byId(id);
  }
  async open(service) {
    await this.leave();
    this.service = service;
    globalThis.fetch = (u, i) => service.fetch(u, i);
    this.ui.state.control = { enabled: true, access: "owner", known_points: [] };
    Object.assign(this.ui.state, { home: service.home(), homeKnown: true });
    this.ui.state.tab = "access";
    this.access.syncAccess();
    await flush();
  }
  async leave() {
    this.ui.state.tab = "now";
    document.hidden = false;
    this.access.syncAccess();
    await flush();
  }
  /** The next poll. */
  async wait() {
    for (const f of this.timers.splice(0)) f();
    await flush();
  }
  async type(code) {
    this.el("acc-code").value = code;
    for (const f of this.el("acc-code").listeners.input) f({});
    await flush();
  }
  /** A disabled button does nothing, as in a browser. A submit button sends its form. */
  press(b) {
    if (!b || b.disabled) return false;
    if (b.id === "acc-let-in") for (const f of this.el("acc-form").listeners.submit) f({ preventDefault() {} });
    else for (const f of b.listeners.click ?? []) f({ target: b });
    return true;
  }
  async click(b) {
    const done = this.press(b);
    await flush();
    return done;
  }
  text(id) {
    return this.el(id).hidden ? "" : this.el(id).textContent;
  }
  rows(id) {
    return this.el(id).querySelectorAll("li");
  }
  buttons(id) {
    return this.el(id).querySelectorAll("button");
  }
  get letInOn() {
    return !this.el("acc-let-in").disabled;
  }
}

/** An answer that the test releases later. */
function late() {
  let release;
  const wait = new Promise((r) => { release = r; });
  return { wait: () => wait, release };
}

/** Rows 1, 2: two devices wait. */
async function twoDevices(p, ok) {
  const s = new Service([HOST_KEY], [PHONE, LAPTOP], { k7mq: PHONE, "9xzz": LAPTOP });
  await p.open(s);
  ok(p.rows("acc-waiting").length === 2, "1: both devices are in the list");
  ok(p.buttons("acc-waiting").map((b) => b.textContent).join() === "Reject,Reject", "1: each row has only Reject");
  ok(p.rows("acc-waiting")[0].textContent.includes("192.0.2.34, Wi-Fi home, waits 20 s"), "1: a row names address, network and time");
  ok(!p.letInOn && !(await p.click(p.el("acc-let-in"))) && !s.posts("/api/pair/approve").length, "1: Let in is off before a code");
  for (const f of p.el("acc-form").listeners.submit) f({ preventDefault() {} });
  await flush();
  ok(!s.posts("/api/pair/approve").length, "1: Enter without a match lets nobody in");
  await p.type("9xzz");
  ok(p.letInOn && p.text("acc-match").includes("Firefox, Windows, 192.0.2.41") && !p.text("acc-match").includes("iPhone"), "2: the match names the second device only");
  await p.click(p.el("acc-let-in"));
  ok(JSON.stringify(s.posts("/api/pair/approve")) === '[{"code":"9xzz","kind":"view","id":"id-laptop"}]', "2: approve sends the id of the match");
  ok(p.text("acc-result").includes("Firefox, Windows") && p.el("acc-code").value === "" && !p.letInOn, "2: the result names it; the code is gone");
  ok(document.activeElement === p.el("acc-result"), "2: the focus goes to the result");
}

/** Rows 3, 4, 5: the matched device leaves. */
async function deviceLeaves(p, ok) {
  let s = new Service([HOST_KEY], [PHONE, LAPTOP], { k7mq: PHONE });
  await p.open(s);
  await p.type("k7mq");
  s.waiting = [LAPTOP];
  await p.wait();
  ok(!p.letInOn && !p.text("acc-match") && p.text("acc-error").includes("does not wait any more"), "3: a device that left takes the match along");
  ok(!/nobody/i.test(p.text("acc-error")) && p.text("acc-error").includes("If it has access, you see it in the list below"), "3: another owner can have let it in, got " + p.text("acc-error"));

  s = new Service([HOST_KEY], [PHONE, LAPTOP], { k7mq: PHONE });
  await p.open(s);
  await p.type("k7mq");
  s.answers["/api/pair/approve"] = 404;
  await p.click(p.el("acc-let-in"));
  ok(!p.letInOn && p.text("acc-error").includes("does not wait any more") && !p.text("acc-result"), "4: approve 404 says so, no match");
  ok(s.posts("/api/pair/approve").length === 1, "4: no second approve for another device");

  s = new Service([HOST_KEY], [PHONE], { k7mq: PHONE });
  await p.open(s);
  await p.type("k7mq");
  s.answers = { "/api/pair/approve": 0, "/api/pair": 0 };
  await p.click(p.el("acc-let-in"));
  s.answers["/api/pair/approve"] = 404;
  await p.click(p.el("acc-let-in"));
  ok(s.posts("/api/pair/approve").length === 2 && !/nobody/i.test(p.text("acc-error")) && p.text("acc-error").includes("If it has access"), "4b: a 404 after a lost answer, got " + p.text("acc-error"));

  s = new Service([HOST_KEY], [LAPTOP], { k7mq: PHONE });
  await p.open(s);
  const old = late();
  s.answers["/api/pair"] = old.wait;
  const poll = p.wait();
  await poll;
  await p.type("k7mq");
  old.release([200, [LAPTOP]]);
  await flush();
  ok(p.letInOn, "5: a list from before the match does not end it");
}

/** Rows 6, 7, 8, 15, 16: the code field. */
async function codeField(p, ok) {
  const s = new Service([HOST_KEY], [PHONE, LAPTOP], { k7mq: PHONE, "9xzz": LAPTOP });
  await p.open(s);
  await p.type("k7mq");
  p.el("acc-code").value = "k7m";
  for (const f of p.el("acc-code").listeners.input) f({});
  ok(!p.letInOn && !p.text("acc-match"), "6: a changed code ends the match in the same event");

  const old = late();
  s.answers["/api/pair/match"] = old.wait;
  await p.type("k7mq");
  delete s.answers["/api/pair/match"];
  await p.type("9xz");
  old.release(null);
  await flush();
  ok(!p.letInOn && !p.text("acc-match"), "7: a late answer for the old code is ignored");
  await p.type("9xzz");
  p.el("acc-code").value = "k7mq"; // no input event
  await p.click(p.el("acc-let-in"));
  ok(!s.posts("/api/pair/approve").length, "6: a match counts only for its own code");
  p.el("acc-code").value = "9xzz";
  const slow = late();
  s.answers["/api/pair/approve"] = slow.wait;
  p.press(p.el("acc-let-in"));
  p.press(p.el("acc-let-in"));
  for (const f of p.el("acc-form").listeners.submit) f({ preventDefault() {} });
  slow.release(null);
  await flush();
  ok(s.posts("/api/pair/approve").length === 1, "8: two presses send one request");

  for (const [typed, sent] of [["K7MQ", "K7MQ"], ["k7 mq", "k7mq"], ["k7mq-", "k7mq"], ["komq", "komq"], ["k7mq-2xfp", "k7mq2xfp"]]) {
    s.sent.length = 0;
    await p.type(typed);
    ok(s.posts("/api/pair/match").map((b) => b.code).join() === sent, `15: "${typed}" asks for "${sent}" once`);
  }
  for (const typed of ["k7m", "k7mq2", "k7mq2x", "k7mq2xf", ""]) {
    s.sent.length = 0;
    await p.type(typed);
    ok(!s.posts("/api/pair/match").length && !p.letInOn, `16: "${typed}" asks nothing`);
  }
}

/** Rows 9 to 14: refusals and a lost network. [row, path, answer, words of the message]. */
const REFUSALS = [
  ["9", "/api/pair/match", 404, "No waiting device shows this code."],
  ["9", "/api/pair/match", 400, "No waiting device shows this code."],
  ["12", "/api/pair/match", [429, undefined], "Wait a minute"],
  ["14", "/api/pair/match", 0, "No answer from linkwatch"],
  ["10", "/api/pair/approve", 409, "has access already, or the list of devices is full"],
  ["11", "/api/pair/approve", 403, "This browser cannot let a device in now. Load this page again"],
  ["11b", "/api/pair/approve", [403, { error: "x", code: "not_home" }], "does not see this device in your home network now"],
  ["11b", "/api/pair/approve", [403, { error: "x", code: "not_home" }], "sudo linkwatch web approve <code> --view"],
  ["11b", "/api/pair/approve", [403, { error: "x", code: "not_home" }], "sudo linkwatch web open"],
  ["11b", "/api/pair/approve", [403, { error: "x", code: "old_sign_in" }], "Load this page again"],
  ["11b", "/api/pair/approve", [403, { error: "x", code: "toString" }], "Load this page again"],
  ["12", "/api/pair/approve", [429, undefined], "Wait a minute"],
  ["14", "/api/pair/approve", 0, "the action can have worked"],
  ["13", "/api/pair/approve", 401, "not signed in"],
  ["14", "/api/pair/approve", [200, undefined], "the action can have worked"],
];
async function refusals(p, ok) {
  for (const [row, path, answer, words] of REFUSALS) {
    const s = new Service([HOST_KEY], [PHONE, LAPTOP], { k7mq: PHONE });
    await p.open(s);
    s.answers[path] = answer;
    await p.type("k7mq");
    if (path.endsWith("approve")) await p.click(p.el("acc-let-in"));
    ok(p.text("acc-error").includes(words) && !p.text("acc-result"), `${row}: ${path} ${JSON.stringify(answer)} says "${words}", got "${p.text("acc-error")}"`);
    ok(!/nobody/i.test(p.text("acc-error")), `${row}: ${path} ${JSON.stringify(answer)} does not say who has access`);
    if (answer[1]?.code === "not_home") ok(!/sign in again/i.test(p.text("acc-error")), "11b: a new sign-in does not help");
  }
  const s = new Service([HOST_KEY], [PHONE, LAPTOP], { k7mq: PHONE });
  await p.open(s);
  await p.type("k7mq");
  p.el("acc-full").checked = true;
  s.answers["/api/pair/approve"] = 403;
  await p.click(p.el("acc-let-in"));
  ok(p.text("acc-error") === "Only the measuring computer gives full access.", "11: a refused full access says who gives it");

  await p.open(s);
  s.answers = { "/api/pair": 0, "/api/credentials": 0, "/api/pair/match": 0 };
  await p.wait();
  await p.type("k7mq");
  ok(p.rows("acc-waiting").length === 2 && p.rows("acc-keys").length === 1 && p.text("acc-error").includes("No answer"), "14: the last lists stay without a network");
  s.answers = {};
  await p.wait();
  ok(!p.text("acc-error") && p.letInOn, "14: the next poll clears the message and asks for the code again");
}

/** Rows 17, 18: what each browser can give and revoke. */
async function rights(p, ok) {
  const devices = [GUEST_KEY, FULL_KEY];
  const labels = () => p.buttons("acc-keys").map((b) => b.getAttribute("aria-label")).join("|");
  let s = new Service([...devices, PHONE_KEY], [PHONE], { k7mq: PHONE });
  await p.open(s);
  ok(p.el("acc-kind").hidden && !p.el("acc-only-host").hidden && p.el("acc-let-in").textContent === "Let in for viewing", "17: a phone has no full access");
  ok(p.el("acc-host").hidden, "17: a phone has no Revoke all and no End old sign-ins");
  ok(labels() === "Sign out: This device, phone-c3d4|Revoke: Safari, iPad, guest-e5f6", "17: a phone revokes view keys and its own, got " + labels());
  p.el("acc-full").checked = true;
  await p.type("k7mq");
  await p.click(p.el("acc-let-in"));
  ok(s.posts("/api/pair/approve")[0]?.kind === "view", "17: a phone always asks for view access");

  s = new Service([...devices, HOST_KEY], [PHONE], { k7mq: PHONE });
  await p.open(s);
  ok(!p.el("acc-kind").hidden && p.el("acc-only-host").hidden && !p.el("acc-host").hidden, "18: the host has the choice and its two buttons");
  ok(p.el("acc-view").checked && p.rows("acc-keys")[0].textContent.includes("This computer"), "18: View only is the default; the own key is first");
  ok(labels() === "Revoke: Safari, iPad, guest-e5f6|Revoke: Firefox, Linux, laptop-g7h8", "18: the host revokes the others, got " + labels());
  ok(p.buttons("acc-reject").length === 1 && !p.buttons("acc-waiting").length, "18: one device has its Reject beside Let in");
  await p.type("k7mq");
  p.el("acc-full").checked = true;
  await p.click(p.el("acc-let-in"));
  ok(s.posts("/api/pair/approve")[0]?.kind === "full" && p.el("acc-view").checked, "18: full access goes out once, then View only is back");
  await fullAccessOnce(p, ok);
  // A host key of another browser does not make this phone the host.
  await p.open(new Service([key("host-a1b2", "host"), PHONE_KEY], [PHONE]));
  ok(p.el("acc-kind").hidden && p.el("acc-host").hidden, "18: a host key of another browser gives nothing here");
}

/** Row 18: "Full access" counts for the device that it was selected for. */
async function fullAccessOnce(p, ok) {
  const full = () => { p.el("acc-full").checked = true; };
  const s = new Service([HOST_KEY], [PHONE, LAPTOP], { k7mq: PHONE, "9xzz": LAPTOP });
  await p.open(s);
  full();
  await p.type("k7mq");
  ok(p.el("acc-full").checked, "18: a choice before the first code stays");
  await p.type("9xzz");
  ok(p.el("acc-view").checked && !p.el("acc-full").checked, "18: a match for another device is View only");
  full();
  await p.type("9xz");
  await p.type("9xzz");
  ok(p.el("acc-full").checked, "18: the same device keeps the choice");
  const slow = late();
  s.answers["/api/pair/approve"] = slow.wait;
  p.press(p.el("acc-let-in"));
  await p.type("k7mq");
  slow.release(null);
  await flush();
  await p.click(p.el("acc-let-in"));
  ok(s.posts("/api/pair/approve").map((b) => b.id + " " + b.kind).join() === "id-laptop full,id-phone view", "18: a code typed during an approval gets View only");
}

/** Row 18b: the list is older than the match. Row 18c: an address that is not blocked. */
async function rejectBesideLetIn(p, ok) {
  const s = new Service([HOST_KEY], [PHONE], { "9xzz": LAPTOP });
  await p.open(s);
  await p.type("9xzz");
  s.answers["/api/pair/reject"] = [200, { rejected: true, blocked: false }];
  const [button] = p.buttons("acc-reject");
  ok(button.getAttribute("aria-label").includes("Firefox, Windows"), "18b: Reject names the matched device");
  await p.click(button);
  ok(JSON.stringify(s.posts("/api/pair/reject")) === '[{"id":"id-laptop"}]', "18b: Reject sends the id of the match");
  ok(p.text("acc-result").includes("Firefox, Windows") && !p.text("acc-result").includes("10 minutes"), "18c: no block, no 10 minutes");
}

/** Row 18e: a reject in a row, while no code matched. */
async function rejectWithoutMatch(p, ok) {
  const s = new Service([HOST_KEY], [PHONE, LAPTOP], { "9xzz": LAPTOP });
  await p.open(s);
  p.el("acc-full").checked = true;
  const slow = late();
  s.answers["/api/pair/reject"] = slow.wait;
  p.press(p.buttons("acc-waiting")[0]);
  // The next list has only the other device, and a person starts to type its code.
  s.waiting = [LAPTOP];
  await p.wait();
  await p.type("9xz");
  slow.release(null);
  await flush();
  ok(s.posts("/api/pair/reject").length === 1 && p.el("acc-code").value === "9xz", "18e: the code for the other device stays");
  ok(p.el("acc-view").checked && !p.el("acc-full").checked, "18e: View only is back after a reject");
}

async function rejects(p, ok) {
  const s = new Service([HOST_KEY], [PHONE, LAPTOP], { k7mq: PHONE });
  await p.open(s);
  await p.type("k7mq");
  s.waiting = [PHONE];
  await p.click(p.buttons("acc-waiting")[1]);
  ok(JSON.stringify(s.posts("/api/pair/reject")) === '[{"id":"id-laptop"}]' && p.text("acc-result").includes("Firefox, Windows") && p.text("acc-result").includes("10 minutes"), "reject: sends the id of its row");
  ok(p.letInOn, "reject: the match of another device stays");
  s.waiting = [];
  await p.click(p.buttons("acc-reject")[0]);
  ok(!p.letInOn && p.el("acc-code").value === "" && p.el("acc-form").hidden, "reject: the matched device takes its code along");
}

/** Rows 19 to 22: the list of keys. */
async function keyList(p, ok) {
  let s = new Service([PHONE_KEY], []);
  await p.open(s);
  ok(p.text("acc-keys-note") === "No other device has access." && p.text("acc-req-title") === "No device asks for access", "21: a list with the own key only");
  s.answers["/api/credentials"] = 401;
  await p.click(p.buttons("acc-keys")[0]);
  ok(JSON.stringify(s.posts("/api/credentials/revoke")) === '[{"name":"phone-c3d4"}]' && p.text("acc-keys-error").includes("not signed in"), "19: the own key ends by its name; the next list says that the sign-in is over");

  s = new Service([HOST_KEY, GUEST_KEY], []);
  await p.open(s);
  await p.click(p.el("acc-all"));
  ok(p.el("acc-all-dialog").open && !s.posts("/api/credentials/revoke").length, "20: Revoke all asks first");
  await p.click(p.el("acc-all-no"));
  ok(!p.el("acc-all-dialog").open && !s.posts("/api/credentials/revoke").length, "20: Cancel sends nothing");
  await p.click(p.el("acc-all"));
  s.keys = [HOST_KEY];
  await p.click(p.el("acc-all-yes"));
  ok(JSON.stringify(s.posts("/api/credentials/revoke")) === '[{"all":true}]' && !p.el("acc-all-dialog").open, "20: one question, one request");
  ok(p.rows("acc-keys").length === 1 && p.text("acc-keys").includes("This computer") && p.text("acc-keys-result").includes("lost their access: 1"), "20: the host key stays");
  ok(!p.text("acc-keys-result").includes("everyone on the home network"), "20: nothing about home mode when its choice ended too");
  await p.click(p.el("acc-old"));
  ok(JSON.stringify(s.posts("/api/credentials/revoke")[1]) === '{"old_sign_ins":true}', "20: End old sign-ins sends its own request");

  s = new Service([HOST_KEY, GUEST_KEY], []);
  await p.open(s);
  s.answers["/api/credentials/revoke"] = () => [200, { revoked: 2, everyone_stays: true }];
  await p.click(p.el("acc-all"));
  await p.click(p.el("acc-all-yes"));
  ok(p.text("acc-keys-result").includes("lost their access: 2") && p.text("acc-keys-result").includes("sudo linkwatch web home everyone off"), "20: the keys ended, but full access for everyone did not: both are said");

  await p.open(new Service([HOST_KEY, ...Array.from({ length: 35 }, (_, i) => key("guest-" + i, "view"))], []));
  ok(p.rows("acc-keys").length === 36 && p.buttons("acc-keys").length === 35, "21: 36 keys");
  for (const [status, words] of [[403, "may not revoke"], [404, "no access any more"], [0, "can have worked"]]) {
    p.service.answers["/api/credentials/revoke"] = status;
    await p.click(p.buttons("acc-keys")[0]);
    ok(p.text("acc-keys-error").includes(words), `21: revoke ${status} says "${words}"`);
  }
  const slow = late();
  p.service.answers["/api/credentials/revoke"] = slow.wait;
  p.service.sent.length = 0;
  const [revoke] = p.buttons("acc-keys");
  // Two clicks before the page draws the disabled button again.
  for (let i = 0; i < 2; i++) for (const f of revoke.listeners.click) f({});
  slow.release(null);
  await flush();
  ok(p.service.posts("/api/credentials/revoke").length === 1, "8b: two presses send one revoke");

  await p.open(new Service([HOST_KEY, FULL_KEY, { ...GUEST_KEY, approved_by: FULL_KEY.name }], []));
  const [, full, guest] = p.rows("acc-keys").map((r) => r.textContent);
  ok(full.includes("If you end this access, these devices lose access too: Safari, iPad (guest-e5f6)") && !guest.includes("lose access"), "18d: the row names the devices that it let in, got " + full);
  await p.open(new Service([PHONE_KEY, FULL_KEY, { ...GUEST_KEY, approved_by: FULL_KEY.name }], []));
  ok(!p.text("acc-keys").includes("lose access"), "18d: a phone sees no note on a key that it cannot revoke");
  await p.open(new Service([GUEST_KEY], []));
  const note = p.text("acc-keys-note");
  ok(["an old sign-in", "a proxy signs it in", "list is full"].every((w) => note.includes(w)) && p.el("acc-kind").hidden, "22: no own key: each cause, got " + note);
}

/** Rows 23, 24: when the page asks, and for whom. */
async function visibility(p, ok) {
  const s = new Service([HOST_KEY], [PHONE], { k7mq: PHONE });
  await p.open(s);
  const see = (hidden) => { document.hidden = hidden; for (const f of document.listeners.visibilitychange) f({}); };
  see(true);
  s.sent.length = 0;
  await p.wait();
  ok(!s.sent.length, "23: a hidden page asks nothing");
  see(false);
  await flush();
  ok(s.sent.length === 2, "23: a page that is back asks once for each list, got " + s.sent.length);
  await p.type("k7mq");
  await p.leave();
  s.sent.length = 0;
  await p.wait();
  ok(!s.sent.length && !p.rows("acc-keys").length && !p.rows("acc-waiting").length && !p.letInOn && !p.el("acc-code").value, "23: a page that is left asks nothing and keeps nothing");

  const { state } = p.ui;
  const { bus } = await p.ui.dist("state");
  const went = [];
  bus.addEventListener("switch-tab", (ev) => went.push(ev.detail));
  for (const [access, menu] of [["view", false], ["open", false], ["owner", true]]) {
    s.access = access;
    s.sent.length = 0;
    went.length = 0;
    Object.assign(state, { control: null, home: null, homeKnown: false });
    state.tab = "access";
    p.access.syncAccess();
    await flush();
    const lists = s.sent.filter((r) => !["/api/control", "/api/home"].includes(r.path)).length;
    ok(!p.el("menu-access-link").hidden === menu, `24: the menu entry for "${access}"`);
    ok((lists > 0) === menu, `24: "${access}" asks for ${lists} lists`);
    ok((went.join() === "now") === !menu && p.access.allowedTab("access") === (menu ? "access" : "now"), `24: "#access" for "${access}"`);
    await p.leave();
  }
}

/** Rows 23b, 23c: "full access for everyone" gives no right to the lists (task 0572). */
async function withoutKey(p, ok) {
  const { state } = p.ui;
  const lists = (s) => s.sent.filter((r) => /pair|credentials$/.test(r.path)).length;
  const s = new Service([HOST_KEY], [PHONE]);
  await p.open(s);
  await p.leave();
  const slow = late();
  s.answers["/api/home"] = slow.wait;
  s.sent.length = 0;
  Object.assign(state, { home: null, homeKnown: false, tab: "access" });
  p.access.syncAccess();
  await flush();
  ok(!lists(s), "23b: no list before the page knows how this browser got in");
  slow.release(null);
  await flush();
  ok(lists(s) === 2, "23b: then both lists, got " + lists(s));

  const phone = new Service([PHONE_KEY, GUEST_KEY], []);
  phone.everyone = true;
  await p.open(phone);
  p.access.renderAccess();
  ok(p.text("acc-everyone") === "Everyone on this network has full access. A device whose access you revoke still gets in here.", "23c: the page says what a revoke does not do, got " + p.text("acc-everyone"));
  phone.via = "everyone";
  phone.sent.length = 0;
  await p.click(p.buttons("acc-keys")[0]);
  ok(phone.posts("/api/credentials/revoke").length === 1 && !lists(phone) && p.access.allowedTab("access") === "now" && p.el("menu-access-link").hidden, "23c: after the end of the own key: no list, no access page");
}

/** Rows 25, 26: values from a device are text; a code in an answer stays out of the page. */
async function values(p, ok) {
  const evil = "<img src=x onerror=alert(1)>";
  const bad = { ...PHONE, label: evil, path: { iface: "wlan0", network: evil }, code: "k7mq-2xfp" };
  await p.open(new Service([HOST_KEY, key(evil, "view", { label: evil })], [bad, LAPTOP], { k7mq: bad }));
  await p.type("k7mq");
  const page = ["acc-waiting", "acc-match", "acc-keys"].map((id) => p.el(id));
  ok(page.every((e) => e.textContent.includes(evil) && !e.querySelectorAll("img").length), "25: markup from a device is text");
  const all = page.flatMap((e) => [e, ...e.all()]).flatMap((e) => [e.textContent, ...e.attributes.map((a) => a.value)]).join(" ");
  ok(!/2xfp|k7mq/.test(all), "26: a code in an answer is not on the page");
  await p.open(new Service([HOST_KEY], [{ ...PHONE, label: null, path: null }]));
  ok(p.rows("acc-waiting")[0].textContent.startsWith("Unknown browser192.0.2.34, waits"), "25: no label and no path");
}

/** The counted titles and the change of the language on an open page. */
async function languages(p, ok) {
  const { setLang } = p.ui.i18n;
  const many = (n) => Array.from({ length: n }, (_, i) => ({ ...PHONE, id: "id-" + i }));
  try {
    setLang("uk");
    for (const [n, want] of [[1, "Новий пристрій просить доступ"], [2, "2 пристрої просять доступ"], [5, "5 пристроїв просять доступ"]]) {
      await p.open(new Service([HOST_KEY], many(n)));
      ok(p.text("acc-req-title") === want, `title for ${n}: "${p.text("acc-req-title")}"`);
    }
    await p.type("zzzz");
    ok(p.text("acc-error").startsWith("Жоден пристрій"), "a message in Ukrainian");
    const s = new Service([PHONE_KEY], [PHONE], { k7mq: PHONE });
    s.answers["/api/pair/approve"] = [403, { error: "x", code: "not_home" }];
    await p.open(s);
    await p.type("k7mq");
    await p.click(p.el("acc-let-in"));
    ok(p.text("acc-error").includes("у вашій домашній мережі") && p.text("acc-error").includes("sudo linkwatch web open"), "11b: not at home in Ukrainian");
    await p.type("zzzz");
    setLang("en");
    p.access.renderAccess();
    ok(p.text("acc-error").startsWith("No waiting device"), "an open message follows the language");
  } finally {
    setLang("en");
  }
}

export async function runAccessTests(ui, fail) {
  const keep = { fetch: globalThis.fetch, location: globalThis.location, setTimeout: globalThis.setTimeout };
  const { control, tab, home, homeKnown } = ui.state;
  const access = await ui.dist("access");
  const page = new Page(ui, access);
  globalThis.location = { pathname: "/signin", hash: "", search: "", replace() {}, assign() {} };
  // Only the poll waits 3 s: the test runs it by hand.
  globalThis.setTimeout = (f, ms) => (ms === 3000 ? page.timers.push(f) : keep.setTimeout(f, ms));
  access.initAccess();
  for (const check of [twoDevices, deviceLeaves, codeField, refusals, rights, rejects, rejectBesideLetIn, rejectWithoutMatch, keyList, visibility, withoutKey, values, languages]) {
    try {
      await check(page, (good, what) => { if (!good) fail(`access page (${check.name}): ${what}`); });
    } catch (e) {
      fail(`access page: ${check.name} threw: ${e.stack}`);
    }
  }
  await page.leave();
  Object.assign(globalThis, keep);
  Object.assign(ui.state, { control, tab, home, homeKnown });
}
