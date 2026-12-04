import { test } from "node:test";
import { expect } from "@playwright/test";
import { createBarTexts } from "../src/bar-text-fn.ts";
import { readFields } from "../src/field-map.ts";
import type { BarTextTask } from "../src/gantt-types.ts";
import type { Change } from "../src/events.ts";

function fixture(text: (task: BarTextTask) => string, fields = readFields(undefined)) {
  const calls: unknown[] = [], errors: string[] = [];
  const rows = [{ key: "a", name: "Ana" }, { key: "b", name: "Bo" }, {}];
  const app = {
    save: () => JSON.stringify({ tasks: rows }),
    task_members: (key: string) => JSON.stringify({ ok: rows.some((row) => row.key === key), record: rows.find((row) => row.key === key) }),
    set_bar_texts: (keys: string[], texts: string[], cleared: string[]) => { calls.push([...keys.map((key, i) => [key, texts[i]]), ...cleared.map((key) => [key, null])]); },
  };
  return { texts: createBarTexts(app, text, fields, (message) => errors.push(message)), calls, errors };
}
const change = (op: Change["op"], key: string): Change => ({ record: "task", op, key });

test("all computes each keyed task once in one batch", () => {
  const seen: string[] = [];
  const { texts, calls } = fixture((task) => (seen.push(task.key), task.name));
  texts.all();
  expect(seen).toEqual(["a", "b"]);
  expect(calls).toEqual([[["a", "Ana"], ["b", "Bo"]]]);
});

test("changes computes only updated or created tasks and clears deletes in one batch", () => {
  const seen: string[] = [];
  const { texts, calls } = fixture((task) => (seen.push(task.key), task.name));
  texts.changes([change("update", "a")]);
  expect(seen).toEqual(["a"]);
  texts.changes([change("create", "b"), change("delete", "a"), { record: "link", op: "update", key: "l" }, { record: "task", op: "update", key: null }]);
  expect(seen).toEqual(["a", "b"]);
  texts.keys(["missing"]);
  expect(calls).toEqual([[["a", "Ana"]], [["b", "Bo"], ["a", null]], [["missing", null]]]);
});

test("the last change per task wins within a batch", () => {
  const { texts, calls } = fixture((task) => `text: ${task.name}`);
  texts.changes([change("delete", "a"), change("create", "a")]);
  expect(new Map(calls[0] as [string, string | null][]).get("a")).toBe("text: Ana");
  texts.changes([change("create", "a"), change("delete", "a")]);
  expect(new Map(calls[1] as [string, string | null][]).get("a")).toBeNull();
});

test("throws and non-strings clear the text and report once across later failures", () => {
  let mode = 0;
  const { texts, calls, errors } = fixture(() => { if (mode++ !== 1) throw new Error("no"); return 7 as unknown as string; });
  texts.all();
  texts.keys(["a"]);
  expect(calls).toEqual([[["a", null], ["b", null]], [["a", null]]]);
  expect(errors).toEqual(["the bar-text function threw: no"]);
});

test("the function receives key, name and held custom members in the host's names", () => {
  for (const fields of [readFields(undefined), readFields({ tasks: { key: "uid", name: "title" } })]) {
    const row = { ...fields.tasks.toHost({ key: "a", name: "Ana" }), owner: "Team" };
    fields.custom.take("tasks", [row]).commit();
    const seen: BarTextTask[] = [];
    const { texts } = fixture((task) => (seen.push(task), "ok"), fields);
    texts.keys(["a"]);
    expect(seen).toEqual([row]);
  }
});
