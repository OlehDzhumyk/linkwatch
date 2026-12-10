// Review 0427b r1 f1: the Evidence panel of "Live" fills when the session list loads (the first
// page load and the 300 s refresh), with no click on a session. A new bundle shows after the
// next list load.

const tick = () => new Promise((r) => setTimeout(r, 0));

const entry = (key, onset) => ({
  key, kind: "outage", from: onset, to: onset, onset, paths: ["wlo1"], status: "written", reason: null, bytes: 10,
  over_target: false, network_caused: true, read: false, report_note: "not_made_yet", report: null,
});

/** A server with the running session `s2` and the bundle list `bundles`; counts evidence reads. */
function serve(bundles, seen) {
  globalThis.fetch = async (url) => {
    const body = url.endsWith("/api/sessions") ? { sessions: [{ id: "s2", current: true }] }
      : url.endsWith("/api/sessions/s2/evidence") ? (seen.push(url), { newer_format: null, entries: bundles }) : null;
    return { ok: body !== null, status: body ? 200 : 404, json: async () => body };
  };
}

/** Runs the checks of the panel load after the session list. */
export async function checkEvidenceLoad(ui, fail) {
  const { dom, state, i18n } = ui;
  const [site, evidence] = await Promise.all([ui.dist("site"), ui.dist("evidence")]);
  const realFetch = globalThis.fetch;
  i18n.setLang("en");
  state.selectedSession = "__live__";
  evidence.initEvidence?.();
  const body = dom.byId("evidence-body");
  body.replaceChildren();
  const seen = [];
  try {
    for (const [what, bundles, want] of [
      ["first page load", [entry("outage-a", "2026-03-01T12:00:00Z")], 1],
      ["300 s refresh with a new bundle", [entry("outage-a", "2026-03-01T12:00:00Z"), entry("outage-b", "2026-03-01T13:00:00Z")], 2],
    ]) {
      serve(bundles, seen);
      await site.loadSessions();
      for (let i = 0; i < 5; i++) await tick();
      const rows = body.querySelectorAll("li.sess-item").length;
      if (rows !== want) fail(`evidence load (${what}): the panel shows ${rows} bundle rows ("${body.textContent}"); want ${want}`);
    }
    if (seen.length !== 2) fail(`evidence load: ${seen.length} evidence reads for 2 list loads; want 2`);
  } finally {
    globalThis.fetch = realFetch;
  }
}
