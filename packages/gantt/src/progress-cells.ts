import { type PublicApp } from "./api.js";

/** The progress columns, in the order the table draws them in the DOM: each cell's class and the key of its head's name (`field-names.ts`). */
export const PROGRESS_HEADS: [string, string][] = [
  ["actual-start", "actual-start"],
  ["actual-finish", "actual-finish"],
  ["remaining", "remaining"],
  ["percent", "percent-head"],
  ["physical", "physical-head"],
];

/** The progress cells of `task`, as a row draws them: the class of each and its text. */
export function progressCells(app: PublicApp, task: number): [string, string][] {
  return [
    ["actual-start", app.task_actual_start(task)],
    ["actual-finish", app.task_actual_finish(task)],
    ["remaining", app.task_remaining(task)],
    ["percent", app.task_percent(task)],
    ["physical", app.task_physical(task)],
  ];
}
