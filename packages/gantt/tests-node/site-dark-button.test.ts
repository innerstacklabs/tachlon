// tl#2076sd: the live chart's Dark button sets data-theme on the chart that is mounted, which the chart watches. Opening the schedule again would drop the filter and the edits. Read as text, no page.
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { expect } from "@playwright/test";

const read = (path: string): string => readFileSync(new URL(`../../../${path}`, import.meta.url), "utf8");

test("the_dark_button_sets_the_theme_on_the_mounted_chart_and_opens_nothing", () => {
  const branch = /else if \(t === themeButton\) \{\n([\s\S]*?)\n  \}/.exec(read("apps/site/home.js"))?.[1] ?? "";
  expect(branch, "the theme branch is found").toContain('themeButton.setAttribute("aria-pressed"');
  expect(branch, "the theme goes on the mounted chart's element").toContain('stage.querySelector(".gantt").dataset.theme = theme;');
  expect(branch, "the chart is not opened again").not.toMatch(/\bshow\(/);
  expect(read("packages/gantt/src/theme.ts"), "the chart re-reads its theme when data-theme changes").toContain('attributeFilter: ["style", "class", "data-theme"]');
});
