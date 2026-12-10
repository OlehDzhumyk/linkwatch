// Task 0491: a guest gets a `security` event without its detail and a `note` event without its
// text. The event line must not end in ": " and must not be blank.

function event(kind, over) {
  return { v: 1, run: "r1", seq: 1, ts: new Date().toISOString(), type: "event", kind, ...over };
}

/** [case, event, words the line has, a form it must not have]. */
const CASES = [
  ["security, guest copy", event("security", { detector: "evil_twin", severity: "medium", iface: "wlo1", detail: "" }), ["evil_twin", "wlo1"], /wlo1\s*:/],
  ["security, owner copy", event("security", { detector: "evil_twin", severity: "medium", detail: "unknown BSSID" }), ["evil_twin]: unknown BSSID"], /:\s*:/],
  ["note, guest copy", event("note", { text: "" }), ["(hidden)"], /undefined/],
];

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
}
