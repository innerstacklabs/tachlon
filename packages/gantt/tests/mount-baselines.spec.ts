import { createServer, type ViteDevServer } from "vite";
import { fileURLToPath } from "node:url";
import { expect, test, type Page } from "@playwright/test";
import { chromePath } from "./support/knobs";
// tl#2086: `mount` takes `baselines` and `baseline`; the chart compares against that one from its first frame, and a restart to WebGL2 keeps what it holds, not what `mount` was given.
interface Chart { backend(): string; state(): { baseline: { rows: number } | null; unsaved: boolean }; download(): Promise<void>; commands: { undo(): boolean | undefined; clearBaseline(): unknown } }
type Win = { __host: { saves: number; chart?: Chart; mount(options: object): Promise<Chart> }; gantt: { failNextFrame(panic: boolean): void; status(): { frames: number }; app: { table_rows(a: number, b: number): string } } };
const HOST = `<!doctype html><html><body><div id="app" class="gantt" tabindex="0" style="width: 1000px; height: 500px"></div><script type="module">
  import { mount } from "/src/index.ts"; const host = (window.__host = { saves: 0, mount: async (o) => (host.chart?.destroy(), (host.chart = await mount(document.getElementById("app"), { ...o, save: async () => void (host.saves += 1) }))) });
</script></body></html>`;
const TASKS = [{ id: "a", key: "t1", name: "Dig", start: "2026-03-02", duration: 5 }, { id: "b", key: "t2", name: "Pour", start: "2026-03-09", duration: 3 }];
const early = { name: "early", records: [{ key: "t1", start: "2026-03-04T08:00", finish: "2026-03-10T17:00" }] };
const late = { name: "late", records: [{ key: "t1", start: "2026-03-09T07:00", finish: "2026-03-13T09:00" }] };
let server: ViteDevServer;
test.beforeAll(async () => { server = await createServer({ root: fileURLToPath(new URL("..", import.meta.url)), logLevel: "silent", server: { host: "127.0.0.1", port: 0 } }); await server.listen(); });
test.afterAll(async () => { await server.close(); }), test.use({ launchOptions: { executablePath: chromePath(), args: ["--ignore-gpu-blocklist", "--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--enable-unsafe-webgpu"] } });
async function open(page: Page): Promise<void> {
  await page.route(`${server.resolvedUrls!.local[0]}host.html`, (route) => route.fulfill({ contentType: "text/html", body: HOST }));
  await page.goto(`${server.resolvedUrls!.local[0]}host.html`);
  await page.waitForFunction(() => (window as unknown as Partial<Win>).__host !== undefined, undefined, { timeout: 120_000 });
}
async function read(page: Page, frames = 3) {
  await page.waitForFunction((n) => { try { return (window as unknown as Win).gantt.status().frames >= n; } catch { return false; } }, frames, { timeout: 60_000 });
  return page.evaluate(() => { const w = window as unknown as Win, c = w.__host.chart!; return { cells: (JSON.parse(w.gantt.app.table_rows(0, 1)) as unknown[][])[0]!.slice(6, 8), rows: c.state().baseline?.rows ?? null, mark: c.state().unsaved, undone: c.commands.undo() ?? false, saves: w.__host.saves }; });
}
const mounted = async (page: Page, options: object) => (await page.evaluate((o) => (window as unknown as Win).__host.mount(o).then(() => 0), { tasks: TASKS, ...options }), read(page));
test("two baselines compare against the named one from the first frame, with no Undo step, unsaved mark or save call", async ({ page }) => {
  await open(page);
  const first = await mounted(page, { baselines: [early, late], baseline: "early" });
  expect(first, "positive reading: the named baseline draws its variance").toMatchObject({ rows: 1, cells: ["-2d", "-2d"], mark: false, undone: false, saves: 0 });
  expect((await mounted(page, { baselines: [early, late], baseline: "late" })).cells, "the other name compares against the other one").toEqual(["-5d", "-4.1d"]);
  expect((await mounted(page, { baselines: [early, late] })).cells, "no name compares against the last one given").toEqual(["-5d", "-4.1d"]);
});
test("an empty name and an unknown choice reject mount with a MountError", async ({ page }) => {
  await open(page);
  const reject = (options: object) => page.evaluate((o) => (window as unknown as Win).__host.mount(o).then(() => "mounted", (e: Error & { stage: string }) => `${e.name} ${e.stage}: ${e.message}`), { tasks: TASKS, ...options });
  expect(await reject({ baselines: [{ ...early, name: "" }] })).toMatch(/^MountError schedule: .*badValue of name/);
  expect(await reject({ baselines: [early], baseline: "zz" })).toMatch(/^MountError schedule: .*unknownBaseline/);
  expect(await reject({ baselines: [early], baseline: "" })).toMatch(/^MountError schedule: .*badValue of name/);
});
test("baselines null from untyped JavaScript rejects mount with a MountError", async ({ page }) => {
  await open(page);
  const rejected = await page.evaluate((o) => (window as unknown as Win).__host.mount(o).then(() => "mounted", (e: Error & { stage: string }) => `${e.name} ${e.stage}: ${e.message}`), { tasks: TASKS, baselines: null });
  expect(rejected).toMatch(/^MountError schedule: baselines is a list/);
});
/** Mount on WebGPU with both baselines, clear and save if `clear`, make the next frame fail, and read the chart once it draws on WebGL2. */
async function restarted(page: Page, clear: boolean) {
  await open(page);
  test.skip(!(await page.evaluate(() => "gpu" in navigator)), "this browser has no WebGPU to lose");
  await Promise.all([clear ? page.waitForEvent("download") : undefined, page.evaluate(async ([o, clear]) => {
    const w = window as unknown as Win, chart = await w.__host.mount(o as object);
    if (chart.backend() !== "WebGPU") throw new Error("mounted on WebGL2, so there is no WebGPU frame to fail");
    if (clear) (chart.commands.clearBaseline(), await chart.download());
    w.gantt.failNextFrame(false);
  }, [{ tasks: TASKS, baselines: [early, late], baseline: "early" }, clear] as const)]);
  await page.waitForFunction(() => { try { const w = window as unknown as Win; return w.__host.chart!.backend() === "WebGL2" && w.gantt.status().frames >= 5; } catch { return false; } }, undefined, { timeout: 60_000 });
  return read(page, 5);
}
test("after a restart to WebGL2 the selection is the same", async ({ page }) => {
  expect(await restarted(page, false)).toMatchObject({ rows: 1, cells: ["-2d", "-2d"] });
});
test("after clear, save and a restart nothing is compared", async ({ page }) => {
  expect(await restarted(page, true), "the baselines the host cleared and saved do not come back").toMatchObject({ rows: null, cells: [null, null] });
});
