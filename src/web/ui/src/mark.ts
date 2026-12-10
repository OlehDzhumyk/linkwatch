// The mark "bad now" (task 0428, docs/design/canary-mark-and-stats.md §1.1 and §1.3): the button
// in the Now view (the owner only) and the list of marks in the report. The server decides what
// linkwatch saw at each mark (`MarkRow.msg`); this file only formats it.

import { byId, el } from "./dom.js";
import { postMark } from "./client.js";
import { fmtTimeShort } from "./format.js";
import { t, tMsg } from "./i18n.js";
import { state } from "./state.js";
import type { ReportResponse } from "./api/ReportResponse.js";

/** The "started ... ago" choices in minutes; the server allows up to 60 min (`MARK_MAX_AGO_S`). */
const AGO_MIN = [0, 1, 5, 15, 30, 60];
/** The longest note (`MARK_NOTE_MAX_CHARS`); the server checks it again. */
const NOTE_MAX = 200;

let markBox: HTMLElement | null = null;
let resultLine: HTMLElement | null = null;

function agoSelect(): HTMLSelectElement {
  const sel = el("select", { class: "ctrl mark-ago", "aria-label": t("mark.started") });
  for (const m of AGO_MIN) sel.append(el("option", { value: String(m * 60), text: m === 0 ? t("mark.ago_now") : t("mark.ago_min", { n: m }) }));
  return sel;
}

async function send(note: HTMLInputElement, ago: HTMLSelectElement, btn: HTMLButtonElement): Promise<void> {
  btn.disabled = true;
  const text = note.value.trim();
  const r = await postMark({ ...(text ? { note: text } : {}), ago_s: Number(ago.value) });
  btn.disabled = false;
  if (!resultLine) return;
  resultLine.hidden = false;
  resultLine.className = "small " + (r.ok ? "ok" : "warn");
  resultLine.textContent = r.ok ? t("mark.done", { t: fmtTimeShort(r.data.mark.at) }) : t("mark.failed", { err: r.error });
  if (r.ok) note.value = "";
}

function build(): HTMLElement {
  const note = el("input", { type: "text", class: "ctrl mark-note", maxlength: String(NOTE_MAX), placeholder: t("mark.note_hint"), "aria-label": t("mark.note") });
  const ago = agoSelect();
  const btn = el("button", { type: "button", class: "ctrl mark-btn", text: t("mark.button") });
  btn.onclick = () => void send(note, ago, btn);
  resultLine = el("p", { class: "small", hidden: true, "aria-live": "polite" });
  return el("section", { id: "now-mark", class: "card-sec", "aria-labelledby": "h-now-mark" },
    el("div", { class: "sec-head" }, el("h2", { id: "h-now-mark", text: t("mark.title") })),
    el("p", { class: "small muted", text: t("mark.hint") }),
    el("div", { class: "row-wrap" }, btn, ago),
    note,
    resultLine);
}

/** The "bad now" box under "Measuring". Only the owner may mark (a guest is refused by the server
 * too). The box is made once; a language change makes it again. */
export function renderMarkBox(): void {
  const owner = state.control?.access === "owner";
  if (markBox && markBox.dataset["lang"] !== t("mark.button")) {
    markBox.remove();
    markBox = null;
  }
  if (!markBox) {
    markBox = build();
    markBox.dataset["lang"] = t("mark.button");
    byId("now-meas").after(markBox);
  }
  markBox.hidden = !owner;
}

let marksBox: HTMLElement | null = null;

/** The marks of the report under the incidents: time, what linkwatch saw, the incident. */
export function renderReportMarks(rep: ReportResponse | null): void {
  if (!marksBox) {
    marksBox = el("div", { id: "report-marks", hidden: true });
    byId("incidents").after(marksBox);
  }
  const marks = rep?.marks ?? [];
  marksBox.hidden = marks.length === 0;
  if (!marks.length) return marksBox.replaceChildren();
  marksBox.replaceChildren(
    el("h3", { class: "sub", text: t("mark.list", { n: marks.length }) }),
    el("ul", { class: "inc-list" }, ...marks.map((m) => el("li", null,
      el("div", { class: "inc-item " + (m.outcome === "in_incident" ? "bad" : "neutral"), "data-key": "mark:" + m.id },
        el("span", { class: "mono small", text: fmtTimeShort(m.at) }), " ",
        el("span", { text: tMsg(m.msg) }),
        m.late ? el("span", { class: "small muted", text: " · " + t("mark.late") }) : "")))));
}
