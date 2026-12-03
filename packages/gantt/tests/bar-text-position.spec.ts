import { expect, test } from "./support/gantt";
import { drawnBars } from "./support/label-geometry";
import { placedLabels } from "./support/view";

test("barTextPosition keeps every placed label on the chosen side of its bar", async ({ g }) => {
  for (const position of ["inside", "left", "right"] as const) {
    await g.open({ n: 20, params: { barTextPosition: position } });
    if (position === "left") {
      const box = await g.box();
      await g.page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
      await g.page.mouse.wheel(-box.width / 2, 0);
      await g.nextFrame(3);
    }
    const labels = await placedLabels(g.page);
    const bars = await drawnBars(g.page);
    const dpr = await g.page.evaluate(() => window.devicePixelRatio);
    expect(labels.length, position).toBeGreaterThan(0);
    for (const label of labels) {
      expect(label.placement).toBe(position);
      const bar = bars.find((candidate) => candidate.task === label.task)!;
      expect(bar, `bar for task ${label.task}`).toBeDefined();
      const end = label.x + label.textW * dpr;
      if (position === "inside") {
        expect(label.x).toBeGreaterThanOrEqual(bar.x);
        expect(end).toBeLessThanOrEqual(bar.x + bar.width + 1);
      } else if (position === "left") expect(end).toBeLessThanOrEqual(bar.x);
      else expect(label.x).toBeGreaterThanOrEqual(bar.x + bar.width);
    }
  }
});
