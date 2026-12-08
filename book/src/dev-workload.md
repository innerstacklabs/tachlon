# Show how booked each resource is

## The workload pane

The chart has a workload pane under it. It shows one row for each resource with a cell for each day or
week. A cell holds the resource's booked percent, and a cell over 100% is drawn in the critical red. The
pane shares the chart's time axis and scrolls on its own. The toolbar's Workload button opens and closes
it, and a host can do the same from code.

```ts
chart.setWorkloadVisible(true, "day");
```

`setWorkloadVisible(visible, by?)` takes `by` as `"day"` or `"week"`, and `"week"` when you leave it out.
Calling it again with the other value switches an open pane. `chart.setWorkloadVisible(false)` closes the
pane. Any other `by` throws.

While the pane is open, the toolbar shows a Day and a Week choice. The pane sums the workload when it opens
and again after an edit, and never while it is closed. `chart.state().workload` says what is showing: how
the pane cuts its cells (`"day"` or `"week"`, null while it is closed), the words of the Workload button,
and the sentence a screen reader reads of the pane.

## Read the numbers

`chart.workload({ by, from, to })` returns the same numbers as plain data, with no pane:

```ts
const rows = chart.workload({ by: "week", from: "2026-12-07", to: "2026-12-21" });
// [{ resource: "Crew A", cells: [{ percent: 100, over: false }, ...] }, ...]
```

- `by` is `"day"` or `"week"`. Weeks run Monday through Sunday and average their days in the range.
- `from` and `to` are `YYYY-MM-DD` days, and `to` is the first day not counted.
- Rows come in resource-name order, for resources with booked work; `[]` when there are none.
- `over` is true when the booked percent is above 100. Every resource has 100% capacity for now.
- A bad `by`, a bad date, a `to` not after `from`, or a range over 3,660 days throws an error with the reason.

The call only reads. It changes nothing, fires no event, and runs only when you call it.

## Words

The pane's words are keys of the chart's `texts`: `workloadButton`, `workloadDay`, `workloadWeek`,
`workloadPaneDay`, `workloadPaneWeek`, `workloadRowDay`, `workloadRowWeek` and `workloadNone`.
