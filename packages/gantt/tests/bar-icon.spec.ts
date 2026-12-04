import { expect, test } from "./support/gantt";
import { placedLabels } from "./support/view";

test("update places only the named task's icon and refuses an unknown icon without changing it", async ({ g, page }) => {
  await g.open({ n: 20, params: { barText: "{percent}%", barTextPosition: "right" } });
  const leaves = await page.evaluate(() => (JSON.parse(window.gantt!.app.table_rows(0, 24)) as number[][]).filter((row) => row[5] === 0).map((row) => row[0]!));
  const task = (await placedLabels(page)).find((label) => leaves.includes(label.task) && label.gap > label.textW + 30)!.task;
  expect(await page.evaluate((task) => window.gantt!.api!.commands.assignKey({ task }, "icon-task"), task)).toMatchObject({ ok: true });
  expect(await page.evaluate(() => window.gantt!.api!.update([{ key: "icon-task", icon: "star" }]))).toEqual({ ok: true, updated: 1 });
  await g.nextFrame(3);
  const labels = await placedLabels(page);
  const label = labels.find((label) => label.task === task)!;
  expect([label.icon, label.lead > 0]).toEqual(["star", true]);
  expect(labels.filter((label) => label.task !== task).length).toBeGreaterThan(0);
  expect(labels.filter((label) => label.task !== task).every((label) => label.icon === null)).toBe(true);
  expect(await page.evaluate(() => window.gantt!.api!.update([{ key: "icon-task", icon: "bogus" } as never]))).toMatchObject({ ok: false, reason: "badValue", record: 0, member: "icon", key: "icon-task", message: expect.stringContaining("flag, star, warning, check, dot") });
  await g.nextFrame(3);
  expect((await placedLabels(page)).find((label) => label.task === task)!.icon).toBe("star");
});
