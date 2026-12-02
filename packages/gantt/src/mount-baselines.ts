// The baselines a host gives `mount` (tl#2086): `holdBaselines` hands them to the app's `try_hold_baselines` as a start's first step, which is
// not an edit (no undo step, no gate, no unsaved mark), and turns a refusal into the `MountError` a bad `schedule` gets.
import type { PublicApp } from "./api.js";
import { readAnswer } from "./edit-result.js";
import type { MountOptions } from "./gantt-types.js";
import { MountError, type StartSource } from "./mount-load.js";

/** Hold `baselines` and compare against `baseline`, else the last one given. Does nothing with neither, or on a start that carries the running chart's document: that holds every baseline the chart had and the one it compared. */
export function holdBaselines(app: PublicApp, source: NonNullable<StartSource>, { baselines, baseline }: Pick<MountOptions, "baselines" | "baseline">): void {
  if (("carried" in source && source.carried) || ((baselines === undefined || baselines.length === 0) && baseline === undefined)) return;
  let json: string;
  try {
    json = JSON.stringify(baselines ?? []);
  } catch (err) {
    throw new MountError("schedule", "The baselines could not be read as JSON.", { cause: err });
  }
  // Any value that is not a text goes to the app as the empty name, which it refuses as `badValue`, as `setBaseline` does.
  const answer = readAnswer(app.try_hold_baselines(json, baseline === undefined ? undefined : typeof baseline === "string" ? baseline : ""));
  if (answer.ok) return;
  const place = [answer.member === undefined ? "" : ` of ${answer.member}`, answer.record === undefined ? "" : ` at record ${answer.record}`].join("");
  throw new MountError("schedule", `The baselines were refused as ${answer.reason}${place}, and nothing was held.`);
}
