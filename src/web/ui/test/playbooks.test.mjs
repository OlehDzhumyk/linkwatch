// Task 0433: `node --test src/web/ui/test/playbooks.test.mjs` (after `npm run build`). CI runs the
// same checks through scripts/check-ui.mjs (views.mjs).

import assert from "node:assert/strict";
import path from "node:path";
import { test } from "node:test";
import { fileURLToPath, pathToFileURL } from "node:url";
import { checkPlaybookDocs, checkStepPicker, readSources } from "./playbooks.mjs";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../../..");
const pb = await import(pathToFileURL(path.join(root, "src/web/ui/dist/playbooks.js")).href);

function failures(run) {
  const out = [];
  run((msg) => out.push(msg));
  return out;
}

test("the step picker shows diagnose next when basic is met and the cable path exists", () => {
  const p1 = pb.PLAYBOOKS.find((p) => p.id === "P1");
  assert.ok(p1, "P1 is in the table");
  assert.deepEqual(pb.nextStep(p1, { level: "basic", cable: true, readiness: "go" }), { kind: "raise", level: "diagnose" });
  assert.deepEqual(failures((fail) => checkStepPicker(pb, fail)), []);
});

test("the docs check fails on a row or an advisor code that does not exist", () => {
  assert.deepEqual(failures((fail) => checkPlaybookDocs(pb, readSources(root), fail)), []);
});
