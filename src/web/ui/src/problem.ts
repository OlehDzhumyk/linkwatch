// Task 0433: the "I have this problem" entry of the Diagnostics tab. It shows the steps of one
// playbook (docs/PLAYBOOKS.md, the table in playbooks.ts) with the current state: the level in
// force, the cable path and the start check. It decides nothing about the network: the picker only
// says which step of the playbook is next.

import type { EvidenceLevel } from "./api/EvidenceLevel.js";
import { byId, el, patch } from "./dom.js";
import { type MsgKey, getLang, t } from "./i18n.js";
import { type Next, type Now, PLAYBOOKS, type Playbook, type PlaybookId, nextStep } from "./playbooks.js";
import { state } from "./state.js";
import { kv } from "./ui.js";

/** The text parts of one playbook in the locales: `pb.<id>.<part>`. */
type Part = "symptom" | "start" | "physical" | "raise" | "send";

function text(id: PlaybookId, part: Part): string {
  return t(`pb.${id.toLowerCase()}.${part}` as MsgKey);
}

let chosen: PlaybookId = "P1";
/** The language of the options in the picker ("": not filled). */
let filledLang = "";
/** The level in force, as the System tab last read it (`GET /api/level`). */
let levelNow: EvidenceLevel | null = null;

/** The state of the picker. A path down is no cable path; no status is an unknown one. */
export function currentState(level: EvidenceLevel | null): Now {
  const s = state.status;
  const cable = s ? Object.values(s.ifaces).some((i) => i.role === "ethernet" && i.state !== "link_down" && i.state !== "no_ip") : null;
  return { level, cable, readiness: s?.first_run?.check?.level ?? null };
}

function nextText(n: Next): string {
  switch (n.kind) {
    case "readiness":
      return t("problem.next_readiness");
    case "start":
      return t("problem.next_start");
    case "physical":
      return t("problem.next_cable");
    case "raise":
      return n.level === "deep" ? t("problem.next_deep") : t("problem.next_diagnose");
    case "send":
      return t("problem.next_send");
  }
}

function stateList(now: Now): HTMLDListElement {
  const dl = el("dl", { class: "kv" });
  kv(dl, t("problem.state_level"), now.level ?? t("level.not_recorded"));
  const cable = now.cable === null ? t("problem.unknown") : now.cable ? t("problem.yes") : t("problem.no");
  kv(dl, t("problem.state_cable"), cable, now.cable === true ? undefined : "warn");
  kv(dl, t("problem.state_readiness"), now.readiness ? now.readiness.replace(/_/g, " ").toUpperCase() : t("problem.unknown"), now.readiness === "no_go" ? "bad" : undefined);
  return dl;
}

function steps(pb: Playbook): HTMLOListElement {
  const raise = pb.raise ? text(pb.id, "raise") : t("problem.no_raise");
  return el("ol", { class: "problem-steps" },
    el("li", { text: t("problem.step_start", { text: text(pb.id, "start") }) }),
    el("li", { text: t("problem.step_physical", { text: text(pb.id, "physical") }) }),
    el("li", { text: t("problem.step_raise", { text: raise }) }),
    el("li", { text: t("problem.step_send", { text: text(pb.id, "send") }) }));
}

function fillPicker(sel: HTMLSelectElement): void {
  if (filledLang === getLang()) return;
  sel.replaceChildren(...PLAYBOOKS.map((pb) => el("option", { value: pb.id, text: `${pb.id}. ${text(pb.id, "symptom")}` })));
  filledLang = getLang();
  sel.value = chosen;
  sel.onchange = () => {
    chosen = PLAYBOOKS.find((p) => p.id === sel.value)?.id ?? chosen;
    renderProblem(levelNow);
  };
}

/** Renders the entry; `level`: the level in force (null: not recorded or not read yet). */
export function renderProblem(level: EvidenceLevel | null): void {
  levelNow = level;
  const sel = byId("problem-pick", HTMLSelectElement);
  fillPicker(sel);
  const pb = PLAYBOOKS.find((p) => p.id === chosen);
  if (!pb) return;
  const now = currentState(level);
  const next = el("div", { class: "problem-next", text: t("problem.next", { text: nextText(nextStep(pb, now)) }) });
  const rows = el("div", { class: "muted small", text: t("problem.rows", { rows: pb.rows.join(", "), codes: pb.codes.join(", ") || "—" }) });
  patch(byId("problem-body"), stateList(now), next, steps(pb), rows);
}
