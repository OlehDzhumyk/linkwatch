// Task 0433: the playbooks of "I have this problem". The one typed table is `src/playbooks.ts`;
// docs/PLAYBOOKS.md, the UI and this check read it. The docs check fails when a playbook names a
// FAILURE-SCENARIOS row or an advisor code that does not exist, or when the doc and the table differ.
// The step picker: the next step for the current state (level, cable path, readiness).

import { readFileSync } from "node:fs";
import path from "node:path";

/** The row ids of docs/FAILURE-SCENARIOS.md (`| A1 |`). */
export function scenarioRows(text) {
  return new Set([...text.matchAll(/^\| ([A-F]\d+) \|/gm)].map((m) => m[1]));
}

/** The advisor codes: the readiness rules of lw-config and the codes of the escalation rule. */
export function advisorCodes(risksRs, escalateRs) {
  const codes = new Set([...risksRs.matchAll(/\bcode: "([a-z0-9_]+)"/g)].map((m) => m[1]));
  const list = /pub const CODES: \[&str; \d+\] = \[([^\]]*)\]/.exec(escalateRs);
  for (const m of (list?.[1] ?? "").matchAll(/"([a-z0-9_]+)"/g)) codes.add(m[1]);
  return codes;
}

/** The `- Rows:` and `- Codes:` lines of each playbook section (`## P1`, `## P2`, ...) of docs/PLAYBOOKS.md. */
export function docSections(md) {
  const out = new Map();
  for (const part of md.split(/^## /m).slice(1)) {
    const id = /^(P\d+)\b/.exec(part)?.[1];
    if (!id) continue;
    const list = (name) => {
      const line = new RegExp(`^- ${name}: (.*)$`, "m").exec(part)?.[1] ?? "";
      return line.split(",").map((s) => s.replace(/`/g, "").trim()).filter((s) => s && s !== "none");
    };
    out.set(id, { rows: list("Rows"), codes: list("Codes") });
  }
  return out;
}

/** Every problem of the table against the scenario rows, the advisor codes and the doc. */
export function playbookProblems(table, rows, codes, doc) {
  const problems = [];
  const same = (a, b) => a.length === b.length && a.every((x, i) => x === b[i]);
  for (const pb of table) {
    for (const r of pb.rows) if (!rows.has(r)) problems.push(`${pb.id}: row ${r} is not in docs/FAILURE-SCENARIOS.md`);
    for (const c of pb.codes) if (!codes.has(c)) problems.push(`${pb.id}: advisor code ${c} does not exist`);
    const d = doc.get(pb.id);
    if (!d) {
      problems.push(`${pb.id}: no section in docs/PLAYBOOKS.md`);
      continue;
    }
    if (!same(d.rows, pb.rows)) problems.push(`${pb.id}: docs rows ${d.rows} differ from the table ${pb.rows}`);
    if (!same(d.codes, pb.codes)) problems.push(`${pb.id}: docs codes ${d.codes} differ from the table ${pb.codes}`);
  }
  for (const id of doc.keys()) if (!table.some((pb) => pb.id === id)) problems.push(`${id}: in docs/PLAYBOOKS.md, not in the table`);
  return problems;
}

/** The sources of the check, read from the repository. */
export function readSources(root) {
  const r = (p) => readFileSync(path.join(root, p), "utf8");
  return {
    rows: scenarioRows(r("docs/FAILURE-SCENARIOS.md")),
    codes: advisorCodes(r("crates/lw-config/src/config/risks.rs"), r("crates/lw-core/src/advisor/escalate.rs")),
    doc: docSections(r("docs/PLAYBOOKS.md")),
  };
}

/** The docs check: the real table passes; a table with an unknown row or code fails. */
export function checkPlaybookDocs(pb, src, fail) {
  if (pb.PLAYBOOKS.length !== 10) fail(`playbooks: the table has ${pb.PLAYBOOKS.length} playbooks, the design has 10`);
  for (const p of playbookProblems(pb.PLAYBOOKS, src.rows, src.codes, src.doc)) fail(`playbooks: ${p}`);
  const first = pb.PLAYBOOKS[0];
  if (!first) return;
  const bad = [{ ...first, rows: [...first.rows, "A99"], codes: [...first.codes, "no_such_code"] }];
  const found = playbookProblems(bad, src.rows, src.codes, src.doc).join("\n");
  if (!found.includes("row A99")) fail("playbooks: the check does not fail on a row that does not exist");
  if (!found.includes("advisor code no_such_code")) fail("playbooks: the check does not fail on an advisor code that does not exist");
}

/** The step picker: rows of [case, playbook, state, the kind of the next step, its level or step]. */
export function checkStepPicker(pb, fail) {
  const go = "go";
  const rows = [
    ["basic met, cable path present: diagnose next", "P1", { level: "basic", cable: true, readiness: go }, "raise", "diagnose"],
    ["no cable path: the free physical step first", "P1", { level: "basic", cable: false, readiness: go }, "physical", "cable"],
    ["cable path unknown: never a done step", "P2", { level: "basic", cable: null, readiness: go }, "physical", "cable"],
    ["level not recorded: start with basic", "P1", { level: null, cable: true, readiness: go }, "start", "basic"],
    ["a NO-GO start check: fix it first", "P1", { level: "basic", cable: true, readiness: "no_go" }, "readiness", null],
    ["diagnose in force: send the pack", "P1", { level: "diagnose", cable: true, readiness: go }, "send", null],
    ["deep for 48 h next", "P2", { level: "diagnose", cable: true, readiness: go }, "raise", "deep"],
    ["no raise for names: send next", "P7", { level: "basic", cable: false, readiness: go }, "send", null],
    ["readiness unknown does not block", "P5", { level: "basic", cable: true, readiness: null }, "raise", "diagnose"],
  ];
  for (const [what, id, now, kind, detail] of rows) {
    const book = pb.PLAYBOOKS.find((p) => p.id === id);
    if (!book) {
      fail(`step picker: ${id} is not in the table`);
      continue;
    }
    const got = pb.nextStep(book, now);
    const gotDetail = got.level ?? got.step ?? null;
    if (got.kind !== kind || gotDetail !== detail) fail(`step picker: ${what}: got ${got.kind}/${gotDetail}, want ${kind}/${detail}`);
  }
}

/** The entry in the Diagnostics tab: the state and the next step, in English and in Ukrainian. */
async function checkProblemView(ui, liveStatus, fail) {
  const { dom, state, i18n } = ui;
  const view = await ui.dist("problem");
  const nic = (name, role, st) => ({ name, role, state: st, state_since: null, last: null, wifi: null, channel_load: null,
    minutes_count: 0, ticks: 0, gw_fail: 0, net_fail: 0, down_s: 0 });
  const both = { wlo1: nic("wlo1", "wifi", "ok"), eth0: nic("eth0", "ethernet", "ok") };
  const cableDown = { wlo1: nic("wlo1", "wifi", "ok"), eth0: nic("eth0", "ethernet", "link_down") };
  // [case, language, interfaces, level in force, the key of the next step]
  const rows = [
    ["P1, basic, cable path: diagnose", "en", both, "basic", "problem.next_diagnose"],
    ["P1, basic, cable path: diagnose (UK)", "uk", both, "basic", "problem.next_diagnose"],
    ["P1, the Ethernet path is down: cable first", "en", cableDown, "basic", "problem.next_cable"],
    ["P1, level not recorded: basic first (UK)", "uk", both, null, "problem.next_start"],
  ];
  for (const [what, lang, ifaces, level, key] of rows) {
    i18n.setLang(lang);
    state.status = liveStatus({ ifaces });
    view.renderProblem(level);
    const body = dom.byId("problem-body").textContent;
    const picker = dom.byId("problem-pick").textContent;
    if (!body.includes(i18n.t(key))) fail(`problem view: ${what}: the next step is not "${i18n.t(key)}" ("${body}")`);
    if (/\b(pb|problem)\.[a-z0-9_.]+/.test(body + picker)) fail(`problem view: ${what}: a raw message key is shown`);
    if (!picker.includes(i18n.t("pb.p10.symptom"))) fail(`problem view: ${what}: the picker does not list P10`);
  }
  i18n.setLang("en");
}

/** Runs the checks on the built table (`dist/playbooks.js`) and the entry (`dist/problem.js`). */
export async function runPlaybookTests(ui, root, liveStatus, fail) {
  const pb = await ui.dist("playbooks");
  checkPlaybookDocs(pb, readSources(root), fail);
  checkStepPicker(pb, fail);
  await checkProblemView(ui, liveStatus, fail);
}
