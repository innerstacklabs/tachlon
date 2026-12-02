import { createServer, type ViteDevServer } from "vite";
import { fileURLToPath } from "node:url";
import { expect, test, type Page } from "@playwright/test";
import type { Gantt } from "../src/index";
import { chromePath } from "./support/knobs";

// tl#329: a page's rows carry `resources`, and `update`, `hostEdit` and `setData` change them in place; a reload of the saved rows shows them.
declare global {
  interface Window { resChart: Gantt; mountRes(options: Record<string, unknown>): Promise<void> }
}
const HOST = `<!doctype html><html><body style="margin: 0"><div id="app" class="gantt" tabindex="0" style="width: 1000px; height: 500px"></div><script type="module">
  import { mount } from "/src/index.ts";
  window.mountRes = async (options) => { window.resChart = await mount(document.getElementById("app"), { forceWebgl: true, ...options }); };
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

const rows = () => [{ id: "a", key: "ka", name: "A", start: "2026-03-02", duration: 2, resources: ["Crew A", { name: "Crew B", units: 50 }] }, { id: "b", key: "kb", name: "B", start: "2026-03-02", duration: 2 }];
const held = (page: Page) => page.evaluate(() => window.resChart.snapshot().tasks.map((t) => t.resources ?? null));

test("a mounted list is held and saved, update replaces it in place, and hostEdit is one undo step", async ({ page }) => {
  await page.route(`${base}host.html`, (route) => route.fulfill({ contentType: "text/html", body: HOST }));
  await page.goto(`${base}host.html`);
  await page.waitForFunction(() => (window as unknown as { ready?: boolean }).ready === true, undefined, { timeout: 120_000 });
  await page.evaluate((tasks) => window.mountRes({ tasks }), rows());
  const first = [{ name: "Crew A", units: 100 }, { name: "Crew B", units: 50 }];
  expect(await held(page), "mount reads the list").toEqual([first, null]);
  expect(await page.evaluate(() => window.resChart.update([{ key: "kb", resources: ["Crew C"] }]))).toEqual({ ok: true, updated: 1 });
  expect(await held(page), "update sets a task's whole list").toEqual([first, [{ name: "Crew C", units: 100 }]]);
  expect(await page.evaluate(() => window.resChart.hostEdit([{ key: "ka", resources: [] }]))).toEqual({ ok: true, updated: 1 });
  expect(await held(page)).toEqual([null, [{ name: "Crew C", units: 100 }]]);
  expect(await page.evaluate(() => window.resChart.commands.undo())).toBe(true);
  expect(await held(page), "one Undo puts the list back").toEqual([first, [{ name: "Crew C", units: 100 }]]);
  expect(await page.evaluate(() => window.resChart.update([{ key: "ka", resources: [{ name: "Crew A", units: 5000 }] }]))).toMatchObject({ ok: false, reason: "badValue", message: expect.stringContaining("resources[0].units") });
});
