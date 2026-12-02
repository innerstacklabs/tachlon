# Edit a task in its dialog
<!-- needs: chart, edit -->

<!-- ANCHOR: goal -->
**Goal:** change several of a task's fields in one place, and undo the whole change in one step. The
task dialog holds a task's name, duration, start, finish, percent complete, actual dates, remaining
work, start no later than, finish no earlier than, finish no later than and resources together.
<!-- ANCHOR_END: goal -->

## Steps

<!-- ANCHOR: steps -->
1. **Open it.** Click a task in the list to select it and press `Shift+Enter`, or double-click its
   bar, or double-click a list cell that has no editor of its own (the ID or float cell). The
   dialog is titled `Edit task:` and the task's name, and shows the task's fields as the list
   writes them: **Name**, **Duration**, **Start**, **Finish**, **Percent complete**,
   **Actual start**, **Actual finish**, **Remaining**, **Start no later than**, **Finish no earlier
   than**, **Finish no later than**, **Predecessors** (when tasks have IDs) and **Resources** (typed `Crew A, Crew B [50%]`; a summary task has none). Double-clicking a name, duration, start,
   finish or progress cell still opens that cell's own editor, and `F2` still does too. The dialog
   does not open while a drag is under way.
2. **Change the fields.** Type in any of them. A date is written `YYYY-MM-DD`. A date alone in **Start no later than** is the first working minute of that day on the task's calendar, and in the two finish fields it is the end of that day's last working minute. In **Resources**, list each resource by name, with its units in square brackets when they are not 100%: `Crew A, Crew B [50%]`. Saving replaces the task's whole list, and a summary task has no Resources field.
3. **Save.** Click **Save**, or press `Enter` in a field. The fields you changed are applied
   together as one edit, and a single `Ctrl+Z` puts all of them back. A field you did not touch
   is not sent.
4. **A refused field.** When the chart refuses a value, the dialog stays open and says why, in a
   line that starts with the field's name, for example `Duration:` for a duration it cannot read.
   Nothing has changed, not even the fields before it. Correct the value and save again.
5. **Leave without a change.** **Cancel** or `Escape` closes the dialog and changes nothing.
   When the dialog closes, by Save, Cancel or Escape, the chart has focus again, so its keys work.
<!-- ANCHOR_END: steps -->
