import { createServer, type ViteDevServer } from "vite";
import { fileURLToPath } from "node:url";
import { expect, test, type Page } from "@playwright/test";
import type { Gantt } from "../src/index";
import { chromePath } from "./support/knobs";

// The host's capability profile (`mount`'s `capabilities`, `Gantt.setCapabilities`): a kind of change the host turned off is refused on the page, with the sentence that says so, and the schedule stays as it was.
declare global {
  interface Window {
    capChart: Gantt;
    mountCaps(options: Record<string, unknown>): Promise<unknown>;
  }
}
const HOST = `<!doctype html><html><body style="margin: 0"><div id="app" class="gantt" tabindex="0" style="width: 1000px; height: 500px"></div><script type="module">
  import { mount } from "/src/index.ts";
  window.mountCaps = async (options) => (window.capChart = await mount(document.getElementById("app"), { schedule: { demo: 30 }, forceWebgl: true, ...options }));
  window.ready = true;
</script></body></html>`;
let server: ViteDevServer;
let base = "";
test.beforeAll(async () => {
  server = await createServer({ root: fileURLToPath(new URL("..", import.meta.url)), logLevel: "silent", server: { host: "127.0.0.1", port: 0, strictPort: false } });
  await server.listen();
  base = server.resolvedUrls!.local[0]!;
});
test.afterAll(async () => server.close());
test.use({ launchOptions: { executablePath: chromePath(), args: ["--ignore-gpu-blocklist", "--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--enable-unsafe-webgpu"] } });

async function openHost(page: Page): Promise<void> {
  await page.route(`${base}host.html`, (route) => route.fulfill({ contentType: "text/html", body: HOST }));
  await page.goto(`${base}host.html`);
  await page.waitForFunction(() => (window as unknown as { ready?: boolean }).ready === true, undefined, { timeout: 120_000 });
}
const mountCaps = async (page: Page, options: Record<string, unknown>): Promise<void> => {
  await openHost(page);
  await page.evaluate((o) => window.mountCaps(o).then(() => undefined), options);
};
const doc = (page: Page): Promise<string> => page.evaluate(() => JSON.stringify(window.capChart.toDocument()));
async function typeDuration(page: Page): Promise<void> {
  await page.locator("#table-rows .row").nth(6).locator(".dur").dblclick();
  await page.locator("#table-rows input.cell-edit").fill("17");
  await page.keyboard.press("Enter");
}

test("a profile that turns off dates refuses a typed duration with its sentence, and setCapabilities(undefined) lets it through", async ({ page }) => {
  await mountCaps(page, { capabilities: { editable: { dates: false } } });
  const before = await doc(page);
  await typeDuration(page);
  await expect(page.locator("#table-rows .cell-error")).toHaveText("Changing dates and durations is not allowed.");
  expect(await doc(page), "the schedule is as it was").toBe(before);
  await page.evaluate(() => window.capChart.setCapabilities(undefined));
  await typeDuration(page);
  await expect(page.locator("#table-rows .row").nth(6).locator(".dur")).toHaveText(/17/);
  expect(await doc(page), "an allowed edit applies").not.toBe(before);
});

/** Click a duration cell, open its editor with F2, replace the text, and press Enter. */
async function typeDurationByKeys(page: Page, text: string): Promise<void> {
  await page.locator("#table-rows .row").nth(6).locator(".dur").click();
  await page.keyboard.press("F2");
  await expect(page.locator("#table-rows input.cell-edit")).toBeVisible();
  await page.keyboard.press("Control+a");
  await page.keyboard.type(text);
  await page.keyboard.press("Enter");
}
/** What `App.set_task_fields` or `App.set_start_text` (the calls the task dialog and the Start cell make) throws, or "" when it applied. */
const thrown = (page: Page, method: "set_task_fields" | "set_start_text", task: number, arg: unknown): Promise<string> =>
  page.evaluate(([m, t, a]) => {
    try { (window.gantt!.app as unknown as Record<string, (t: number, a: unknown) => unknown>)[m as string]!(t as number, a); return ""; } catch (e) { return (e as Error).message; }
  }, [method, task, arg] as const);

test("a duration typed through the cell cursor is refused with the profile's sentence", async ({ page }) => {
  await mountCaps(page, { capabilities: { editable: { dates: false } } });
  const before = await doc(page);
  await typeDurationByKeys(page, "17");
  await expect(page.locator("#table-rows .cell-error")).toHaveText("Changing dates and durations is not allowed.");
  expect(await doc(page), "the schedule is as it was").toBe(before);
});

const dragBar = async (page: Page): Promise<void> => {
  const bar = await page.evaluate(() => {
    const { x, y, width, height } = (window.gantt!.app.test_bar_rects() as Record<string, number>[])[2]!;
    const box = document.getElementById("timeline")!.getBoundingClientRect();
    return { x: box.x + (x! + width! / 2) / devicePixelRatio, y: box.y + (y! + height! / 2) / devicePixelRatio };
  });
  await page.mouse.move(bar.x, bar.y);
  await page.mouse.down();
  await page.mouse.move(bar.x + 60, bar.y, { steps: 6 });
  await page.mouse.up();
};

test("a profile that turns off bar moves refuses a bar drag and says so in the drag note", async ({ page }) => {
  await mountCaps(page, { capabilities: { gestures: { barMove: false } } });
  const before = await doc(page);
  await dragBar(page);
  await expect(page.locator("#drag-note")).toHaveText("Moving a bar is not allowed.");
  expect(await doc(page), "the schedule is as it was").toBe(before);
});

test("a chart mounted with the issue's four settings refuses what the host cannot store, and still takes 2h", async ({ page }) => {
  await mountCaps(page, { capabilities: { perTask: 1, durationStep: "hours", lagStep: "hours", dates: "day", gestures: { barMove: false } } });
  const before = await doc(page);
  await typeDurationByKeys(page, "90m");
  await expect(page.locator("#table-rows .cell-error")).toHaveText("Saving allows durations in whole hours.");
  await page.keyboard.press("Escape");
  expect(await thrown(page, "set_start_text", 3, "2027-03-08 08:30")).toBe("Saving allows dates without a time of day.");
  await dragBar(page);
  await expect(page.locator("#drag-note")).toHaveText("Moving a bar is not allowed.");
  expect(await doc(page), "each refusal changed nothing").toBe(before);
  expect(await thrown(page, "set_task_fields", 2, { fnlt: "2027-03-08" }), "the first limit is stored").toBe("");
  const oneLimit = await doc(page);
  expect(await thrown(page, "set_task_fields", 2, { snlt: "2027-03-01" })).toContain("Saving allows date limits: at most 1 for a task.");
  expect(await doc(page), "the second limit changed nothing").toBe(oneLimit);
  await typeDurationByKeys(page, "2h");
  await expect(page.locator("#table-rows .cell-error")).toHaveCount(0);
  expect(await doc(page), "2h applies").not.toBe(oneLimit);
});

test("a host that words the refusals sees its own sentence for each kind of change it turned off", async ({ page }) => {
  const texts = { notAllowedBarMove: "Dieser Balken ist fest.", notAllowedDates: "Termine ändern geht hier nicht." };
  await mountCaps(page, { locale: "de", texts, capabilities: { gestures: { barMove: false }, editable: { dates: false } } });
  await dragBar(page);
  await expect(page.locator("#drag-note")).toHaveText(texts.notAllowedBarMove);
  await typeDuration(page);
  await expect(page.locator("#table-rows .cell-error")).toHaveText(texts.notAllowedDates);
});

test("a host words the disclosure buttons of the table's summaries", async ({ page }) => {
  await mountCaps(page, { texts: { collapse: "Zuklappen {name}", expand: "Aufklappen {name}" } });
  await expect(page.locator("#table-rows .disclosure").first()).toHaveAttribute("aria-label", /^(Zuklappen|Aufklappen) /);
});

test("a profile with a member the chart does not have rejects mount", async ({ page }) => {
  await openHost(page);
  await expect(page.evaluate(() => window.mountCaps({ capabilities: { gestures: { drag: false } } }))).rejects.toThrow(/gestures\.drag: unknown key/);
});
