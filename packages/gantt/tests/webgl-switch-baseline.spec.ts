import { createServer, type ViteDevServer } from "vite";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";
import { fromTasks } from "../src/adapters/plain";
import { expect, test, type Page } from "@playwright/test";
import { chromePath } from "./support/knobs";
// A baseline a host sets is held by the chart, not by the file it was mounted on: once the schedule is saved the unsaved mark is off, and the
// WebGL2 restart used to start again from `schedule`, which holds no baseline. The mount is a keyed `.gantt` file, the one start a restart can repeat.
interface Chart {
  backend(): string;
  state(): { baseline: { rows: number } | null; unsaved: boolean; fileName: string | null };
  download(): Promise<void>;
  commands: { setBaseline(records: unknown[], name?: string): { ok?: boolean }; selectBaseline(name: string): { ok?: boolean } };
}
interface Hook { failNextFrame(panic: boolean): void; status(): { frames: number; backend: string }; app: { table_rows(a: number, b: number): string } }
type Win = { __host: { ready?: boolean; mount(options: object): Promise<Chart>; chart?: Chart }; gantt: Hook };
const HOST = `<!doctype html><html><body><div id="app" class="gantt" tabindex="0" style="width: 1000px; height: 500px"></div>
<script type="module">
  import { mount } from "/src/index.ts";
  window.__host = { ready: true, mount: async (options) => (window.__host.chart = await mount(document.getElementById("app"), options)) };
</script></body></html>`;
const FILE = Array.from(gzipSync(JSON.stringify(fromTasks({ tasks: [{ id: "a", key: "t1", name: "Dig", start: "2026-03-02", duration: 5 }, { id: "b", key: "t2", name: "Pour", start: "2026-03-09", duration: 3 }] }).document)));
const RECORD = { key: "t1", start: "2026-03-04T08:00", finish: "2026-03-10T17:00" };
let server: ViteDevServer;
let base = "";
test.beforeAll(async () => {
  server = await createServer({ root: fileURLToPath(new URL("..", import.meta.url)), logLevel: "silent", server: { host: "127.0.0.1", port: 0, strictPort: false } });
  base = (await server.listen()).resolvedUrls!.local[0]!;
});
test.afterAll(async () => { await server.close(); });
test.use({ launchOptions: { executablePath: chromePath(), args: ["--ignore-gpu-blocklist", "--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--enable-unsafe-webgpu"] } });
/** Mount on the file, set one baseline per name, save with `download()` (the mark goes off), and make the next WebGPU frame fail, all before the first frame. */
async function saveAndLose(page: Page, names: (string | undefined)[]) {
  await page.route(`${base}host.html`, (route) => route.fulfill({ contentType: "text/html", body: HOST }));
  await page.goto(`${base}host.html`);
  await page.waitForFunction(() => (window as unknown as Win).__host?.ready === true, undefined, { timeout: 120_000 });
  test.skip(!(await page.evaluate(() => "gpu" in navigator)), "this browser has no WebGPU to lose");
  const [download, before] = await Promise.all([
    page.waitForEvent("download"),
    page.evaluate(async ([file, record, names]) => {
      const w = window as unknown as Win;
      const chart = await w.__host.mount({ schedule: new File([new Uint8Array(file as number[])], "plan.gantt") });
      for (const name of names as string[]) if (chart.commands.setBaseline([record], name).ok !== true) throw new Error("setBaseline refused");
      const read = { rows: chart.state().baseline?.rows ?? null, fileName: chart.state().fileName };
      if (chart.backend() !== "WebGPU") throw new Error(`mounted on ${chart.backend()}, so there is no WebGPU frame to fail`); w.gantt.failNextFrame(false);
      await chart.download();
      return read;
    }, [FILE, RECORD, names] as const),
  ]);
  return { before, downloadName: download.suggestedFilename() };
}
/** Wait until the chart draws on WebGL2 after the switch, select `name` if given, then read the baseline, the file's name and a second download's name. */
async function afterRestart(page: Page, name?: string) {
  await page.waitForFunction(() => {
    try {
      const w = window as unknown as Win;
      return w.__host.chart?.backend() === "WebGL2" && w.gantt.status().frames >= 5;
    } catch {
      return false;
    }
  }, undefined, { timeout: 60_000 });
  const [download, after] = await Promise.all([
    page.waitForEvent("download"),
    page.evaluate(async (name) => {
      const w = window as unknown as Win;
      const chart = w.__host.chart!;
      const selected = name === undefined ? null : (chart.commands.selectBaseline(name).ok ?? null);
      const cells = (JSON.parse(w.gantt.app.table_rows(0, 1)) as unknown[][])[0]!.slice(6, 8);
      const { baseline, unsaved, fileName } = chart.state(); await chart.download();
      return { rows: baseline?.rows ?? null, cells, mark: unsaved, fileName, selected };
    }, name),
  ]);
  return { after, downloadName: download.suggestedFilename() };
}
test("a saved baseline survives the restart to WebGL2, with its variance cells, the file's name and the mark off", async ({ page }) => {
  const { before, downloadName } = await saveAndLose(page, [undefined]);
  expect([before.rows, before.fileName], "positive reading: the baseline is there, on plan.gantt").toEqual([1, "plan.gantt"]);
  const restarted = await afterRestart(page);
  expect(restarted.after.mark, "saved, so the mark is off after the restart").toBe(false);
  expect(restarted.after.rows, "the baseline survives the restart").toBe(1);
  expect(restarted.after.cells, "with its variance cells").toEqual(["-2d", "-2d"]);
  expect(restarted.after.fileName, "the file keeps its name").toBe(before.fileName);
  expect([downloadName, restarted.downloadName], "the download keeps its name before and after").toEqual(["plan.gantt", "plan.gantt"]);
});
test("two saved named baselines survive the restart to WebGL2, and the host can select the first", async ({ page }) => {
  await saveAndLose(page, ["earlier", "later"]);
  const { after } = await afterRestart(page, "earlier");
  expect(after.selected, "the first baseline is still held under its name").toBe(true);
  expect([after.rows, after.cells]).toEqual([1, ["-2d", "-2d"]]);
});
