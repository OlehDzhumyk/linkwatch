// Task 0440: an open tab goes to the sign-in page when the server answers 401 (the token was
// changed), and the texts about control name that page. Run by `views.mjs`.

const tick = () => new Promise((r) => setTimeout(r, 0));

/** A server that answers every request with `status`; a 200 body has the keys the client asks for. */
function answer(status) {
  const body = { ifaces: {}, enabled: false, session: "s2" };
  globalThis.fetch = async () => ({ ok: status === 200, status, json: async () => (status === 200 ? body : null) });
}

/** The address of the tab; returns the list of the addresses the page sends the browser to. */
function openTab(pathname, hash = "", search = "") {
  const sent = [];
  globalThis.location = { pathname, hash, search, replace: (u) => sent.push(u), assign: (u) => sent.push(u) };
  return sent;
}

/** The open tab: the status poll of `live.js` meets a 401. */
async function checkOpenTab(ui, fail) {
  // The query holds a wrong or old token in `view = "open"`: it must not be copied.
  const sent = openTab("/index.html", "#sessions/s1", "?token=made-up-token");
  answer(401);
  await ui.live.loadStatus();
  await ui.live.loadStatus();
  await tick();
  const want = "/signin?next=" + encodeURIComponent("/index.html#sessions/s1");
  if (sent.join(" ") !== want) fail(`sign-in: after a 401 on /api/status the browser goes to "${sent.join(" ")}"; want "${want}" once`);
}

/** [what, tab path, status, request, number of redirects]. A fresh client module for each row:
 * one page asks to leave only once. */
const CASES = [
  ["a 403 (Host check) on a read", "/", 403, (c) => c.fetchStatus(), 0],
  ["a 403 (cross origin) on a switch", "/", 403, (c) => c.postSession({}), 0],
  ["a 503 on a read", "/", 503, (c) => c.fetchStatus(), 0],
  ["a 401 while /signin is open", "/signin", 401, (c) => c.fetchStatus(), 0],
  ["a 401 on the first load of the limits", "/", 401, (c) => c.fetchLimits(), 1],
  ["a 401 on a switch (read-only view)", "/", 401, (c) => c.postSession({}), 1],
  // The page first asks what it may still read (`view = "open"`): home.mjs, case 26.
  ["a 401 on a list of the access page", "/", 401, (c) => c.fetchWaiting(), 0],
  ["a 401 after a revoke of the own key", "/", 401, (c) => c.postRevoke({ name: "phone-k7mq" }), 1],
  ["a 403 on a revoke", "/", 403, (c) => c.postRevoke({ name: "phone-k7mq" }), 0],
  ["a 200 read in the read-only view", "/", 200, (c) => c.fetchControl(), 0],
];

async function checkStatuses(ui, fail) {
  let n = 0;
  for (const [what, pathname, status, ask, want] of CASES) {
    const client = await ui.dist("client", ++n);
    const sent = openTab(pathname);
    answer(status);
    await ask(client);
    if (sent.length !== want) fail(`sign-in: ${what} sends the browser away ${sent.length} times; want ${want}`);
  }
}

/** [case, `/api/control` answer, words the menu line must have, words it must not have]. The menu
 * says "make a token" only for the `no_token` code (task 0444). */
const MENU_ROWS = [
  ["read-only", { enabled: false, off: "read_only" }, ["/signin", "sudo linkwatch web token"], ["--new", "?token=", "linkwatch check"]],
  ["server without the code", { enabled: false, reason: "x" }, ["/signin"], ["--new", "linkwatch check"]],
  ["no token", { enabled: false, off: "no_token" }, ["sudo linkwatch web token --new"], ["/signin", "linkwatch check"]],
  ["bad token file", { enabled: false, off: "bad_token_file" }, ["sudo linkwatch check"], ["--new", "/signin"]],
  ["no measurement", { enabled: false, off: "unavailable" }, [], ["--new", "/signin", "linkwatch check"]],
];

/** The ⋯ menu line follows the `off` code. */
function checkMenuText(ui, fail) {
  const { dom, state } = ui;
  for (const [what, control, has, lacks] of MENU_ROWS) {
    state.control = control;
    for (const lang of ["en", "uk"]) {
      ui.i18n.setLang(lang);
      ui.cards.renderHeader();
      const text = dom.byId("menu-access").textContent;
      const ok = text !== "" && has.every((w) => text.includes(w)) && !lacks.some((w) => text.includes(w));
      if (!ok) fail(`sign-in: the menu text for ${what} (${lang}) is "${text}"`);
    }
  }
  ui.i18n.setLang("en");
}

export async function runSignInTests(ui, fail) {
  const { fetch, location } = globalThis;
  checkMenuText(ui, fail);
  await checkOpenTab(ui, fail);
  await checkStatuses(ui, fail);
  Object.assign(globalThis, { fetch, location });
}
