import type { PublicApp } from "./api.js";
import type { Change } from "./events.js";
import type { FieldMap } from "./field-map.js";
import type { BarTextTask } from "./gantt-types.js";
export type BarTexts = ReturnType<typeof createBarTexts>;

export function createBarTexts(app: Pick<PublicApp, "task_members" | "save" | "set_bar_texts">, text: (task: BarTextTask) => string, fields: FieldMap, fail: (message: string) => void) {
  let failed = false;
  const report = (message: string): null => { if (!failed) { failed = true; fail(message); } return null; };
  const pair = (key: string): [string, string | null] => {
    const read = JSON.parse(app.task_members(key)) as { ok: boolean; record: { name: string } };
    if (!read.ok) return [key, null];
    try {
      const answer = text({ ...fields.custom.get("tasks", key), ...fields.tasks.toHost({ key, name: read.record.name }) } as BarTextTask);
      return [key, typeof answer === "string" ? answer : report(`the bar-text function answered with a ${typeof answer}: answer with a string`)];
    } catch (err) {
      return [key, report(`the bar-text function threw: ${err instanceof Error ? err.message : String(err)}`)];
    }
  };
  const send = (pairs: [string, string | null][]): void => {
    pairs = [...new Map(pairs)];
    const set = pairs.filter((pair): pair is [string, string] => pair[1] !== null);
    app.set_bar_texts(set.map(([key]) => key), set.map(([, answer]) => answer), pairs.flatMap(([key, answer]) => (answer === null ? [key] : [])));
  };
  const keys = (keys: readonly string[]): void => send(keys.map(pair));
  return {
    keys,
    all: () => keys((JSON.parse(app.save("update")).tasks as { key?: string }[]).flatMap(({ key }) => typeof key === "string" ? [key] : [])),
    changes: (changes: readonly Change[]) => send(changes.flatMap((change) => change.record !== "task" || change.key === null ? [] : [change.op === "delete" ? [change.key, null] as [string, null] : pair(change.key)])),
  };
}
