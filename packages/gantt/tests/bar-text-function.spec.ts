import { expect, test } from "./support/gantt";
import { placedLabels } from "./support/view";

test("barText functions follow a task's name through an edit and undo", async ({ g }) => {
  await g.open({ params: { barTextFn: "1" } });
  const labels = await placedLabels(g.page);
  expect(labels.length).toBeGreaterThan(3);
  for (const label of labels) {
    expect(label.text.startsWith("#")).toBe(true);
    expect(label.text.endsWith(` ${label.expect}`)).toBe(true);
  }
  const leaf = await g.page.evaluate((tasks) => {
    const rows = JSON.parse(window.gantt!.app.table_rows(0, 24)) as [number, string, string, number | null, boolean, number][];
    const row = rows.findIndex((r) => r[5] === 0 && tasks.includes(r[0]));
    return { row, task: rows[row][0] };
  }, labels.map(({ task }) => task));
  const old = labels.find(({ task }) => task === leaf.task)!;
  await g.page.locator(`#table-rows .row[data-row="${leaf.row}"] > .name`).click();
  await g.nextFrame(2);
  await g.page.keyboard.press("Enter");
  await g.page.getByRole("textbox", { name: /Task name/ }).fill("Renamed");
  await g.page.keyboard.press("Enter");
  const text = async () => (await placedLabels(g.page)).find(({ task }) => task === leaf.task)?.text;
  await expect.poll(text).toBe(old.text.slice(0, -old.expect.length) + "Renamed");
  await g.page.keyboard.press("Control+z");
  await expect.poll(text).toBe(old.text);
});
