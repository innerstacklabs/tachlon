import { type Gantt, expect, openFilters, test } from "./support/gantt";

// A Resources cell in the list is edited like any other (tl#329): double-click or the cell cursor, the list typed as in the task dialog.
const task = (uid: number, name: string, level = 1, summary = 0): string => `<Task><UID>${uid}</UID><Name>${name}</Name><OutlineLevel>${level}</OutlineLevel><Summary>${summary}</Summary><Duration>PT8H0M0S</Duration></Task>`;
const assign = (t: number, r: number): string => `<Assignment><TaskUID>${t}</TaskUID><ResourceUID>${r}</ResourceUID></Assignment>`;
const FILE = Buffer.from(`<Project xmlns="http://schemas.microsoft.com/project"><StartDate>2026-01-05T08:00:00</StartDate><Tasks>${task(1, "Two")}${task(2, "None")}${task(3, "Group", 1, 1)}${task(4, "Child", 2)}</Tasks><Resources><Resource><UID>1</UID><Name>Ana</Name></Resource><Resource><UID>2</UID><Name>Ben</Name></Resource></Resources><Assignments>${assign(1, 1)}${assign(1, 2)}</Assignments></Project>`);

async function openFile(g: Gantt): Promise<void> {
  await g.open({ n: 50 });
  await g.page.setInputFiles("#open-input", { name: "resources.xml", mimeType: "application/xml", buffer: FILE });
  await g.page.waitForFunction(() => window.gantt!.status().epoch === 1 && document.querySelector("#table-rows .row") !== null, undefined, { timeout: 60_000 });
  await g.nextFrame(3);
}

const cellOf = (g: Gantt, name: string) => g.page.locator("#table-rows .row", { has: g.page.locator(".name", { hasText: new RegExp(`^${name}$`) }) }).locator(".resources");
/** The list a task holds, as the task dialog types it. */
const typed = (g: Gantt, name: string) =>
  g.page.evaluate((n) => {
    const row = [...document.querySelectorAll<HTMLElement>("#table-rows .row")].find((r) => r.querySelector(".name")!.textContent!.trim() === n)!;
    return window.gantt!.app.task_resources_typed(Number(row.dataset.task));
  }, name);

test("a double-click on a Resources cell edits the list as typed, and one Ctrl+Z puts the old list back", async ({ g }) => {
  await openFile(g);
  await cellOf(g, "Two").dblclick();
  const box = g.page.locator("#table-rows input.cell-edit");
  await expect(box).toHaveValue("Ana, Ben");
  await expect(box).toHaveAttribute("aria-label", "Resources: Two");
  await box.fill('Ana [50%], "Smith, J"');
  await g.page.keyboard.press("Enter");
  await expect(box).toHaveCount(0);
  expect(await typed(g, "Two")).toBe('Ana [50%], "Smith, J"');
  await g.nextFrame(2);
  await expect(cellOf(g, "Two")).toHaveText("Ana, Smith, J");
  await g.page.keyboard.press("ControlOrMeta+Z");
  await g.nextFrame(2);
  expect(await typed(g, "Two"), "one undo puts back the whole list").toBe("Ana, Ben");
});

const head = (g: Gantt) => g.page.locator("#table-head .cols > .resources");

test("the first resource typed in the task dialog brings the Resources column, with no reopen", async ({ g }) => {
  await g.open({ n: 50 });
  await expect(head(g)).toHaveCount(0);
  await g.page.locator('#table-rows .row[data-kind="0"] > .name').first().click();
  await g.nextFrame(2);
  await g.page.keyboard.press("Shift+Enter");
  await g.page.locator("#task-dialog input[name=resources]").fill("Crew A");
  await g.page.getByRole("button", { name: "Save" }).click();
  await expect(head(g)).toHaveText("Resources");
  await expect(g.page.locator('#table-rows .row[data-kind="0"] > .resources').first()).toHaveText("Crew A");
});

test("removing the last resource in a cell takes the Resources column away, with no reopen", async ({ g }) => {
  await openFile(g);
  await expect(head(g)).toHaveCount(1);
  await cellOf(g, "Two").dblclick();
  await g.page.locator("#table-rows input.cell-edit").fill("");
  await g.page.keyboard.press("Enter");
  await expect(head(g)).toHaveCount(0);
  await expect(g.page.locator("#table-rows .resources")).toHaveCount(0);
});

test("typing on the cursor's Resources cell opens the editor, and Tab commits and goes down the column", async ({ g }) => {
  await openFile(g);
  await cellOf(g, "Two").click();
  await g.nextFrame(2);
  await g.page.keyboard.press("F2");
  await g.page.keyboard.type("Crew X");
  await g.page.keyboard.press("Tab");
  await g.nextFrame(2);
  expect(await typed(g, "Two")).toBe("Crew X");
  await g.page.keyboard.type("Crew Y");
  await g.page.keyboard.press("Tab");
  await g.nextFrame(2);
  expect(await typed(g, "None"), "Tab moved to the next row's Resources cell, not to another column").toBe("Crew Y");
});

test("a summary row's Resources cell has no editor", async ({ g }) => {
  await openFile(g);
  await cellOf(g, "Two").click();
  await g.nextFrame(2);
  await g.page.keyboard.press("ArrowDown");
  await g.page.keyboard.press("ArrowDown");
  await g.nextFrame(2);
  await g.page.keyboard.press("F2");
  await g.nextFrame(2);
  await expect(g.page.locator("#table-rows input.cell-edit")).toHaveCount(0);
  expect(await typed(g, "Group")).toBe("");
});

test("a refused list keeps the editor open and shows its reason, naming the field, under the cell", async ({ g }) => {
  await openFile(g);
  await cellOf(g, "Two").dblclick();
  await g.page.locator("#table-rows input.cell-edit").fill("Ana, Ana");
  await g.page.keyboard.press("Enter");
  const error = g.page.locator("#table-rows .cell-error");
  await expect(error).toContainText("Resources:");
  await expect(g.page.locator("#table-rows input.cell-edit")).toHaveClass(/invalid/);
  const [left, cell] = await Promise.all([error.evaluate((e) => e.getBoundingClientRect().left), g.page.locator("#table-rows input.cell-edit").evaluate((e) => e.getBoundingClientRect().left)]);
  expect(Math.abs(left - cell), "the reason starts at the cell, not the row's edge").toBeLessThan(3);
  await g.page.keyboard.press("Escape");
  expect(await typed(g, "Two")).toBe("Ana, Ben");
});

test("the Resource choice in the Filters panel offers a name a cell edit made, and drops one it removed", async ({ g }) => {
  await openFile(g);
  const options = () => g.page.locator("#resource-filter option").allTextContents();
  expect(await options()).toEqual(["Resource", "Ana", "Ben"]);
  await cellOf(g, "Two").dblclick();
  await g.page.locator("#table-rows input.cell-edit").fill("Crew X, Ben");
  await g.page.keyboard.press("Enter");
  await expect.poll(options).toEqual(["Resource", "Ben", "Crew X"]);
  await openFilters(g.page);
  await g.page.locator("#resource-filter").selectOption("Crew X");
  expect((await g.status()).filter).toBe("resource");
});
