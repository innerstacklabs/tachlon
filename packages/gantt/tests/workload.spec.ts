import { createServer, type ViteDevServer } from "vite";
import { fileURLToPath } from "node:url";
import { expect, test } from "@playwright/test";
import type { Gantt } from "../src/index";
import { chromePath } from "./support/knobs";

declare global { interface Window { wlChart: Gantt; mountWl(): Promise<void> } }
const HOST = `<!doctype html><html><body style="margin: 0"><div id="app" class="gantt" tabindex="0" style="width: 1000px; height: 500px"></div><script type="module">
  import { mount } from "/src/index.ts";
  window.mountWl = async () => { window.wlChart = await mount(document.getElementById("app"), { forceWebgl: true, tasks: [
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

test("workload reads day and week cells and refuses invalid queries without editing", async ({ page }) => {
  await page.route(`${base}host.html`, (route) => route.fulfill({ contentType: "text/html", body: HOST }));
  await page.goto(`${base}host.html`);
  await page.waitForFunction(() => (window as unknown as { ready?: boolean }).ready === true, undefined, { timeout: 120_000 });
  await page.evaluate(() => window.mountWl());
  const before = await page.evaluate(() => ({ state: window.wlChart.state(), revision: JSON.parse(window.gantt!.app.status()).revision }));
  expect(await page.evaluate(() => window.wlChart.workload({ by: "day", from: "2026-03-02", to: "2026-03-05" }))).toEqual([{ resource: "Crew", cells: [{ percent: 150, over: true }, { percent: 150, over: true }, { percent: 0, over: false }] }]);
  const week = await page.evaluate(() => window.wlChart.workload({ by: "week", from: "2026-03-02", to: "2026-03-09" }));
  expect(week).toEqual([{ resource: "Crew", cells: [{ percent: 300 / 7, over: false }] }]);
  expect(week[0]!.cells[0]!.over).toBe(week[0]!.cells[0]!.percent > 100);
  for (const [by, from, to, reason] of [["month", "2026-03-02", "2026-03-05", "by"], ["day", "2026-03-05", "2026-03-02", "to must be after from"], ["day", "2026-03-02", "2036-03-10", "3660"], ["day", "2026-02-30", "2026-03-05", "from"], [null, "2026-03-02", "2026-03-05", "each text"]] as const) {
    const message = await page.evaluate(({ by, from, to }) => {
      try { window.wlChart.workload({ by, from, to } as Parameters<Gantt["workload"]>[0]); return "returned"; }
      catch (err) { return err instanceof Error ? err.message : String(err); }
    }, { by, from, to });
    expect(message).toContain(reason);
  }
  expect(await page.evaluate(() => ({ state: window.wlChart.state(), revision: JSON.parse(window.gantt!.app.status()).revision }))).toEqual(before);
});
