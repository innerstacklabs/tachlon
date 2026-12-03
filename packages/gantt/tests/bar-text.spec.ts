import { expect, test } from "./support/gantt";
import { placedLabels } from "./support/view";

test("the barText mount option puts its template on every bar, built from that bar's own task", async ({ g }) => {
  await g.open({ params: { barText: "{name} · {percent}%" } });
  const labels = await placedLabels(g.page);
  expect(labels.length).toBeGreaterThan(3);
  for (const label of labels) expect(label.text).toMatch(/ · \d+%$/);
  for (const label of labels) expect(label.text.startsWith(label.expect)).toBe(true);
});
