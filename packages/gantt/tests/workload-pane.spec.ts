import { createServer, type ViteDevServer } from "vite";
import { fileURLToPath } from "node:url";
import { expect, test, type Page } from "@playwright/test";
import type { Gantt } from "../src/index";
import { chromePath } from "./support/knobs";

declare global { interface Window { paneChart: Gantt; mountPane(): Promise<void> } }
const HOST = `<!doctype html><html><body style="margin: 0"><div id="app" class="gantt" tabindex="0" style="width: 1000px; height: 500px"></div><script type="module">
  import { mount } from "/src/index.ts";
  window.mountPane = async () => { window.paneChart = await mount(document.getElementById("app"), { forceWebgl: true, tasks: [
    { id: "a", name: "A", start: "2026-03-02", duration: 2, resources: ["Crew"] },
    { id: "b", name: "B", start: "2026-03-02", duration: 2, resources: [{ name: "Crew", units: 50 }] }
  ] }); };
  window.ready = true;
</script></body></html>`;
let server: ViteDevServer;
let base = "";
test.beforeAll(async () => {
  server = await createServer({ root: fileURLToPath(new URL("..", import.meta.url)), logLevel: "silent", server: { host: "127.0.0.1", port: 0, strictPort: false } });
  await server.listen(); base = server.resolvedUrls!.local[0]!;
});
test.afterAll(async () => server.close());
test.use({ launchOptions: { executablePath: chromePath(), args: ["--ignore-gpu-blocklist", "--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--enable-unsafe-webgpu"] } });

/** How many pixels of the canvas's bottom `height` rows are the critical fill of an over-booked cell. */
async function redInBottom(page: Page, height: number): Promise<number> {
  await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
  const png = (await page.locator("#app canvas").first().screenshot()).toString("base64");
  return page.evaluate(async ({ png, height }) => {
    const bitmap = await createImageBitmap(await (await fetch(`data:image/png;base64,${png}`)).blob());
    const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
    const context = canvas.getContext("2d")!;
    context.drawImage(bitmap, 0, 0);
    const { data } = context.getImageData(0, bitmap.height - height, bitmap.width, height);
    let red = 0;
    for (let i = 0; i < data.length; i += 4) if (Math.abs(data[i]! - 0xe0) < 8 && Math.abs(data[i + 1]! - 0x4f) < 8 && Math.abs(data[i + 2]! - 0x47) < 8) red++;
    return red;
  }, { png, height });
}

test("the workload pane draws a row per resource under the chart, and a rejected word changes nothing", async ({ page }) => {
  await page.route(`${base}host.html`, (route) => route.fulfill({ contentType: "text/html", body: HOST }));
  await page.goto(`${base}host.html`);
  await page.waitForFunction(() => (window as unknown as { ready?: boolean }).ready === true, undefined, { timeout: 120_000 });
  await page.evaluate(() => window.mountPane());
  const app = () => page.evaluate(() => ({ pane: window.gantt!.app.workload_pane(), rows: JSON.parse(window.gantt!.app.status()).rows as number[] }));
  expect(await app()).toMatchObject({ pane: "" });
  const rowHeight = await page.evaluate(() => JSON.parse(window.gantt!.app.status()).rowHeight as number);
  const paneHeight = Math.round(5 * rowHeight);
  expect(await redInBottom(page, paneHeight)).toBe(0);
  expect(await page.evaluate(() => window.gantt!.app.set_workload_pane("month"))).toBe(false);
  expect((await app()).pane).toBe("");
  expect(await page.evaluate(() => window.gantt!.app.set_workload_pane("day"))).toBe(true);
  expect((await app()).pane).toBe("day");
  expect(await redInBottom(page, paneHeight)).toBeGreaterThan(500);
  expect(await page.evaluate(() => window.gantt!.app.set_workload_pane(""))).toBe(true);
  expect(await redInBottom(page, paneHeight)).toBe(0);
});
