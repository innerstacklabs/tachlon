import { expect, test } from "@playwright/test";
import { waitReady, waitSampleSettled } from "./support/page";

// The toolbar's Workload button (#331) opens the pane under the chart by week, Day switches it, a screen reader gets the pane's sentence, and the button closes it.
test("the Workload button opens the pane by week, Day switches it, and the button closes it", async ({ page }) => {
  await page.goto("/");
  await waitReady(page, { frames: 10, timeout: 180_000 });
  await waitSampleSettled(page, 120_000);
  const [button, day, week] = ["workload", "workload-day", "workload-week"].map((name) => page.locator(`[data-part=${name}]`));
  const said = page.locator("[data-part=workload-text]");
  const by = (): Promise<string | null> => page.evaluate(() => window.gantt!.api!.state().workload.by);
  await expect(button).toHaveAttribute("aria-label", "Workload");
  await expect(day).toBeHidden();
  await button.click();
  await expect(button).toHaveAttribute("aria-pressed", "true");
  await expect(week).toHaveAttribute("aria-pressed", "true");
  await expect(said).toHaveText(/^Workload, by week: .+, weeks over 100%: \d+ of \d+/);
  expect(await by()).toBe("week");
  await day.click();
  await expect(said).toHaveText(/^Workload, by day: .+, days over 100%: \d+ of \d+/);
  await button.click();
  await expect(button).toHaveAttribute("aria-pressed", "false");
  await expect(said).toHaveText("");
  expect(await by()).toBeNull();
});
