//! Bar icons: one polygon table for the rect shader and SVG export.

/// The icon drawn before a task's bar text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Flag,
    Star,
    Warning,
    Check,
    Dot,
}

/// Icon names for refusal messages.
pub const NAMES: &str = "flag, star, warning, check or dot";

impl Icon {
    /// Icons in shader-index order.
    pub const ALL: [Icon; 5] = [
        Self::Flag,
        Self::Star,
        Self::Warning,
        Self::Check,
        Self::Dot,
    ];

    /// Read a host's icon name.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|icon| icon.name() == name)
    }

    /// The host-facing name.
    #[must_use]
    #[rustfmt::skip]
    pub fn name(self) -> &'static str {
        match self {
            Self::Flag => "flag", Self::Star => "star", Self::Warning => "warning",
            Self::Check => "check", Self::Dot => "dot",
        }
    }

    /// Polygon vertices in the unit square, x right and y down.
    #[must_use]
    #[rustfmt::skip]
    pub fn points(self) -> &'static [(f32, f32)] {
        match self {
            Self::Flag => &[(0.15, 0.05), (0.9, 0.05), (0.7, 0.3), (0.9, 0.55),
                (0.3, 0.55), (0.3, 0.95), (0.15, 0.95)],
            Self::Star => &[(0.5, 0.02), (0.61, 0.35), (0.96, 0.35), (0.68, 0.56), (0.79, 0.9),
                (0.5, 0.69), (0.21, 0.9), (0.32, 0.56), (0.04, 0.35), (0.39, 0.35)],
            Self::Warning => &[(0.5, 0.05), (0.97, 0.9), (0.03, 0.9)],
            Self::Check => &[(0.03, 0.52), (0.2, 0.35), (0.4, 0.56), (0.82, 0.08), (0.98, 0.24), (0.4, 0.92)],
            Self::Dot => &[(0.95, 0.5), (0.86, 0.76), (0.64, 0.93), (0.36, 0.93), (0.14, 0.76),
                (0.05, 0.5), (0.14, 0.24), (0.36, 0.07), (0.64, 0.07), (0.86, 0.24)],
        }
    }
}

/// Polygon signed distance, converted to one physical pixel of edge coverage.
#[must_use]
pub fn wgsl() -> String {
    let cases = Icon::ALL
        .map(|icon| {
            let points = icon.points();
            let vertices = (0..16_usize)
                .map(|j| {
                    let (x, y) = points[j.min(points.len() - 1)];
                    format!("vec2<f32>({x:.6}, {y:.6})")
                })
                .collect::<Vec<_>>()
                .join(",");
            format!(
                "case {}u: {{ pts = array<vec2<f32>, 16>({vertices}); }}",
                icon as u8
            )
        })
        .join("\n");
    ["\nfn icon_cover(i: u32, p: vec2<f32>, px: f32) -> f32 {\nvar pts: array<vec2<f32>, 16>;\nswitch i {\n", &cases, r"
default: { return 0.0; }
}
var d2 = dot(p - pts[0], p - pts[0]); var inside = false; var a = pts[15];
for (var j = 0u; j < 16u; j = j + 1u) {
    let b = pts[j]; let e = b - a; let v = p - a; let ee = dot(e, e);
    if (ee > 0.0) {
        let q = v - e * clamp(dot(v, e) / ee, 0.0, 1.0); d2 = min(d2, dot(q, q));
        if ((a.y > p.y) != (b.y > p.y)) { if (p.x < a.x + (p.y - a.y) * e.x / e.y) { inside = !inside; } }
    }
    a = b;
}
let dist_px = select(sqrt(d2), -sqrt(d2), inside) * px;
return clamp(0.5 - dist_px, 0.0, 1.0); }
"].concat()
}
