// The key of a row the person makes (decision 0022, rule 5): the chart makes it, or the server does and the answer names it. The app is a fake that
// holds keys as `App.assign_task_key` does; the browser cases are the scenarios of `examples/save/spec.ts`.
import type { Change, Commit } from "../src/events.ts";
import type { ChangeSet, Handlers, Save, SaveError } from "../src/gantt-types.ts";
import { keyMistake, keyRules, liveSave, SaveQueue } from "../src/save-queue.ts";
import { test } from "node:test";
import { expect } from "@playwright/test";

const NAMES = { task: "id", link: "lid" };
const create = (task: number, set: Record<string, unknown> = {}, key: string | null = null): Change => ({ record: "task", op: "create", key, task, set: { name: `Task ${task}`, ...set } });
const edit = (task: number): Change => ({ record: "task", op: "update", key: null, task, set: { name: "x" }, was: { name: "y" } });
const commit = (seq: number, ...changes: Change[]): Commit => ({ seq, source: "typed", changes });
const settle = (): Promise<void> => new Promise((resolve) => setTimeout(resolve, 0));

/** An app that logs `assign`, `rekey`, `ack n` and `rollback n`, refuses a key another row holds, and refuses `assign` for a row that holds another key, as the engine does. */
function fakeApp(): { log: string[]; held: Map<string, string>; acknowledge(seq: number): void; rollback_to(seq: number): string; assign_task_key(slot: number, key: string): string; assign_link_key(slot: number, key: string): string; rekey_task_key(slot: number, key: string): string; rekey_link_key(slot: number, key: string): string } {
  const log: string[] = [];
  const held = new Map<string, string>();
  const assign = (record: string, slot: number, key: string, verb = "assign"): string => {
    const has = held.get(`${record}:${slot}`);
    if (verb === "assign" && has !== undefined && has !== key) return JSON.stringify({ ok: false, reason: "hasKey", message: `The row holds the key ${has}.` });
    const taken = [...held].some(([at, k]) => k === key && at !== `${record}:${slot}` && at.startsWith(`${record}:`)); // keys are unique for each kind of row
    if (key === "" || taken) return JSON.stringify({ ok: false, reason: key === "" ? "emptyKey" : "keyTaken", message: key === "" ? "A key has at least one character." : `Another row holds the key ${key}.` });
    held.set(`${record}:${slot}`, key);
    log.push(`${verb} ${record}:${slot}=${key}`);
    return JSON.stringify({ ok: true });
  };
  return { log, held, acknowledge: (seq) => void log.push(`ack ${seq}`), rollback_to: (seq) => (log.push(`rollback ${seq}`), JSON.stringify({ ok: true, seq: 10 })), assign_task_key: (slot, key) => assign("task", slot, key), assign_link_key: (slot, key) => assign("link", slot, key), rekey_task_key: (slot, key) => assign("task", slot, key, "rekey"), rekey_link_key: (slot, key) => assign("link", slot, key, "rekey") };
}
const restore = (...changes: Change[]): Commit => ({ seq: 1, source: "undo", changes });
const rules = (app: ReturnType<typeof fakeApp>, mode: "chart" | "server", newKey?: () => string) => keyRules(app, mode, newKey, NAMES);

test("a made key replaces the slot in every reference of every queued commit", async () => {
  const app = fakeApp();
  const seen: ChangeSet[] = [];
  let n = 0;
  const queue = new SaveQueue(app, async (cs) => void seen.push(cs), () => undefined, rules(app, "chart", () => `k${++n}`));
  const link: Change = { record: "link", op: "create", key: null, link: 0, set: { from: { task: 5 }, to: { task: 6 }, type: "FS" } };
  queue.add([commit(1, create(5)), commit(2, create(6, { parent: { task: 5 }, after: { task: 5 } }), link, edit(5))]);
  await settle();
  expect(seen[0]!.changes).toMatchObject([{ key: "k1", set: { id: "k1", name: "Task 5" } }]);
  expect(seen[1]!.changes).toMatchObject([
    { key: "k2", set: { id: "k2", parent: "k1", after: "k1" } },
    { record: "link", key: "k3", set: { lid: "k3", from: "k1", to: "k2" } },
    { op: "update", key: "k1" },
  ]);
  expect(seen.flatMap((cs) => cs.changes).filter((c) => "ref" in c)).toEqual([]);
  expect(app.log).toEqual(["assign task:5=k1", "assign task:6=k2", "assign link:0=k3", "ack 1", "ack 2"]);
});

test("with keys: server a create keeps key null and a ref, a row it names is { ref }, and the answered key is assigned before the next commit is called", async () => {
  const app = fakeApp();
  const seen: ChangeSet[] = [];
  const before: string[][] = [];
  const save: Save = async (cs) => (seen.push(cs), before.push([...app.log]), cs.seq === 1 ? { keys: [{ ref: "task:5", key: "s1" }, { ref: "task:6", key: "s2" }] } : undefined);
  const queue = new SaveQueue(app, save, () => undefined, rules(app, "server"));
  queue.add([commit(1, create(5), create(6, { parent: { task: 5 } })), commit(2, edit(5)), commit(3, { ...edit(6), set: { parent: { task: 5 } } })]);
  await settle();
  expect(seen[0]!.changes).toMatchObject([{ key: null, ref: "task:5" }, { key: null, ref: "task:6", set: { parent: { ref: "task:5" } } }]);
  expect(seen[0]!.changes[0]!.set).not.toHaveProperty("id");
  expect(before[1]).toEqual(["assign task:5=s1", "assign task:6=s2", "ack 1"]);
  expect(seen[1]!.changes).toMatchObject([{ key: "s1" }]); // an edit queued behind the create names the key the server made
  expect(seen[2]!.changes).toMatchObject([{ key: "s2", set: { parent: "s1" } }]);
});

for (const [what, answer] of [["an object that holds the key under the host's name", (key: string) => ({ id: key, name: "x" })], ["a 2xx Response whose JSON body is the row", (key: string) => new Response(JSON.stringify({ id: key }), { status: 201 })], ["the key itself", (key: string) => key]] as const) {
  test(`a createTask handler may answer ${what}, and the next handler of the change set gets that key`, async () => {
    const app = fakeApp();
    const rows: Record<string, unknown>[] = [];
    const handlers: Handlers = { createTask: async (row) => (rows.push(row), answer(`s${rows.length}`)) };
    const queue = new SaveQueue(app, handlers, () => undefined, rules(app, "server"));
    queue.add([commit(1, create(5), create(6, { parent: { task: 5 } }))]);
    await settle();
    expect(rows[1]).toMatchObject({ parent: "s1" });
    expect([...app.held]).toEqual([["task:5", "s1"], ["task:6", "s2"]]);
    expect(app.log.at(-1)).toBe("ack 1");
  });
}

test("the undo of a delete creates the row under the key it had, whichever side makes keys", async () => {
  for (const mode of ["chart", "server"] as const) {
    const app = fakeApp();
    const seen: ChangeSet[] = [];
    const queue = new SaveQueue(app, async (cs) => void seen.push(cs), () => undefined, rules(app, mode, () => { throw new Error("made a key"); }));
    queue.add([{ seq: 1, source: "undo", changes: [create(5, {}, "t9")] }]);
    await settle();
    expect(seen[0]!.changes[0], mode).toMatchObject({ key: "t9", set: { id: "t9" } });
    expect("ref" in seen[0]!.changes[0]!, mode).toBe(mode === "server"); // the server may answer it
    expect(app.log, mode).toEqual(["ack 1"]);
  }
});

for (const [what, key, log] of [["the same key", "t9", ["ack 1"]], ["no key", undefined, ["ack 1"]], ["a different key", "t10", ["rekey task:5=t10", "ack 1"]]] as const) {
  for (const form of ["function", "handlers"] as const) {
    test(`under keys: server, ${form} form, a create that carries its key answered with ${what} is saved${key === "t10" ? " and the row takes the new key" : ""}`, async () => {
      const app = fakeApp();
      app.held.set("task:5", "t9");
      const errors: SaveError[] = [];
      const save: Save | Handlers = form === "function" ? async () => (key === undefined ? undefined : { keys: [{ ref: "task:5", key }] }) : { createTask: async () => (key === undefined ? {} : { id: key }) };
      const queue = new SaveQueue(app, save, (error) => errors.push(error), rules(app, "server"));
      queue.add([restore(create(5, {}, "t9"))]);
      await settle();
      expect([errors, app.log, app.held.get("task:5")]).toEqual([[], log, key ?? "t9"]);
    });
  }
}

for (const [what, answer] of [["a number", { id: 57 }], ["an empty key", { id: "" }], ["a Response whose JSON is a number key", new Response('{"id":57}')]] as const) {
  test(`under keys: server, handlers form, a restored create answered with ${what} is put back with the reason "result"`, async () => {
    const app = fakeApp();
    const errors: SaveError[] = [];
    const queue = new SaveQueue(app, { createTask: async () => answer }, (error) => errors.push(error), rules(app, "server"));
    queue.add([{ seq: 1, source: "undo", changes: [create(5, {}, "t9")] }]);
    await settle();
    expect([errors[0]?.reason, errors[0]?.message, app.log]).toEqual(["result", expect.stringMatching(/resolved with no key for the new row/), ["rollback 1"]]);
  });
}

const LINK: Change = { record: "link", op: "create", key: "l9", link: 0, set: { from: "t9", to: "t10", type: "FS" } };

test("a restored task, its restored child and its restored link name each other by { ref }, and a name or calendar equal to a key stays text", async () => {
  const app = fakeApp();
  const seen: ChangeSet[] = [];
  const queue = new SaveQueue(app, async (cs) => void seen.push(cs), () => undefined, rules(app, "server"));
  queue.add([restore(create(5, { name: "t9", calendar: "t9" }, "t9"), create(6, { parent: "t9" }, "t10"), LINK)]);
  await settle();
  expect(seen[0]!.changes).toMatchObject([{ ref: "task:5", set: { name: "t9", calendar: "t9" } }, { ref: "task:6", set: { parent: { ref: "task:5" } } }, { ref: "link:0", set: { from: { ref: "task:5" }, to: { ref: "task:6" } } }]);
});

for (const [what, answer, from] of [["another key", { id: "t11" }, "t11"], ["none", {}, "t9"]] as const) {
  test(`under keys: server, handlers form, a restored create answered with ${what}: the next handler gets ${from} in \`from\`, never a { ref }`, async () => {
    const app = fakeApp();
    const rows: Record<string, unknown>[] = [];
    const queue = new SaveQueue(app, { createTask: async () => answer, createLink: async (row) => void rows.push(row) }, () => undefined, rules(app, "server"));
    queue.add([restore(create(5, {}, "t9"), LINK)]);
    await settle();
    expect(rows[0]).toMatchObject({ from });
  });
}

test("a commit queued behind a restore that was answered with another key goes out with the new key", async () => {
  const app = fakeApp();
  app.held.set("task:5", "t9");
  const seen: ChangeSet[] = [];
  const save: Save = async (cs) => (seen.push(cs), cs.seq === 1 ? { keys: [{ ref: "task:5", key: "t10" }] } : undefined);
  const queue = new SaveQueue(app, save, () => undefined, rules(app, "server"));
  const child: Change = { ...edit(6), key: "x1", set: { parent: "t9" }, was: { parent: "t9" } };
  queue.add([restore(create(5, {}, "t9")), commit(2, { ...edit(5), key: "t9" }), commit(3, child)]);
  await settle();
  expect(seen[1]!.changes).toMatchObject([{ key: "t10" }]);
  expect(seen[2]!.changes).toMatchObject([{ key: "x1", set: { parent: "t10" }, was: { parent: "t10" } }]);
});

for (const [what, [parent, from, to]] of [["the chart's names for parent, from and to", ["parent", "from", "to"]], ["a host's own names for parent, from and to", ["parentId", "source", "target"]]] as const) {
  test(`under keys: server, a restored task answered with another key reaches a queued child update, a queued link create and a child created with it, in ${what}`, async () => {
    const app = fakeApp();
    app.held.set("task:5", "t9");
    const got: unknown[] = [];
    const handlers: Handlers = { createTask: async (row) => (got.push(row), { id: row.id === "t9" ? "t11" : "c2" }), updateTask: async (key, set) => void got.push([key, set]), createLink: async (row) => void got.push(row) };
    const queue = new SaveQueue(app, handlers, () => undefined, keyRules(app, "server", undefined, NAMES, [parent, "after", from, to]));
    const [child, link]: Change[] = [{ ...edit(6), key: "x1", set: { [parent]: "t9" }, was: { [parent]: "t9" } }, { record: "link", op: "create", key: "l9", link: 0, set: { [from]: "t9", [to]: "x1" } }];
    queue.add([restore(create(5, {}, "t9"), create(7, { [parent]: "t9" }, "c1")), commit(2, child), commit(3, link)]);
    await settle();
    expect(got).toMatchObject([{ id: "t9" }, { id: "c1", [parent]: "t11" }, ["x1", { [parent]: "t11" }], { [from]: "t11", [to]: "x1" }]);
  });
}

test("a re-key the app refuses puts the commit back with the reason \"result\" and the app's message", async () => {
  const app = fakeApp();
  app.held.set("task:5", "t9");
  app.held.set("task:1", "t10");
  const errors: SaveError[] = [];
  const queue = new SaveQueue(app, async () => ({ keys: [{ ref: "task:5", key: "t10" }] }), (error) => errors.push(error), rules(app, "server"));
  queue.add([restore(create(5, {}, "t9"))]);
  await settle();
  expect([errors[0]?.reason, errors[0]?.message, app.log]).toEqual(["result", expect.stringMatching(/"t10".*task:5.*Another row holds the key t10/), ["rollback 1"]]);
});

test("a task and a link may hold the same key, as keys are unique for each kind of row", async () => {
  const app = fakeApp();
  const link: Change = { record: "link", op: "create", key: null, link: 0, set: { from: "a", to: "b" } };
  const queue = new SaveQueue(app, async () => ({ keys: [{ ref: "task:5", key: "1" }, { ref: "link:0", key: "1" }] }), () => undefined, rules(app, "server"));
  queue.add([commit(1, create(5), link)]);
  await settle();
  expect(app.log).toEqual(["assign task:5=1", "assign link:0=1", "ack 1"]);
});

test("a put-back forgets the keys it had assigned, so a create at a freed slot is asked for again", async () => {
  const app = fakeApp();
  app.held.set("task:1", "t1");
  const seen: ChangeSet[] = [];
  const save: Save = async (cs) => (seen.push(cs), cs.seq === 1 ? { keys: [{ ref: "task:5", key: "s1" }, { ref: "task:6", key: "t1" }] } : undefined);
  const queue = new SaveQueue(app, save, () => undefined, rules(app, "server"));
  queue.add([commit(1, create(5), create(6))]); // the second key is taken: both creates go back
  await settle();
  queue.add([commit(11, create(5), create(6, { parent: { task: 5 } }))]);
  await settle();
  expect(seen[1]!.changes).toMatchObject([{ key: null, ref: "task:5" }, { key: null, ref: "task:6", set: { parent: { ref: "task:5" } } }]);
});

const BAD: [string, "chart" | "server", (cs: ChangeSet) => unknown, RegExp][] = [
  ["a key is missing", "server", () => ({ keys: [] }), /no key for the new row task:5/],
  ["the result has no keys at all", "server", () => undefined, /no key for the new row task:5/],
  ["a key is extra", "server", () => ({ keys: [{ ref: "task:5", key: "s1" }, { ref: "task:6", key: "s3" }, { ref: "task:9", key: "s2" }] }), /key for task:9, which no create/],
  ["a ref is answered twice", "server", () => ({ keys: [{ ref: "task:5", key: "s1" }, { ref: "task:6", key: "s3" }, { ref: "task:5", key: "s2" }] }), /"task:5" twice/],
  ["a key is given to two rows", "server", () => ({ keys: [{ ref: "task:5", key: "s1" }, { ref: "task:6", key: "s1" }] }), /"s1" twice/],
  ["a key is taken by another row", "server", () => ({ keys: [{ ref: "task:5", key: "t1" }, { ref: "task:6", key: "s2" }] }), /Another row holds the key t1/],
  ["a keys entry is null", "server", () => ({ keys: [null] }), /keys\[0\] of the save result is not an object with a text ref/],
  ["a keys entry has no ref", "server", () => ({ keys: [{ key: "s1" }] }), /keys\[0\] .* text ref/],
  ["keys is not a list", "server", () => ({ keys: {} }), /not a list of \{ ref, key \}/],
  ["keys is null", "server", () => ({ keys: null }), /not a list of \{ ref, key \}/],
  ["a key is not text", "server", () => ({ keys: [{ ref: "task:5", key: 7 }, { ref: "task:6", key: "s2" }] }), /at least one character/],
  ["keys come back under keys: chart", "chart", () => ({ keys: [{ ref: "task:5", key: "s1" }] }), /mount with keys: "server"/],
];
for (const [what, mode, answer, message] of BAD) {
  test(`${what}: the edit is put back with the reason "result" and a message that names it`, async () => {
    const app = fakeApp();
    app.held.set("task:1", "t1");
    const errors: SaveError[] = [];
    const queue = new SaveQueue(app, async (cs) => answer(cs) as never, (error) => errors.push(error), rules(app, mode));
    queue.add([commit(1, create(5), create(6))]);
    await settle();
    expect(errors).toMatchObject([{ reason: "result", seq: 1, undone: 1 }]);
    expect(errors[0]!.message).toMatch(message);
    expect(app.log.filter((line) => /^(ack|rollback)/.test(line))).toEqual(["rollback 1"]);
  });
}

test("a createTask handler that answers no key is a result the chart cannot use, and a key the app refuses puts a chart-made create back", async () => {
  const app = fakeApp();
  app.held.set("task:1", "t1");
  const errors: SaveError[] = [];
  const queue = new SaveQueue(app, { createTask: async () => ({}) }, (error) => errors.push(error), rules(app, "server"));
  queue.add([commit(1, create(5))]);
  await settle();
  const chart = new SaveQueue(app, async () => undefined, (error) => errors.push(error), rules(app, "chart", () => "t1"));
  chart.add([commit(2, create(6))]);
  await settle();
  expect(errors).toMatchObject([{ reason: "result", message: /resolved with no key for the new row.*as "id"/ }, { reason: "result", message: /"t1" for a new task was refused/, calls: 0 }]);
});

test("a wrapper that holds no save leaves the keys of the rows to the host, which gives them with assignKey", async () => {
  const app = fakeApp();
  let held: Save | undefined;
  const queue = new SaveQueue(app, liveSave(() => held), () => undefined, rules(app, "chart"));
  queue.add([commit(1, create(5))]);
  held = async () => undefined;
  queue.add([commit(2, create(6))]);
  await settle();
  expect(app.log).toEqual(["assign task:6=" + app.held.get("task:6"), "ack 2"]);
});

// A calendar with no key is `{ calendar: n }` in a change (decision 0017). The first one is what a row names when it names none, so the host's row leaves it out; any other slot, or a link's, is put back (rule 2.5).
const SLOT = (n: number): { calendar: number } => ({ calendar: n });
const gone = (task: number, was: Record<string, unknown>): Change => ({ record: "task", op: "delete", key: `t${task}`, task, was: { name: "x", ...was } });
const lag = (op: "create" | "delete", slot: unknown): Change => ({ record: "link", op, key: op === "create" ? null : "l1", link: 0, ...(op === "create" ? { set: { from: "a", to: "b", lagCalendar: slot } } : { was: { lagCalendar: slot } }) });
/** What each handler or `save` call got of `changes` (a row, or the context's `was`), and the put-backs, for a save of `form` under `keys` `mode`. */
async function reach(form: "function" | "handlers", mode: "chart" | "server", changes: Change[], calendar = "calendar"): Promise<{ got: { set?: Record<string, unknown>; was?: Record<string, unknown> }[]; errors: SaveError[]; log: string[] }> {
  const [app, got, errors, answer] = [fakeApp(), [] as { set?: Record<string, unknown>; was?: Record<string, unknown> }[], [] as SaveError[], (row: Record<string, unknown>) => (mode === "server" ? { id: row.id ?? "s1", lid: row.lid ?? "s2" } : undefined)];
  const once = (set?: Record<string, unknown>, was?: Record<string, unknown>): void => void got.push({ ...(set ? { set } : {}), ...(was ? { was } : {}) });
  const save: Save | Handlers = form === "function" ? async (cs) => (cs.changes.forEach((c) => once(c.set, c.was)), mode === "server" ? { keys: cs.changes.flatMap((c) => (c.ref === undefined ? [] : [{ ref: c.ref, key: c.key ?? "s1" }])) } : undefined)
    : { createTask: async (row) => (once(row), answer(row)), deleteTask: async (_k, { was }) => once(undefined, was), createLink: async (row) => (once(row), answer(row)), deleteLink: async (_k, { was }) => once(undefined, was) };
  new SaveQueue(app, save, (e) => errors.push(e), keyRules(app, mode, undefined, NAMES, undefined, calendar)).add([commit(1, ...changes)]);
  await settle();
  return { got, errors, log: app.log };
}

for (const form of ["function", "handlers"] as const) {
  for (const mode of ["chart", "server"] as const) {
    test(`a create and a delete on the first calendar with no key leave calendar out of the host's row, with a key or without (${form}, keys: ${mode})`, async () => {
      const { got, errors } = await reach(form, mode, [create(5, { calendar: SLOT(0), meta: SLOT(0) }), create(6, { calendar: SLOT(0) }, "t9"), gone(7, { calendar: SLOT(0) })]);
      expect(errors).toEqual([]);
      expect(got).toMatchObject([{ set: { name: "Task 5", meta: SLOT(0) } },{ set: { name: "Task 6" } }, { was: { name: "x" } }]);
      expect(got.flatMap((g) => Object.keys({ ...g.set, ...g.was }))).not.toContain("calendar");
    });

    test(`a create or delete on any other calendar with no key, or a link with one, is put back with the reason and save is not called (${form}, keys: ${mode})`, async () => {
      const cases: [Change, number][] = [[create(5, { calendar: SLOT(2) }), 2], [create(6, { calendar: SLOT(1) }, "t9"), 1], [gone(7, { calendar: SLOT(3) }), 3], [lag("create", SLOT(0)), 0], [lag("delete", SLOT(4)), 4]];
      for (const [change, n] of cases) {
        const { got, errors } = await reach(form, mode, [change]);
        expect(got).toEqual([]);
        expect(errors).toMatchObject([{ reason: "result", message: `this row or link is on calendar ${n}, which has no key; give every calendar a key` }]);
      }
    });

    test(`a calendar or lag calendar with a text key, and a custom field that holds { calendar: 3 }, reach the host as they are (${form}, keys: ${mode})`, async () => {
      const { got, errors } = await reach(form, mode, [create(5, { calendar: "work", meta: SLOT(0) }, "t9"), gone(6, { meta: SLOT(3) }), lag("create", { calendar: "work" }), lag("delete", "24h")]);
      expect(errors).toEqual([]);
      expect(got).toMatchObject([{ set: { calendar: "work", meta: SLOT(0) } }, { was: { meta: SLOT(3) } }, { set: { lagCalendar: { calendar: "work" } } }, { was: { lagCalendar: "24h" } }]);
    });
  }

  test(`a host that names the calendar cal gets no cal for slot 0, a put-back for another slot, and its own calendar member untouched (${form})`, async () => {
    const first = await reach(form, "chart", [create(5, { cal: SLOT(0), calendar: SLOT(3) })], "cal");
    expect(first.errors).toEqual([]);
    expect(first.got).toMatchObject([{ set: { calendar: SLOT(3) } }]);
    expect(first.got[0]!.set).not.toHaveProperty("cal");
    const other = await reach(form, "chart", [create(5, { cal: SLOT(2) })], "cal");
    expect(other.got).toEqual([]);
    expect(other.errors).toMatchObject([{ message: "this row or link is on calendar 2, which has no key; give every calendar a key" }]);
  });
}

test("with save, a row with no key or the key another row of its kind holds is refused by name", () => {
  expect(keyMistake("task", [{ key: "a" }, { key: "b" }])).toBeUndefined();
  expect(keyMistake("task", undefined)).toBeUndefined();
  expect(keyMistake("task", [{ key: "a" }, {}])).toMatch(/^noKey: .*task 1 \(from 0\)/);
  expect(keyMistake("link", [{ key: "a" }, { key: "a" }])).toMatch(/^duplicateKey: two links have the key "a"/);
});
