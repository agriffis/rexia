//! Cursor shaders: a trail drawn behind the cursor when it jumps, in one of several
//! effects modeled on Rex for Mac's. GPUI has no custom GPU shaders, so each effect is a
//! filled shape between where the cursor was and where it is, with its own color, taper
//! and timing; glowing ones stack faint, wider copies of the shape as their bloom.
use crate::settings::CursorShader;
use gpui::{
    Background, Bounds, FocusHandle, Hsla, PathBuilder, Pixels, Point, Window, linear_color_stop,
    linear_gradient, point, px,
};
use std::{
    sync::atomic::{AtomicU32, Ordering},
    time::{Duration, Instant},
};

/// A cursor position in cells, and how many cells wide it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellSpot {
    pub col: u16,
    pub row: u16,
    pub width: u16,
}

impl CellSpot {
    /// How far the cursor jumped, in cells: moving one cell while typing doesn't count.
    pub fn distance(self, other: CellSpot) -> u32 {
        u32::from(self.col.abs_diff(other.col)) + u32::from(self.row.abs_diff(other.row))
    }
}

/// One trail: from where the cursor was to where it is, starting at `started`.
#[derive(Clone, Copy, Debug)]
pub struct Trail {
    pub from: CellSpot,
    pub to: CellSpot,
    pub started: Instant,
    pub shader: CursorShader,
}

/// Moves of this many cells or more draw a trail; typing moves one at a time.
pub const MIN_JUMP: u32 = 2;

/// Progress held fixed for pictures, in thousandths; 0 lets trails run.
static HELD: AtomicU32 = AtomicU32::new(0);

/// Hold every trail at `progress` (0 to 1), so screenshots can show one; `None` lets
/// them run again.
pub fn hold_progress(progress: Option<f32>) {
    let value = progress.map_or(0, |p| (p.clamp(0.001, 1.) * 1000.) as u32);
    HELD.store(value, Ordering::Relaxed);
}

impl CursorShader {
    pub const ALL: [CursorShader; 8] = [
        CursorShader::Warp,
        CursorShader::Sweep,
        CursorShader::Comet,
        CursorShader::Blaze,
        CursorShader::Tapered,
        CursorShader::Rainbow,
        CursorShader::Gradient,
        CursorShader::Frozen,
    ];

    pub fn title(self) -> &'static str {
        match self {
            CursorShader::Warp => "Warp",
            CursorShader::Sweep => "Sweep",
            CursorShader::Comet => "Comet",
            CursorShader::Blaze => "Blaze",
            CursorShader::Tapered => "Tapered",
            CursorShader::Rainbow => "Rainbow",
            CursorShader::Gradient => "Gradient",
            CursorShader::Frozen => "Frozen",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            CursorShader::Warp => "The cursor stretches to where it's going, then snaps after it",
            CursorShader::Sweep => "A band that sweeps in after the cursor",
            CursorShader::Comet => "A thin tail behind a bright head",
            CursorShader::Blaze => "A glowing band that lingers, then follows",
            CursorShader::Tapered => "A glowing tail that fades as it follows",
            CursorShader::Rainbow => "A wedge running from green to orange",
            CursorShader::Gradient => "A green wedge that narrows behind the cursor",
            CursorShader::Frozen => "An icy band that lingers and melts",
        }
    }

    /// How long the trail lasts, as Rex's do.
    pub fn duration(self) -> Duration {
        Duration::from_millis(match self {
            CursorShader::Warp | CursorShader::Sweep => 200,
            CursorShader::Comet => 220,
            CursorShader::Gradient => 240,
            CursorShader::Blaze | CursorShader::Tapered | CursorShader::Frozen => 320,
            CursorShader::Rainbow => 450,
        })
    }

    /// How the effect draws, as a recipe the painter follows.
    fn look(self) -> Look {
        let look = Look {
            tail: Tail::Band { start: 1., end: 1. },
            head: 1.,
            hold: 0.,
            head_lags: false,
            bloom: 0.,
            bright_head: false,
        };
        match self {
            CursorShader::Warp => Look {
                tail: Tail::Band {
                    start: 0.15,
                    end: 1.,
                },
                head_lags: true,
                ..look
            },
            CursorShader::Sweep => look,
            CursorShader::Comet => Look {
                tail: Tail::Point,
                head: 0.5,
                bloom: 10.,
                ..look
            },
            CursorShader::Blaze | CursorShader::Frozen => Look {
                hold: 0.35,
                bloom: 16.,
                bright_head: true,
                ..look
            },
            CursorShader::Tapered => Look {
                tail: Tail::Band {
                    start: 0.8,
                    end: 0.4,
                },
                hold: 0.35,
                bloom: 10.,
                bright_head: true,
                ..look
            },
            CursorShader::Rainbow => Look {
                tail: Tail::Point,
                ..look
            },
            CursorShader::Gradient => Look {
                tail: Tail::Band { start: 1., end: 0. },
                ..look
            },
        }
    }
}

/// What the trail's far end is: a band whose height, as a share of the cursor's, goes
/// from `start` to `end` as the tail follows; or a point.
#[derive(Clone, Copy)]
enum Tail {
    Band { start: f32, end: f32 },
    Point,
}

#[derive(Clone, Copy)]
struct Look {
    tail: Tail,
    /// The share of the cursor's height the trail's near end has.
    head: f32,
    /// The share of the duration the whole trail holds before its tail starts to follow.
    hold: f32,
    /// Whether the leading edge also travels, so the cursor seems to stretch.
    head_lags: bool,
    /// How far the glow reaches past the shape, in pixels.
    bloom: f32,
    /// Whether a bright line marks the cursor at the trail's head.
    bright_head: bool,
}

/// `rect` at `share` of its height, about its middle.
fn narrow(rect: Bounds<Pixels>, share: f32) -> Bounds<Pixels> {
    let height = rect.size.height * share;
    Bounds::new(
        point(
            rect.origin.x,
            rect.origin.y + (rect.size.height - height) / 2.,
        ),
        gpui::size(rect.size.width, height),
    )
}

impl Trail {
    /// How far along the trail is, from 0 to 1; `None` once it's over.
    pub fn progress(&self, now: Instant) -> Option<f32> {
        progress(self.shader, self.started, now)
    }
}

fn progress(shader: CursorShader, started: Instant, now: Instant) -> Option<f32> {
    let held = HELD.load(Ordering::Relaxed);
    if held > 0 {
        return Some(held as f32 / 1000.);
    }
    let t = now.duration_since(started).as_secs_f32() / shader.duration().as_secs_f32();
    (t < 1.).then_some(t)
}

#[derive(Default)]
pub(crate) struct FocusTrails {
    last: Option<(FocusHandle, Bounds<Pixels>)>,
    active: Option<FocusTrail>,
}

#[derive(Clone, Copy, Debug)]
pub struct FocusTrail {
    pub from: Bounds<Pixels>,
    pub to: Bounds<Pixels>,
    pub shader: CursorShader,
    started: Instant,
    color: Hsla,
}

impl FocusTrails {
    pub(crate) fn record(
        &mut self,
        focus: &FocusHandle,
        bounds: Bounds<Pixels>,
        color: Hsla,
        shader: CursorShader,
    ) {
        if let Some((previous, from)) = &self.last
            && previous != focus
        {
            self.active = (*from != bounds).then(|| FocusTrail {
                from: *from,
                to: bounds,
                color,
                shader,
                started: Instant::now(),
            });
        } else if let Some(trail) = &mut self.active {
            // The destination can move as a new pane lays out or draws its prompt.
            trail.to = bounds;
        }
        self.last = Some((focus.clone(), bounds));
    }

    pub(crate) fn active(&self) -> Option<FocusTrail> {
        self.active
            .filter(|trail| progress(trail.shader, trail.started, Instant::now()).is_some())
    }

    pub(crate) fn paint(&self, window: &mut Window, accent: Hsla) {
        if let Some(trail) = self.active()
            && let Some(t) = progress(trail.shader, trail.started, Instant::now())
        {
            paint_between(
                window,
                trail.shader,
                t,
                trail.from,
                trail.to,
                trail.color,
                accent,
            );
            window.request_animation_frame();
        }
    }
}

fn ease_out(t: f32) -> f32 {
    1. - (1. - t).powi(3)
}

fn lerp(a: Point<Pixels>, b: Point<Pixels>, t: f32) -> Point<Pixels> {
    point(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

fn corners(rect: Bounds<Pixels>) -> [Point<Pixels>; 4] {
    [
        rect.origin,
        point(rect.origin.x + rect.size.width, rect.origin.y),
        rect.origin + point(rect.size.width, rect.size.height),
        point(rect.origin.x, rect.origin.y + rect.size.height),
    ]
}

/// `rect` grown by `by` on every side.
fn inflate(rect: Bounds<Pixels>, by: Pixels) -> Bounds<Pixels> {
    Bounds::new(
        rect.origin - point(by, by),
        rect.size + gpui::size(by * 2., by * 2.),
    )
}

/// The convex hull of `points`, counterclockwise (Andrew's monotone chain).
pub fn hull(mut points: Vec<Point<Pixels>>) -> Vec<Point<Pixels>> {
    points.sort_by(|a, b| {
        f32::from(a.x)
            .total_cmp(&f32::from(b.x))
            .then(f32::from(a.y).total_cmp(&f32::from(b.y)))
    });
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let cross = |o: Point<Pixels>, a: Point<Pixels>, b: Point<Pixels>| {
        f32::from(a.x - o.x) * f32::from(b.y - o.y) - f32::from(a.y - o.y) * f32::from(b.x - o.x)
    };
    let mut lower: Vec<Point<Pixels>> = Vec::new();
    for &p in &points {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 0. {
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper: Vec<Point<Pixels>> = Vec::new();
    for &p in points.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 0. {
            upper.pop();
        }
        upper.push(p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// Where the trail's two ends are at progress `t`: the head, a rectangle at or heading
/// for the cursor, and the tail, a rectangle (possibly a point) on its way from where the
/// cursor was.
fn ends(
    shader: CursorShader,
    from: Bounds<Pixels>,
    to: Bounds<Pixels>,
    t: f32,
) -> (Bounds<Pixels>, Bounds<Pixels>) {
    let look = shader.look();
    let follow = ease_out(((t - look.hold) / (1. - look.hold)).clamp(0., 1.));
    let head = if look.head_lags {
        // The leading edge runs ahead of the tail and reaches the cursor first.
        Bounds::new(
            lerp(from.origin, to.origin, ease_out((t * 1.8).min(1.))),
            to.size,
        )
    } else {
        to
    };
    let head = narrow(head, look.head);
    let along = lerp(from.origin, to.origin, follow);
    let tail = match look.tail {
        Tail::Band { start, end } => narrow(
            Bounds::new(along, from.size),
            start + (end - start) * follow,
        ),
        Tail::Point => {
            let center = lerp(from.center(), to.center(), follow);
            Bounds::new(center, gpui::size(px(0.), px(0.)))
        }
    };
    (head, tail)
}

/// The trail's outline at progress `t`, between the cursor's old and new cells, grown by
/// `grow` on every side.
pub fn trail_shape(
    shader: CursorShader,
    from: Bounds<Pixels>,
    to: Bounds<Pixels>,
    t: f32,
) -> Vec<Point<Pixels>> {
    let (head, tail) = ends(shader, from, to, t);
    hull([corners(head), corners(tail)].concat())
}

fn grown_shape(
    shader: CursorShader,
    from: Bounds<Pixels>,
    to: Bounds<Pixels>,
    t: f32,
    grow: Pixels,
) -> Vec<Point<Pixels>> {
    let (head, tail) = ends(shader, from, to, t);
    hull([corners(inflate(head, grow)), corners(inflate(tail, grow))].concat())
}

/// Accent mixed toward white, for the bright core of glowing trails.
fn lighten(color: Hsla, by: f32) -> Hsla {
    gpui::hsla(color.h, color.s, color.l + (0.95 - color.l) * by, color.a)
}

/// What the trail is filled with at progress `t`: a solid color or a gradient running
/// from the tail toward the cursor. The trail fades only in its last moments, as Rex's do.
pub fn trail_fill(
    shader: CursorShader,
    from: Bounds<Pixels>,
    to: Bounds<Pixels>,
    t: f32,
    _cursor: Hsla,
    accent: Hsla,
) -> Background {
    let fade = (1. - t).min(0.25) * 4.;
    let along = {
        // CSS angles: 0 points up, 90 right; the gradient's end is at the cursor.
        let dx = f32::from(to.center().x - from.center().x);
        let dy = f32::from(to.center().y - from.center().y);
        dx.atan2(-dy).to_degrees()
    };
    let gradient = |tail: Hsla, head: Hsla| {
        linear_gradient(
            along,
            linear_color_stop(tail, 0.),
            linear_color_stop(head, 1.),
        )
    };
    match shader {
        CursorShader::Warp | CursorShader::Sweep => accent.opacity(fade).into(),
        CursorShader::Comet => {
            let core = lighten(accent, 0.75);
            gradient(core.opacity(0.), core.opacity(0.95 * fade))
        }
        CursorShader::Blaze => gradient(
            accent.opacity(0.85 * fade),
            lighten(accent, 0.15).opacity(fade),
        ),
        CursorShader::Tapered => gradient(accent.opacity(0.), accent.opacity(0.95 * fade)),
        // The colors run toward orange as the tail draws in.
        CursorShader::Rainbow => gradient(
            gpui::hsla(0.33 - 0.15 * t, 1., 0.42, fade),
            gpui::hsla(0.07 - 0.05 * t, 1., 0.55, fade),
        ),
        CursorShader::Gradient => gradient(
            gpui::hsla(0.29, 1., 0.48, fade),
            gpui::hsla(0.27, 1., 0.52, fade),
        ),
        CursorShader::Frozen => gradient(
            gpui::hsla(0.51, 1., 0.58, 0.8 * fade),
            gpui::hsla(0.53, 1., 0.78, fade),
        ),
    }
}

/// The color of a glowing trail's bloom.
fn bloom_color(shader: CursorShader, accent: Hsla) -> Hsla {
    match shader {
        CursorShader::Frozen => gpui::hsla(0.54, 1., 0.6, 1.),
        CursorShader::Comet => lighten(accent, 0.5),
        _ => accent,
    }
}

/// Paint `trail` at progress `t`, its cells placed by `cell_bounds`.
pub fn paint_trail(
    window: &mut Window,
    trail: &Trail,
    t: f32,
    cell_bounds: impl Fn(CellSpot) -> Bounds<Pixels>,
    cursor: Hsla,
    accent: Hsla,
) {
    let (from, to) = (cell_bounds(trail.from), cell_bounds(trail.to));
    paint_between(window, trail.shader, t, from, to, cursor, accent);
}

fn fill_shape(window: &mut Window, shape: &[Point<Pixels>], fill: impl Into<Background>) {
    if shape.len() < 3 {
        return;
    }
    let mut path = PathBuilder::fill();
    path.move_to(shape[0]);
    for &p in &shape[1..] {
        path.line_to(p);
    }
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, fill);
    }
}

/// How bright the bloom is where it meets the shape.
const BLOOM_PEAK: f32 = 0.5;

/// The opacity of each bloom layer, outermost first: one layer per pixel of reach, so no
/// step shows, each adding what the glow gains a pixel further in. Stacked, they fall off
/// with the square of the distance from the shape.
fn bloom_layers(reach: f32) -> Vec<(f32, f32)> {
    let count = reach.ceil().max(1.) as usize;
    let glow = |distance: f32| BLOOM_PEAK * (1. - distance / reach).max(0.).powi(2);
    (1..=count)
        .rev()
        .map(|layer| {
            let grow = layer as f32 * reach / count as f32;
            let inner = (layer - 1) as f32 * reach / count as f32;
            (grow, glow(inner) - glow(grow))
        })
        .collect()
}

fn paint_between(
    window: &mut Window,
    shader: CursorShader,
    t: f32,
    from: Bounds<Pixels>,
    to: Bounds<Pixels>,
    cursor: Hsla,
    accent: Hsla,
) {
    let reach = shader.look().bloom;
    if reach > 0. {
        let fade = (1. - t).min(0.25) * 4.;
        let color = bloom_color(shader, accent);
        for (grow, alpha) in bloom_layers(reach) {
            let shape = grown_shape(shader, from, to, t, px(grow));
            fill_shape(window, &shape, color.opacity(alpha * fade));
        }
    }
    let shape = trail_shape(shader, from, to, t);
    fill_shape(
        window,
        &shape,
        trail_fill(shader, from, to, t, cursor, accent),
    );
    let fade = (1. - t).min(0.25) * 4.;
    if shader == CursorShader::Comet {
        // A bright, rounded head on the cursor.
        let head = Bounds::new(
            to.origin,
            gpui::size(px(5.).min(to.size.width), to.size.height),
        );
        window.paint_quad(
            gpui::fill(head, lighten(accent, 0.85).opacity(fade))
                .corner_radii(head.size.width / 2.),
        );
    } else if shader.look().bright_head {
        // A bright line where the cursor is, as Rex's glowing trails have.
        let line = Bounds::new(to.origin, gpui::size(px(2.5), to.size.height));
        window.paint_quad(gpui::fill(
            line,
            lighten(bloom_color(shader, accent), 0.7).opacity(fade),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    fn cell(x: f32, y: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(10.), px(20.)))
    }

    #[test]
    fn hulls_wrap_both_cells() {
        let shape = hull([corners(cell(0., 0.)), corners(cell(50., 40.))].concat());
        // A diagonal jump: two corners of each cell are inside the band.
        assert_eq!(shape.len(), 6);
        assert!(shape.contains(&point(px(0.), px(0.))));
        assert!(shape.contains(&point(px(60.), px(60.))));
    }

    #[test]
    fn shapes_follow_their_effect() {
        let (from, to) = (cell(0., 0.), cell(100., 0.));
        // By the end every trail has drawn in to the cursor's cell.
        for shader in CursorShader::ALL {
            let end = trail_shape(shader, from, to, 1.);
            assert!(end.iter().all(|p| p.x >= px(100.)), "{shader:?}: {end:?}");
        }
        // Blaze holds its whole length for a moment before the tail follows.
        let held = trail_shape(CursorShader::Blaze, from, to, 0.2);
        assert!(held.contains(&point(px(0.), px(0.))));
        // Sweep's tail starts following at once.
        let sweep = trail_shape(CursorShader::Sweep, from, to, 0.2);
        assert!(sweep.iter().all(|p| p.x > px(0.)));
        // Wedges end in a point: the cell's corners plus one.
        let wedge = trail_shape(CursorShader::Rainbow, from, to, 0.);
        assert_eq!(wedge.len(), 5);
        assert!(wedge.contains(&point(px(5.), px(10.))));
        // Warp's leading edge travels too, so early on it hasn't reached the cursor.
        let warp = trail_shape(CursorShader::Warp, from, to, 0.1);
        assert!(warp.iter().all(|p| p.x < px(110.)));
    }

    #[test]
    fn bloom_falls_off_a_pixel_at_a_time() {
        let layers = bloom_layers(16.);
        assert_eq!(layers.len(), 16, "one layer per pixel");
        // Together the layers make the peak at the shape's edge.
        let total: f32 = layers.iter().map(|(_, alpha)| alpha).sum();
        assert!((total - BLOOM_PEAK).abs() < 1e-4);
        // Outer layers are fainter than inner ones.
        assert!(layers[0].1 < layers[15].1);
    }

    #[test]
    fn jumps_count_and_trails_end() {
        let a = CellSpot {
            col: 2,
            row: 1,
            width: 1,
        };
        let b = CellSpot {
            col: 3,
            row: 1,
            width: 1,
        };
        let c = CellSpot {
            col: 0,
            row: 5,
            width: 1,
        };
        assert!(a.distance(b) < MIN_JUMP, "typing");
        assert!(a.distance(c) >= MIN_JUMP);
        let trail = Trail {
            from: a,
            to: c,
            started: Instant::now(),
            shader: CursorShader::Frozen,
        };
        assert!(trail.progress(trail.started).is_some());
        assert_eq!(trail.progress(trail.started + Duration::from_secs(1)), None);
        assert_eq!(CursorShader::ALL.len(), 8);
    }
}
