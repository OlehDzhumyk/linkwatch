// Task 0487 (quality review should 2): when a day of the period has more outages than its summary
// lists, the statistics panel says that network downtime is at least the sum (EN and UK).

const tick = () => new Promise((r) => setTimeout(r, 0));

/** The answer of `GET /api/stats` with the blame `blame`. */
function stats(blame) {
  return {
    period: "week", from: "2026-03-01", to: "2026-03-07", days: { total: 7, measured: 7, incomplete: 0, not_measured: 0 },
    paths: [], outages: [], outages_more: 60, worst_hours: [], change: null, newer_skipped: 0,
    blame: { network_s: 900, observer_s: 0, inconclusive_s: 0, canary_not_healthy_s: 0, canary_unknown_s: 0, ...blame },
  };
}

/** [case, blame, EN words, UK words, words that must be absent]. */
const CASES = [
  ["lower bound", { network_s_lower_bound: true }, ["at least 15 min"], ["щонайменше 15 хв"], []],
  ["every outage listed", { network_s_lower_bound: false }, ["Network 15 min"], ["Мережа 15 хв"], ["at least", "щонайменше"]],
];

/** Runs the checks of the network downtime line of the statistics panel. */
export async function checkStatsBound(ui, fail) {
  const { dom, i18n } = ui;
  const panel = await ui.dist("stats");
  const realFetch = globalThis.fetch;
  try {
    panel.initStats();
    for (const [what, blame, en, uk, absent] of CASES) {
      globalThis.fetch = async () => ({ ok: true, status: 200, json: async () => stats(blame) });
      for (const [lang, words] of [["en", en], ["uk", uk]]) {
        i18n.setLang(lang);
        await panel.loadStats();
        for (let i = 0; i < 3; i++) await tick();
        const text = dom.byId("stats-body").textContent;
        for (const w of words) if (!text.includes(w)) fail(`stats (${lang}, ${what}): "${text}" lacks "${w}"`);
        for (const w of absent) if (text.includes(w)) fail(`stats (${lang}, ${what}): "${text}" has "${w}"`);
      }
    }
  } finally {
    globalThis.fetch = realFetch;
    i18n.setLang("en");
  }
}
