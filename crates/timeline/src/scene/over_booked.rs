//! The days a task's resource is over-booked, and the red tint a bar takes on them.

use super::Builder;
use crate::Theme;
use crate::viewport::Viewport;
use engine::DAY;
use std::fmt::Debug;
use std::ops::Range;

/// The alpha of the red quad over a bar's body; the body shows through the rest. A look.
pub(crate) const TINT: f32 = 0.55;

/// The app's answer to which days a resource of a task is booked past its capacity
/// (`Backdrop::over_booked`). It is asked once per drawn bar, so a frame costs the rows in view.
pub trait OverBooked: Debug {
    /// Calls `visit` with each run of origin-relative days (`first..end`) on which a resource of
    /// `task` is over-booked, in order and apart; never for most tasks. It allocates nothing.
    fn over_booked(&self, task: u32, visit: &mut dyn FnMut(Range<i64>));
}

/// One red quad for `run`, clipped to the bar body `(x0, y0, x1, y1)` and rounded as it is, or none
/// when it falls off the body. A quad takes its task's highlight or dimming with the bar's other parts.
#[expect(
    clippy::cast_precision_loss,
    reason = "a day is far under 2^53 and DAY is the constant 1440, so both are exact in f64"
)]
pub(super) fn tint(
    b: &mut Builder,
    v: &Viewport,
    task: u32,
    run: Range<i64>,
    body: (f64, f64, f64, f64),
    radius: f64,
    theme: &Theme,
) {
    let [r, g, blue, _] = theme.crit_fill;
    let x0 = v.x_of((run.start * DAY) as f64).max(body.0);
    let x1 = v.x_of((run.end * DAY) as f64).min(body.2);
    if x1 > x0 {
        b.scene.bar_extras.push((task, b.scene.rects.len()));
        b.rounded(x0, body.1, x1, body.3, [r, g, blue, TINT], radius);
    }
}
