import { type Gantt, expect, test } from "./support/gantt";

// The hover card names the over-booked resource of a bar (#375): two tasks that book Crew B at 100% and 50% on the same days
// read `Crew B 150% on Jan 7 to Jan 8` on either card, and a task that shares nothing has no such line.

const task = (uid: number, name: string): string =>
  `<Task><UID>${uid}</UID><Name>${name}</Name><OutlineLevel>1</OutlineLevel><Summary>0</Summary><Duration>PT16H0M0S</Duration></Task>`;
const assign = (taskUid: number, resourceUid: number, units: number): string =>
  `<Assignment><TaskUID>${taskUid}</TaskUID><ResourceUID>${resourceUid}</ResourceUID><Units>${units}</Units></Assignment>`;
const PROJECT = Buffer.from(
  `<Project xmlns="http://schemas.microsoft.com/project"><StartDate>2026-01-07T08:00:00</StartDate><Tasks>${task(1, "Dig")}${task(2, "Pour")}${task(3, "Paint")}</Tasks>` +
    `<Resources><Resource><UID>1</UID><Name>Crew B</Name></Resource><Resource><UID>2</UID><Name>Crew C</Name></Resource></Resources>` +
    `<Assignments>${assign(1, 1, 1)}${assign(2, 1, 0.5)}${assign(3, 2, 1)}</Assignments></Project>`,
);

/** Move the pointer along the row of `task` until the card is for it. */
async function hoverTask(g: Gantt, task: number): Promise<void> {
  const row = await g.page.evaluate((t) => Number(document.querySelector<HTMLElement>(`#table-rows .row[data-task="${t}"]`)!.dataset.row), task);
  const [s, canvas] = [await g.status(), await g.box()];
  const y = canvas.y + s.axisHeight + row * s.rowHeight + s.rowHeight / 2;
  for (let x = canvas.x + 4; x < canvas.x + canvas.width - 3; x += 4) {
    await g.page.mouse.move(x, y);
    await g.nextFrame(1);
    if ((await g.status()).hover?.task === task) return;
  }
  throw new Error("no bar of the task under the pointer");
}

test("the card of an over-booked bar reads its resource, percent and days; a bar that shares nothing has no such line", async ({ g }) => {
  await g.open({ n: 50 });
  await g.page.setInputFiles("#open-input", { name: "crews.xml", mimeType: "text/xml", buffer: PROJECT });
  await g.page.waitForFunction(() => window.gantt!.status().epoch === 1 && document.querySelector("#table-rows .row") !== null, undefined, { timeout: 60_000 });
  const line = g.page.locator("#hover-card [data-part=over-booked]");
  for (const dug of [0, 1]) {
    await hoverTask(g, dug);
    await expect(line).toHaveText("Crew B 150% on Jan 7 to Jan 8");
  }
  await hoverTask(g, 2);
  await expect(line).toHaveCount(0);
});
