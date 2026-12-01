// tl#2076sn: below 900 px home.css hides .nav-links for the dropdown that only the home page's menu button opens. A header with no button keeps its links. Read as text, no page.
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { expect } from "@playwright/test";

const site = (name: string): string => readFileSync(new URL(`../../../apps/site/${name}`, import.meta.url), "utf8");

test("a_header_with_no_menu_button_keeps_its_links_below_900px", () => {
  const phone = /@media \(max-width: 900px\) \{\n([\s\S]*?)\n\}/.exec(site("home.css"))?.[1] ?? "";
  const rules = [...phone.matchAll(/^\s*([^{]+)\{([^}]*)\}/gm)].map((m) => ({ sel: String(m[1]).trim(), body: String(m[2]) }));
  const hides = rules.filter((r) => r.sel.endsWith(".nav-links") && r.body.includes("display: none"));
  expect(hides.length, "the dropdown rule is in the 900 px block").toBeGreaterThan(0);
  for (const r of hides) expect(r.sel, "it hides links only where a button opens them").toContain(":has(.nav-toggle)");
  expect(rules.some((r) => r.sel.includes(":not(:has(.nav-toggle)) .nav-links")), "a header with no button lays its links out").toBe(true);
  expect(rules.some((r) => r.sel === ".nav:not(:has(.nav-toggle))" && r.body.includes("position: static")), "its taller header scrolls away, not sticks").toBe(true);
  for (const page of ["features.html", "how-it-works.html", "404.html"]) expect(site(page), `${page} has no menu button`).not.toContain("nav-toggle");
  expect(site("index.html"), "the home page keeps its button").toContain('class="nav-toggle"');
});
