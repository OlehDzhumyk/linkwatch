// Task 0433: the scenario playbooks (docs/PLAYBOOKS.md, design docs/design/EVIDENCE-AND-CANARY.md
// §7.4). This is the one typed table: the "I have this problem" entry shows it, and the docs check
// (src/web/ui/test/playbooks.mjs) compares it with docs/PLAYBOOKS.md, the rows of
// docs/FAILURE-SCENARIOS.md and the advisor codes. It names no cause and changes no verdict.
// No DOM here: the picker is a pure function of the table and the state.
export const PLAYBOOKS = [
    { id: "P1", rows: ["A1", "A2", "A12", "A13", "B2"], codes: ["no_wired_path", "wifi_power_save", "escalate_diagnose"], physical: ["cable", "power_save"], raise: "diagnose" },
    { id: "P2", rows: ["A3", "A4", "A5", "B6", "B7"], codes: ["no_wired_path", "escalate_deep"], physical: ["cable"], raise: "deep" },
    { id: "P3", rows: ["A8", "A9", "B8"], codes: ["escalate_deep"], physical: ["stop_downloads"], raise: "deep" },
    { id: "P4", rows: ["A17", "A18", "B1"], codes: ["escalate_diagnose"], physical: ["near_device"], raise: "diagnose" },
    { id: "P5", rows: ["A3", "A11", "A14"], codes: ["escalate_diagnose"], physical: [], raise: "diagnose" },
    { id: "P6", rows: ["A1", "A9", "A10", "B9"], codes: ["no_wired_path", "escalate_deep"], physical: ["cable"], raise: "deep" },
    { id: "P7", rows: ["A6", "C7"], codes: [], physical: [], raise: null },
    { id: "P8", rows: ["A2", "A3", "A4", "A5"], codes: ["no_wired_path", "escalate_deep"], physical: ["cable", "clean_observer"], raise: "deep" },
    { id: "P9", rows: ["B1", "B2", "B3", "B4", "B5", "B6", "B11"], codes: ["escalate_diagnose"], physical: ["mains_power"], raise: "diagnose" },
    { id: "P10", rows: ["A10", "A13"], codes: ["escalate_diagnose"], physical: [], raise: "diagnose" },
];
const RANK = { basic: 0, diagnose: 1, deep: 2 };
/** The step picker: a NO-GO start check first, then `basic`, then the free cable path, then the
 * raise, then the pack. An unknown cable path is never a done step (unknown, never good); an
 * unknown start check blocks nothing. */
export function nextStep(pb, now) {
    if (now.readiness === "no_go")
        return { kind: "readiness" };
    if (now.level === null)
        return { kind: "start", level: "basic" };
    if (pb.physical.includes("cable") && now.cable !== true)
        return { kind: "physical", step: "cable" };
    if (pb.raise && RANK[now.level] < RANK[pb.raise])
        return { kind: "raise", level: pb.raise };
    return { kind: "send" };
}
