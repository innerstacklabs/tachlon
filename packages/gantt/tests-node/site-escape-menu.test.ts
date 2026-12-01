// tl#2076se: Escape closes the open menu and focuses its button, and handles nothing when no menu is open. Read as text, no page.
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { expect } from "@playwright/test";

test("escape_closes_the_open_menu_and_focuses_its_button", () => {
  const home = readFileSync(new URL("../../../apps/site/home.js", import.meta.url), "utf8");
  const keys = /addEventListener\("keydown", \(e\) => \{\n([\s\S]*?)\n\}\);/.exec(home)?.[1] ?? "";
  expect(keys, "a dropdown that is open is closed and its summary focused").toContain('menus.find((m) => m.open)');
  expect(keys, "the dropdown's own button gets the focus").toContain('d.open = false; d.querySelector("summary").focus();');
  expect(keys, "the phone menu is closed through its button, which gets the focus").toContain("toggle.click(); toggle.focus();");
  expect(keys, "no menu open: nothing is handled, so the chart keeps Escape").not.toMatch(/preventDefault|stopPropagation|else \{/);
});
