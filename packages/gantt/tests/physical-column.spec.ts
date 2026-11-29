// The Physical % column (tl#2080): a fifth progress cell beside % complete, typed in the cell and kept apart from the derived percent.
// Real mouse and keyboard events; the app is only the oracle for what it holds.
import { readFileSync } from "node:fs";
import type { Locator, Page } from "@playwright/test";
import { type Gantt, expect, test } from "./support/gantt";

// An MS Project file whose tasks carry no actuals: two summaries, each with leaves of eight working hours.
const MSPDI = readFileSync(new URL("../../../crates/import/tests/fixtures/summary.xml", import.meta.url));

const row = (page: Page, name: string): Locator => page.locator("#table-rows .row", { has: page.locator(".name", { hasText: name }) });
const physical = (page: Page, task: number) => page.evaluate((t) => window.gantt!.app.task_physical(t), task);

async function openFile(g: Gantt): Promise<void> {
  const { page } = g;
  test.setTimeout(240_000);
  page.setDefaultTimeout(30_000);
  await g.open({ n: 1000 });
  await page.setInputFiles("#open-input", { name: "summary.xml", mimeType: "application/octet-stream", buffer: MSPDI });
  await page.waitForFunction(() => window.gantt!.status().epoch === 1, undefined, { timeout: 60_000 });
  await page.click("#progress-toggle");
  await page.waitForFunction(() => document.querySelector("#table-rows .row .physical") !== null);
}

/** Double-click the `cls` cell of `r` as a person does (an empty cell has no height, so the press goes to its column on the row's middle), replace the editor's text and press Enter. */
async function type(page: Page, r: Locator, cls: string, text: string): Promise<void> {
  await page.evaluate(() => new Promise<void>((done) => requestAnimationFrame(() => requestAnimationFrame(() => requestAnimationFrame(() => done())))));
  const at = await r.evaluate((rowEl, name) => {
    const body = document.getElementById("table-body")!;
    const cell = rowEl.querySelector(`:scope > .${name}`)!;
    const edge = body.getBoundingClientRect().right;
    if (cell.getBoundingClientRect().right > edge) body.scrollLeft += cell.getBoundingClientRect().right - edge + 8;
    const box = cell.getBoundingClientRect();
    const rowBox = rowEl.getBoundingClientRect();
    return { x: box.left + box.width / 2, y: rowBox.top + rowBox.height / 2 };
  }, cls);
  await page.mouse.dblclick(at.x, at.y);
  const input = r.locator(`.${cls} input.cell-edit`);
  await expect(input).toBeVisible();
  await input.fill(text);
  await input.press("Enter");
}

test("a_physical_percent_is_typed_beside_a_derived_percent_it_leaves_alone", async ({ g }) => {
  const { page } = g;
  await openFile(g);
  const child = row(page, "First child");
  const task = Number(await child.getAttribute("data-task"));

  const heads = await page.evaluate(() => {
    const left = (cls: string) => document.querySelector(`#table-head .cols > .${cls}`)!.getBoundingClientRect().left;
    return { text: document.querySelector("#table-head .cols > .physical")!.textContent, afterPercent: left("physical") > left("percent"), beforeActual: left("physical") < left("actual-start") };
  });
  expect(heads, "the head says Physical % and sits between % complete and Actual start").toEqual({ text: "Physical %", afterPercent: true, beforeActual: true });
  expect(await page.locator("#table-rows .row[data-kind='0'] .physical:not(:empty)").count(), "no task holds one yet, so none shows one").toBe(0);

  // 25% done by the remaining work: 2 of 8 hours, the rest left.
  await type(page, child, "actual-start", "2026-10-05");
  await type(page, child, "remaining", "6h");
  await expect(child.locator(".percent")).toHaveText("25%");

  await type(page, child, "physical", "50");
  await expect(child.locator(".physical")).toHaveText("50%");
  expect(await child.locator(".percent").textContent(), "the derived percent does not move").toBe("25%");
  expect(await child.locator(".remaining").textContent(), "the remaining work does not move").toBe("6h");

  await type(page, child, "physical", "12.5");
  await expect(child.locator(".physical")).toHaveText("12.5%");
  await page.keyboard.press("Control+z");
  await expect(child.locator(".physical")).toHaveText("50%");
  expect(await physical(page, task)).toBe("50%");

  await type(page, child, "physical", "101");
  await expect(child.locator(".physical input.cell-edit.invalid")).toBeVisible();
  await child.locator(".physical input").press("Escape");
  expect(await physical(page, task), "a refused value changes nothing").toBe("50%");

  await type(page, child, "physical", "");
  await expect(child.locator(".physical")).toHaveText("");
  expect(await physical(page, task)).toBe("");
});
