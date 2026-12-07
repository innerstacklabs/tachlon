// `minutesOf` reads a date by arithmetic. For every year 0 to 9999, month 0 to 13 and day 0 to 32, in both date
// forms, it gives what the `Date` object it replaced gave: the same minutes, or null.
import assert from "node:assert/strict";
import { test } from "node:test";
import { minutesOf } from "../src/adapters/dhtmlx.ts";

function byDate(year: number, month: number, day: number): number | null {
  const date = new Date(Date.UTC(year, month - 1, day));
  if (date.getUTCFullYear() !== year || date.getUTCMonth() !== month - 1 || date.getUTCDate() !== day) return null;
  return date.getTime() / 60_000;
}

test("minutesOf gives what a Date gave for every date text, in both forms", () => {
  const two = (n: number) => String(n).padStart(2, "0");
  const differ: unknown[] = [];
  let texts = 0;
  let read = 0;
  for (let year = 0; year <= 9999; year++) {
    for (let month = 0; month <= 13; month++) {
      for (let day = 0; day <= 32; day++) {
        const want = byDate(year, month, day);
        const y = String(year).padStart(4, "0");
        for (const text of [`${y}-${two(month)}-${two(day)}`, `${two(day)}-${two(month)}-${y}`]) {
          const got = minutesOf(text);
          texts++;
          if (got !== null) read++;
          if (got !== want && differ.length < 10) differ.push([text, got, want]);
        }
      }
    }
  }
  assert.deepEqual(differ, []);
  assert.equal(texts, 2 * 4_620_000);
  assert.ok(read > 0 && read < texts, `${read} of ${texts} read: the set needs both kinds`);
});
