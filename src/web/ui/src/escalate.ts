// Task 0432: the item of the escalation rule in the System tab (docs/ADVISOR.md phase 3). The rule
// is in the service (`LevelResponse.escalation`, the item of `check` and the run); this file only
// gives the item words. It decides nothing.

import type { BlindCause } from "./api/BlindCause.js";
import type { EscalateStep } from "./api/EscalateStep.js";
import type { EscalationView } from "./api/EscalationView.js";
import { el } from "./dom.js";
import { fmtTime } from "./format.js";
import { type MsgKey, t } from "./i18n.js";

const STEP: Record<EscalateStep, MsgKey> = {
  cable_path: "esc.step.cable_path",
  power_save_off: "esc.step.power_save_off",
  diagnose: "esc.step.diagnose",
  deep: "esc.step.deep",
  send_pack: "esc.step.send_pack",
};

const BLIND: Record<BlindCause, MsgKey> = {
  busy_channel: "esc.blind.busy_channel",
  weak_signal: "esc.blind.weak_signal",
  clock_unsynced: "esc.blind.clock_unsynced",
  power_save: "esc.blind.power_save",
  vpn: "esc.blind.vpn",
  monitor_gap: "esc.blind.monitor_gap",
  observer_polluted: "esc.blind.observer_polluted",
  self_traffic: "esc.blind.self_traffic",
  own_speed_tests: "esc.blind.own_speed_tests",
  isp_hop_unknown: "esc.blind.isp_hop_unknown",
  gateway_silent: "esc.blind.gateway_silent",
};

/** The block of one item: the step first, then the evidence (the blind and the incidents), the code. */
export function escalationBlock(e: EscalationView | null): HTMLElement | null {
  if (!e) return null;
  const evidence = t("esc.evidence", { n: e.incidents.length, days: e.days, blind: t(BLIND[e.blind]) });
  const starts = t("esc.starts", { starts: e.incidents.map(fmtTime).join(", ") });
  return el("div", { class: "level-esc small" },
    el("strong", { text: t("esc.title") }),
    el("div", { class: "warn", text: t(STEP[e.step]) }),
    el("div", { text: evidence }),
    el("div", { class: "muted", text: starts }),
    el("div", { class: "muted", text: t("esc.accept", { code: e.code }) }));
}
