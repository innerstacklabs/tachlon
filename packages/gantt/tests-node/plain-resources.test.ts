// A task's `resources` in plain data (tl#329, decision 0017, rule 11): `fromTasks` and `toPlain` carry the list, `validate` refuses what
// the document's reader would, `setData` compares it by value, and `fields` can rename it. No engine is needed.
import { fromTasks, type PlainTask } from "../src/adapters/plain.ts";
import { toPlain } from "../src/adapters/to-plain.ts";
import { validate } from "../src/adapters/validate.ts";
import { readFields } from "../src/field-map.ts";
import { hostData } from "../src/host-data.ts";
import type { TaskUpdate } from "../src/gantt-types.ts";
import { test } from "node:test";
import { expect } from "@playwright/test";

const task = (n: number, extra: object = {}): PlainTask => ({ id: n, key: `k${n}`, name: `Task ${n}`, start: "2026-03-02", duration: 2, ...extra });

test("a leaf's names and units reach the document, units 100 when left out, and a task with none has no key", () => {
  const { document, leftOut } = fromTasks({ tasks: [task(1, { resources: ["Crew A", { name: "Crew B", units: 50 }, { name: "Crew C" }] }), task(2, { resources: [] }), task(3)] });
  expect(document.tasks.map((t) => t.resources)).toEqual([[{ name: "Crew A", units: 100 }, { name: "Crew B", units: 50 }, { name: "Crew C", units: 100 }], undefined, undefined]);
  expect(Object.keys(document.tasks[1]!)).not.toContain("resources");
  expect(leftOut, "a member the chart reads is not counted as unread").toEqual([]);
});

test("a summary task's list is left out and named", () => {
  const { document, leftOut } = fromTasks({ tasks: [{ id: 1, key: "k1", name: "Summary", resources: ["Crew A"] }, task(2, { parent: 1, resources: ["Crew A"] })] });
  expect(document.tasks.map((t) => t.resources)).toEqual([undefined, [{ name: "Crew A", units: 100 }]]);
  expect(leftOut).toEqual(["Plain JSON 1 summary task has resources, which a summary task cannot hold; the resources are left out."]);
});

test("a list that breaks a limit is named by the task's path, and one that keeps them is not", () => {
  const issues = (resources: unknown) => { const v = validate({ tasks: [task(1, { resources })] }); return v.ok ? [] : v.issues.map((i) => i.path); };
  const bad: unknown[] = ["Crew A", [""], [3], [{}], [{ name: "A", units: 0 }], [{ name: "A", units: 1001 }], [{ name: "A", units: 50.5 }], [{ name: "A", note: "x" }], ["A", { name: "A" }], ["y".repeat(101)], Array.from({ length: 65 }, (_, i) => `R${i}`), null];
  for (const resources of bad) expect(issues(resources), JSON.stringify(resources)).toEqual(["tasks[0].resources"]);
  for (const resources of [[], ["y".repeat(100)], Array.from({ length: 64 }, (_, i) => `R${i}`), [{ name: "A", units: 1000 }, "B"]]) expect(issues(resources)).toEqual([]);
});

test("toPlain writes a task's list back as fromTasks read it", () => {
  const list = [{ name: "Crew A", units: 100 }, { name: "Crew B", units: 50 }];
  const { document } = fromTasks({ tasks: [task(1, { resources: ["Crew A", { name: "Crew B", units: 50 }] }), task(2)] });
  const out = toPlain(document, ["2026-03-02 08:00", "2026-03-02 08:00"]);
  expect(out.tasks.map((t) => t.resources)).toEqual([list, undefined]);
});

test("setData sends a changed list as one member and nothing for a list equal by value", () => {
  const set = hostData({ tasks: [task(1, { resources: ["Crew A"] }), task(2)] }, 0);
  const calls: TaskUpdate[][] = [];
  const apply = (records: TaskUpdate[]) => { calls.push(records); return { ok: true as const, updated: records.length }; };
  expect(set({ tasks: [task(1, { resources: ["Crew A"] }), task(2)] }, 0, apply)).toEqual({ ok: true, updated: 0 });
  set({ tasks: [task(1, { resources: ["Crew A", { name: "Crew B", units: 25 }] }), task(2, { resources: ["Crew C"] })] }, 0, apply);
  expect(calls).toEqual([[{ key: "k1", resources: ["Crew A", { name: "Crew B", units: 25 }] }, { key: "k2", resources: ["Crew C"] }]]);
});

test("fields can name a host's own member for the list", () => {
  const { tasks } = readFields({ tasks: { resources: "crew" } });
  expect(tasks.toChart({ key: "k1", crew: ["A"] })).toEqual({ key: "k1", resources: ["A"] });
  expect(tasks.toHost({ resources: [{ name: "A", units: 100 }] })).toEqual({ crew: [{ name: "A", units: 100 }] });
});
