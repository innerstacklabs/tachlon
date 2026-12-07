// Keyboard focus on a row's collapse button survives the table's rebuild (tachlon#381); a clicked chevron still hands focus to the root.
import type { Page } from "@playwright/test";
import { expect, test } from "./support/gantt";

test.use({ webgl: true, viewport: { width: 1280, height: 420 } });

interface Seen { rebuilt: number; scrolled: number; focused: string | null; scrollTop: number }

const where = (page: Page) =>
  page.evaluate(() => {
    const el = document.activeElement;
    return { chevron: el?.classList.contains("disclosure") === true, root: el?.classList.contains("gantt") === true, row: el?.closest<HTMLElement>(".row")?.dataset.row ?? null };
  });

/** Count the rebuilds of the rows, note the table's scroll at each one and the row of the chevron that last took focus. */
const watch = (page: Page) =>
  page.evaluate(() => {
    const rows = document.getElementById("table-rows")!;
    const w = window as unknown as { seen: Seen };
    w.seen = { rebuilt: 0, scrolled: 0, focused: null, scrollTop: 0 };
    const replace = rows.replaceChildren.bind(rows);
    rows.replaceChildren = (...nodes) => {
      w.seen.rebuilt += 1;
      w.seen.scrolled = document.getElementById("table-body")!.scrollTop;
      replace(...nodes);
    };
    rows.addEventListener("focusin", (e) => (w.seen.focused = (e.target as HTMLElement).closest<HTMLElement>(".row")?.dataset.row ?? null));
  });

const seen = (page: Page): Promise<Seen> => page.evaluate(() => ({ ...(window as unknown as { seen: Seen }).seen, scrollTop: document.getElementById("table-body")!.scrollTop }));

test("Tab past the last drawn collapse button keeps focus on that row's button, without scrolling", async ({ g }) => {
  const { page } = g;
  await g.open({ n: 200 });
  await page.locator("#table-rows .disclosure").first().focus();
  await watch(page);
  for (let i = 0; i < 40 && (await seen(page)).rebuilt === 0; i += 1) {
    await page.keyboard.press("Tab");
    await g.nextFrame(2);
  }
  const after = await seen(page);
  expect(after.rebuilt, "the Tabs scrolled the rows out of the drawn window").toBeGreaterThan(0);
  expect(await where(page), "focus stays on the chevron").toMatchObject({ chevron: true, root: false, row: after.focused });
  expect(after.scrollTop, "the restore does not scroll").toBe(after.scrolled);
});

test("a wheel scroll that redraws the rows keeps focus on the button of a row still drawn, without scrolling", async ({ g }) => {
  const { page } = g;
  await g.open({ n: 200 });
  await page.locator("#table-rows .disclosure").nth(2).focus();
  await watch(page);
  const focused = (await where(page)).row;
  const body = (await page.locator("#table-body").boundingBox())!;
  await page.mouse.move(body.x + 20, body.y + 100);
  await page.mouse.wheel(0, (await g.status()).rowHeight * 7);
  await expect.poll(async () => (await seen(page)).rebuilt, "the wheel redraws the rows").toBeGreaterThan(0);
  expect(await where(page), "focus stays on the same row's chevron").toMatchObject({ chevron: true, row: focused });
  const after = await seen(page);
  expect(after.scrollTop, "the restore does not scroll").toBe(after.scrolled);
});

test("Enter on a collapse button keeps focus on the same row's button", async ({ g }) => {
  const { page } = g;
  await g.open({ n: 200 });
  const chevron = page.locator("#table-rows .disclosure").first();
  const row = await chevron.evaluate((el) => el.closest<HTMLElement>(".row")!.dataset.row);
  const was = await chevron.getAttribute("aria-expanded");
  await chevron.focus();
  await watch(page);
  await page.keyboard.press("Enter");
  await expect(page.locator(`#table-rows .row[data-row="${row}"] .disclosure`)).not.toHaveAttribute("aria-expanded", was!);
  expect(await where(page)).toMatchObject({ chevron: true, row });
});

test("a click on a chevron still leaves focus on the chart root", async ({ g }) => {
  const { page } = g;
  await g.open({ n: 200 });
  const chevron = page.locator("#table-rows .disclosure").first();
  const was = await chevron.getAttribute("aria-expanded");
  await chevron.click();
  await expect(page.locator("#table-rows .disclosure").first()).not.toHaveAttribute("aria-expanded", was!);
  expect(await where(page)).toMatchObject({ chevron: false, root: true });
});
