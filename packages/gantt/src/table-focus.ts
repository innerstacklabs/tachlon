// Focus across a table rebuild: `replaceChildren` drops the focused chevron with its row, so a keyboard reader would fall to the page.

/** Where focus sat in the rows before a rebuild: the row (a task by `data-task`, a group header by `data-group`, null for the leaves with no value) when a keyboard reader holds its chevron, else just that focus was in the rows. */
export interface RowFocus {
  keyboard: boolean;
  task: string | null;
  group: string | null;
}

/** Read focus before the rows are rebuilt; null when it is outside them. */
export function captureRowFocus(tableRows: HTMLElement): RowFocus | null {
  const el = document.activeElement;
  if (!(el instanceof HTMLElement) || !tableRows.contains(el)) return null;
  const row = el.closest<HTMLElement>(".row");
  const keyboard = row !== null && el.matches(".disclosure:focus-visible");
  return { keyboard, task: row?.dataset.task ?? null, group: row?.dataset.group ?? null };
}

/** Put focus back after the rebuild: on the same row's chevron for keyboard focus, else (pointer focus, or a row no longer drawn) on the chart root. A group header closing turns its `data-kind` from 3 to 4, so a header is found by its group alone. */
export function restoreRowFocus(tableRows: HTMLElement, was: RowFocus | null, root: HTMLElement): void {
  if (was === null) return;
  const row = was.keyboard ? tableRows.querySelector(was.task !== null ? `.row[data-task="${CSS.escape(was.task)}"]` : was.group !== null ? `.row:not([data-task])[data-group="${CSS.escape(was.group)}"]` : ".row:not([data-task]):not([data-group])") : null;
  const chevron = row?.querySelector<HTMLElement>(".disclosure") ?? null;
  (chevron ?? root).focus({ preventScroll: true });
}
