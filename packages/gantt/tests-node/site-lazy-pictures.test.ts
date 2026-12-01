// tl#2076sl: a phone does not download the pictures below the hero before it scrolls to them. Read as text, no page.
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { expect } from "@playwright/test";

test("every_picture_after_the_hero_loads_as_it_comes_near_and_the_hero_loads_at_once", () => {
  const tags = [...readFileSync(new URL("../../../apps/site/index.html", import.meta.url), "utf8").matchAll(/<img\b[^>]*>/g)].map((m) => m[0]);
  const hero = tags.filter((tag) => tag.includes('class="fallback"'));
  expect(hero, "one hero picture").toHaveLength(1);
  expect(hero[0], "the hero keeps its eager load").not.toContain("loading=");
  const lower = tags.filter((tag) => !hero.includes(tag));
  expect(lower.length, "pictures follow the hero").toBeGreaterThan(0);
  for (const tag of lower) expect(tag, "a lower picture is lazy").toContain('loading="lazy"');
});
