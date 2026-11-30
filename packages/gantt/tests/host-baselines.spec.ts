import type { Page } from "@playwright/test";
import { expect, test } from "./support/gantt";

// tl#2086: a host names the baselines it sets with `setBaseline(records, name)` and picks the one the chart compares against with
// `selectBaseline(name)`. The two baselines below put the task's finish one week apart, so its finish variance differs.

const week = (start: string, finish: string): { key: string; start: string; finish: string }[] => [{ key: "t1", start, finish }];
const EARLIER = week("2026-03-02T07:00", "2026-03-06T09:00");
const LATER = week("2026-03-09T07:00", "2026-03-13T09:00");

/** Give the first leaf row the key `t1` and return its task. */
const keyed = (page: Page): Promise<number> =>
  page.evaluate(() => {
    const task = Number(document.querySelector<HTMLElement>("#table-rows .row[data-kind='0']")!.dataset.task);
    if (window.gantt!.api!.commands.assignKey({ task }, "t1")?.ok !== true) throw new Error("assignKey refused");
    return task;
  });

const set = (page: Page, records: unknown, name: string): Promise<unknown> =>
  page.evaluate(([r, n]) => window.gantt!.api!.commands.setBaseline(r as never, n as string), [records, name] as const);

const select = (page: Page, name: string): Promise<unknown> => page.evaluate((n) => window.gantt!.api!.commands.selectBaseline(n), name);

/** Undo four times and say which presses undid a step. */
const undoes = (page: Page): Promise<boolean[]> => page.evaluate(() => [0, 1, 2, 3].map(() => window.gantt!.api!.commands.undo() ?? false));

test("selectBaseline moves the finish variance to the selected baseline's dates, and its repeat adds no Undo step", async ({ g }) => {
  await g.open({ n: 20 });
  const task = await keyed(g.page);
  const finish = async (): Promise<number> => {
    await g.nextFrame(3);
    const text = await g.page.locator(`#table-rows .row[data-task="${task}"] > .var-finish`).textContent();
    const days = Number(/^([+-]?\d+)d$/.exec(text ?? "")?.[1] ?? NaN);
    expect(Number.isFinite(days), `the finish variance reads "${text}"`).toBe(true);
    return days;
  };
  expect(await set(g.page, LATER, "later")).toEqual({ ok: true });
  const later = await finish();
  expect(await set(g.page, EARLIER, "earlier")).toEqual({ ok: true });
  expect(await finish(), "the baseline set last is the one compared").toBeGreaterThan(later);
  expect(await select(g.page, "later")).toEqual({ ok: true });
  expect(await finish()).toBe(later);
  expect(await select(g.page, "later"), "the selected one again").toEqual({ ok: true });
  expect(await undoes(g.page), "two sets and one select are the steps").toEqual([true, true, true, false]);
});

test("an unknown or empty name is refused, changes nothing and adds no Undo step", async ({ g }) => {
  await g.open({ n: 20 });
  await keyed(g.page);
  await set(g.page, EARLIER, "earlier");
  const refusals = await g.page.evaluate((records) => {
    const c = window.gantt!.api!.commands;
    return [c.selectBaseline("zz"), c.selectBaseline(""), c.selectBaseline(5 as never), c.setBaseline(records, ""), c.setBaseline(records, 5 as never), c.setBaseline(undefined, "x")].map((r) => (r?.ok === false ? r.reason : "ok"));
  }, EARLIER);
  expect(refusals).toEqual(["unknownBaseline", "badValue", "badValue", "badValue", "badValue", "badRecords"]);
  expect(await undoes(g.page), "only the one set is a step").toEqual([true, false, false, false]);
});

test("selectBaseline is refused while busy and does nothing after destroy", async ({ g }) => {
  await g.open({ n: 20 });
  await keyed(g.page);
  await set(g.page, EARLIER, "earlier");
  await g.page.locator("#table-rows .row .name").nth(3).dblclick();
  await expect(g.page.locator("#table-rows input")).toHaveCount(1);
  expect(await select(g.page, "earlier")).toMatchObject({ ok: false, reason: "busy" });
  await g.page.keyboard.press("Escape");
  expect(await g.page.evaluate(() => { const api = window.gantt!.api!; api.destroy(); return api.commands.selectBaseline("earlier"); })).toBeUndefined();
});
