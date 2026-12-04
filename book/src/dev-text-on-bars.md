# Text on the bars

## A template

Give `mount` a `barText` string to build each bar's text from its task. A template mixes
ordinary text with holes that the chart fills in its date and number formats:

- `{name}`: the task's name. `{id}`: its activity ID.
- `{start}`, `{finish}` and `{duration}`: its dates and duration.
- `{percent}`: its percent complete, without `%`. `{resources}`: its resource names.
- `{label}`: its saved label, or its name when it has no label.

Use `{{` and `}}` for literal braces. An unknown hole stays as you typed it.
The template overrides the saved label for display. Leave it out or use an empty string
to show the label or name.

This call uses the template from `packages/gantt/tests/bar-text.spec.ts`, which runs it
through the demo page. Give `mount` your root element and tasks:

```ts
const chart = await mount(root, { tasks, barText: "{name} · {percent}%" });
```

## A function

Use a function when you need text a template cannot make. You get a `BarTextTask`:
the task's key, name and custom members in your field names. You do not get its
computed start, finish or percent.

The function runs in your page for each task that loads or changes: on load, `setData`,
`update`, an edit, undo or redo. An edit's text appears one frame later. Its text
overrides the saved label for display and is never saved in the document.

This function is from `packages/gantt/src/main.ts`, which the demo page runs.
Here it is in a shorter `mount` call, followed by a handler for text errors:

```ts
const chart = await mount(root, {
  tasks,
  barText: (task) => `#${task.key} ${task.name}`,
});
chart.on("error", ({ source, message }) => {
  if (source === "barText") console.error(message);
});
```

A throw or a non-string leaves that bar's text as without the option. The function
reports only its first failure as an `error` event with source `barText`. It is not fatal.

## Where the text goes

Set `barTextPosition` to `"inside"`, `"left"` or `"right"` to choose a side.
Without it, the chart tries right of the bar first, then inside, then shows no text.
A chosen side that does not fit hides that bar's text. Left text stays clear of the
incoming arrow's stub and the canvas's left edge.

## Good to know

- The chart reads both options once, when it starts. Mount again to change either.
- Neither a template nor a function saves its text in the document.
- The React, Vue and Angular components take both options as a prop or an input.
- On the demo page, use `?barText=<template>`, `?barTextFn=1` or
  `?barTextPosition=<inside|left|right>` to try them.

Next: [Load and save P6 and MS Project files](dev-files.md).
