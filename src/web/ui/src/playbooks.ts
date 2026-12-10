// Task 0433: the scenario playbooks (docs/PLAYBOOKS.md). Stub.

export interface Playbook {
  readonly id: string;
  readonly rows: readonly string[];
  readonly codes: readonly string[];
}

export const PLAYBOOKS: readonly Playbook[] = [];

export function nextStep(_pb: Playbook, _now: unknown): { kind: string } {
  return { kind: "start" };
}
