// The start check card of the Now view (task 0419, docs/design/first-run.md §4). It formats
// `status.first_run` and the live report and decides nothing: the server gives the level, the
// report gives the numbers. The texts of `check` are English (`lang="en"`) and go in as text.

import type { CheckLevel } from "./api/CheckLevel.js";
import type { FirstRun } from "./api/FirstRun.js";
import type { IfaceStatus } from "./api/IfaceStatus.js";
import type { ReportResponse } from "./api/ReportResponse.js";
import type { StartCheckItem } from "./api/StartCheckItem.js";
import type { StartCheckLine } from "./api/StartCheckLine.js";
import type { StatusResponse } from "./api/StatusResponse.js";
import { postStartCheck } from "./client.js";
import { byId, el, patch } from "./dom.js";
import { fmtDur, fmtTimeShort, ms } from "./format.js";
import { type MsgKey, t } from "./i18n.js";
import { bus, isStale, state } from "./state.js";
import { printedDbm } from "./status.js";

/** The device command of `docs/INSTALL.md` §5; a command is not translated. */
const CHECK_COMMAND = "sudo -u linkwatch linkwatch --config /etc/linkwatch/linkwatch.toml check";
/** `localStorage` key of "Hide": it holds the `baseline_at` of the hidden service start. */
const HIDDEN_KEY = "lw-first-run-hidden";
/** While a check runs, ask for the status this often: a check ends in about 10 s, and the usual
 * status poll comes only every 30 s. */
const RUNNING_POLL_MS = 5000;

const LEVEL_TEXT: { readonly [K in CheckLevel]: MsgKey } = {
  go: "first_run.go",
  go_with_caveats: "first_run.caveats",
  no_go: "first_run.no_go",
};

/** The start hidden in this page; it also works when the browser has no storage. */
let hiddenAt: string | null = null;
/** After a 429: the button waits until this time. */
let waitUntilMs = 0;
let posting = false;
let runningPoll: ReturnType<typeof setTimeout> | null = null;

function isHidden(fr: FirstRun): boolean {
  if (hiddenAt === fr.baseline_at) return true;
  try {
    return localStorage.getItem(HIDDEN_KEY) === fr.baseline_at;
  } catch {
    return false;
  }
}

function hide(): void {
  const at = state.status?.first_run?.baseline_at;
  if (!at) return;
  hiddenAt = at;
  try {
    localStorage.setItem(HIDDEN_KEY, at);
  } catch {
    /* storage may be unavailable */
  }
  renderFirstRun();
}

function countDown(): void {
  setTimeout(() => {
    renderFirstRun();
    if (Date.now() < waitUntilMs) countDown();
  }, 1000);
}

async function checkAgain(): Promise<void> {
  posting = true;
  renderFirstRun();
  const waitS = await postStartCheck();
  posting = false;
  if (waitS === null) {
    bus.dispatchEvent(new Event("status-wanted"));
  } else {
    waitUntilMs = Date.now() + waitS * 1000;
    countDown();
  }
  renderFirstRun();
}

function pollRunning(): void {
  if (runningPoll) return;
  runningPoll = setTimeout(() => {
    runningPoll = null;
    bus.dispatchEvent(new Event("status-wanted"));
  }, RUNNING_POLL_MS);
}

/** A translated line around one English value of `check`. */
function labelled(key: MsgKey, value: string): HTMLElement {
  const [before = "", after = ""] = t(key).split("{s}");
  return el("p", { class: "small muted" }, before, el("span", { lang: "en", text: value }), after);
}

function itemNodes(item: StartCheckItem): HTMLElement[] {
  return [
    el("p", { class: "mono", lang: "en", text: item.fix }),
    labelled("first_run.spoils", item.spoils),
    labelled("first_run.evidence", item.evidence),
  ];
}

/** The top action, then the other items, in the order of the server. */
function itemsNodes(items: readonly StartCheckItem[]): HTMLElement[] {
  const [top, ...rest] = items;
  if (!top) return [];
  const nodes = [el("p", null, el("strong", { text: t("first_run.top") })), ...itemNodes(top)];
  if (rest.length) nodes.push(el("p", { text: t("first_run.also") }), ...rest.flatMap(itemNodes));
  return nodes;
}

/** Every `WARN` and `FAIL` line of the check, `FAIL` first, closed until the person opens it. */
function linesNode(lines: readonly StartCheckLine[], open: boolean): HTMLElement | null {
  if (!lines.length) return null;
  const sorted = [...lines].sort((a, b) => Number(b.level === "fail") - Number(a.level === "fail"));
  const rows = sorted.map((l) => el("li", { lang: "en" },
    el("div", { text: l.level.toUpperCase() + " " + l.name + ": " + l.detail }),
    // As `linkwatch check` prints it.
    l.fix === null ? null : el("div", { class: "mono" }, "fix: " + l.fix)));
  return el("details", { open },
    el("summary", { text: t("first_run.lines", { n: lines.length }) }),
    el("ul", null, ...rows));
}

const commandNode = (): HTMLElement => el("p", { class: "mono", text: CHECK_COMMAND });

/** The level sentence of the newest run; `timed_out` comes with the command. */
function levelNodes(fr: FirstRun): HTMLElement[] {
  if (fr.phase === "running") return [el("p", { text: t("first_run.running") })];
  if (fr.phase === "timed_out") return [el("p", { text: t("first_run.timed_out") }), commandNode()];
  return fr.check ? [el("p", { text: t(LEVEL_TEXT[fr.check.level]) })] : [];
}

function againButton(): HTMLElement {
  const leftS = Math.ceil((waitUntilMs - Date.now()) / 1000);
  return el("button", {
    type: "button", class: "ctrl", "data-key": "first-run-again",
    disabled: posting || leftS > 0 || isStale(),
    text: leftS > 0 ? t("first_run.again_wait", { s: leftS }) : t("first_run.again"),
    onclick: () => void checkAgain(),
  });
}

/** The button for the owner, else the command; nothing while a check runs. After a timeout the
 * command is already on the card. */
function controlNodes(fr: FirstRun): HTMLElement[] {
  if (fr.phase === "running") return [];
  if (fr.can_recheck) return [againButton()];
  return fr.phase === "timed_out" ? [] : [el("p", { text: t("first_run.no_control") }), commandNode()];
}

/** A path with no link now that has never answered is "not connected" (task 0434). A label only:
 * the availability rule stays with the report. A link that nobody read is not "no link". */
function notConnected(iface: IfaceStatus, row: ReportResponse["ifaces"][number] | undefined): boolean {
  return iface.last?.link?.carrier === false && (!row || row.ticks === 0 || row.availability_pct === 0);
}

/** One path of the report, in the words of the spec; no value is judged. */
function pathLine(iface: IfaceStatus, report: ReportResponse): string {
  const row = report.ifaces.find((r) => r.iface === iface.name);
  const role = iface.role ?? row?.role;
  const roleName = role === "wifi" ? t("strip.wifi") : role === "ethernet" ? t("strip.cable") : null;
  const path = roleName ? roleName + " (" + iface.name + ")" : iface.name;
  if (notConnected(iface, row)) return t(role === "wifi" ? "first_run.not_connected_wifi" : "first_run.not_connected", { path });
  if (!row || row.ticks === 0) return t("first_run.no_data", { path });
  const rtt = (v: number | null): string => (v === null ? t("first_run.no_value") : ms(v));
  const line = t(row.episodes === 0 ? "first_run.path_clean" : "first_run.path", {
    path, pct: row.availability_pct.toFixed(2) + "%", n: row.episodes, d: fmtDur(row.longest_s),
    gw: rtt(row.gw_rtt_med), net: rtt(row.net_rtt_med),
  });
  if (role !== "wifi" || row.signal_med === null) return line;
  return line + " " + t("first_run.signal", { dbm: printedDbm(row.signal_med) });
}

function baselineNodes(s: StatusResponse, fr: FirstRun): HTMLElement[] {
  if (!fr.baseline_ready) return [el("p", { text: t("first_run.watching", { t: fmtTimeShort(fr.baseline_at) }) })];
  const report = state.liveReport;
  if (!report) return [el("p", { text: t("first_run.wait_report") })];
  // The report covers the session, which can be older than this service start.
  const since = el("p", { text: t("first_run.since", { t: fmtTimeShort(s.session?.started ?? s.started) }) });
  return [since, ...Object.values(s.ifaces).map((i) => el("p", { text: pathLine(i, report) }))];
}

function cardNodes(s: StatusResponse, fr: FirstRun, linesOpen: boolean): (HTMLElement | null)[] {
  const check = fr.check;
  return [
    el("p", null, el("strong", { text: t("first_run.title") })),
    check ? el("p", { class: "small muted", text: t("first_run.checked_at", { t: fmtTimeShort(check.at) }) }) : null,
    ...levelNodes(fr),
    ...itemsNodes(check?.items ?? []),
    linesNode(check?.lines ?? [], linesOpen),
    ...controlNodes(fr),
    ...baselineNodes(s, fr),
    el("button", { type: "button", class: "ctrl", "data-key": "first-run-hide", text: t("first_run.hide"), onclick: hide }),
  ];
}

export function renderFirstRun(): void {
  const box = byId("first-run");
  const s = state.status;
  const fr = s?.first_run ?? null; // an older monitor sends none
  if (!s || !fr || isHidden(fr)) {
    box.hidden = true;
    box.replaceChildren();
    return;
  }
  box.hidden = false;
  if (fr.phase === "running") pollRunning();
  patch(box, ...cardNodes(s, fr, box.querySelector("details")?.open ?? false));
}
