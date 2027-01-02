//! Camera state, touch / mouse / trackpad input, commands from the HTML chrome (zoom
//! buttons, home, keyboard), and the scripted benchmark path.
//!
//! Limits (#135, "no zoom-out that breaks the immersion"):
//! * zoom out stops where the map rectangle (#137, from `manifest.txt`) still fills the screen,
//!   and never shows more than about a neighbourhood ([`MAX_VIEW_CELLS`] cells of ground),
//!   whatever the aspect ratio;
//! * the view stays over the map rectangle, give or take [`FRAME_MARGIN`] of the screen so
//!   its frame shows at the edge: a drag past that gives a little more (a rubber band of up
//!   to [`OVERSCROLL`] of the screen) and eases back on release, a fling decelerates into the
//!   edge, and wheel / pinch slow down near the zoom limits instead of hitting a wall. Some
//!   of the rectangle is still paper, so a view left mostly over paper drifts back towards
//!   the drawing (detail or base). Under `prefers-reduced-motion` the view snaps back
//!   instead.
//!
//! A double tap (touch) or double click (mouse) zooms in x2 about that point (#41). Only two
//! quick presses with little movement count, so it never fires on a drag, a fling or a pinch.
//! A single tap (#42) is reported to the shell (`itaverso.tap`) once the double-tap window has
//! passed without a second press, so it never fires as part of a double tap, and not when the
//! press only stopped a fling.

use std::collections::HashMap;
use std::sync::OnceLock;

use bevy::camera::ScalingMode;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::input::touch::Touches;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::easter_eggs::{EggHitKind, EggHits};
use crate::planes::PlaneHits;
use crate::platform::{
    Command, Params, reduced_motion, send_aircraft, send_landmark, send_ship, send_tap, send_view,
    take_commands,
};
use crate::ships::ShipHits;
use crate::tiles::TileSet;
use crate::world::*;

/// Marks the camera that draws the map and sprites to the canvas.
#[derive(Component)]
pub struct MainCam;

/// Marks the camera that draws depth tiles into the off-screen occlusion target.
#[derive(Component)]
pub struct DepthCam;

#[derive(Resource, Debug)]
pub struct CamState {
    /// Centre of the view in Bevy world coordinates.
    pub center: Vec2,
    /// World pixels per logical (CSS) pixel.
    pub scale: f32,
    /// Logical viewport size.
    pub viewport: Vec2,
    /// Device pixel ratio actually used by the canvas.
    pub dpr: f32,
    /// True while a finger / mouse drag or a bench run is moving the camera.
    pub moving: bool,
    pub velocity: Vec2,
    /// Viewport size the initial view was fitted to.
    fitted_to: Vec2,
    /// Set on the first user input; after that the view is never re-fitted.
    touched: bool,
    /// The map rectangle (world coordinates): panning stops near its edges, zooming out at its
    /// size.
    pub bounds: Rect,
    /// The starting view (Centro), kept so the home button can go back to it.
    home: (Vec2, f32),
    /// Viewport size `home` was worked out for.
    home_for: Vec2,
    /// An eased camera move started by a command (zoom / pan / home button).
    anim: Option<Anim>,
    /// True once `settle()` has completed and no input/resize has disturbed the camera.
    settled: bool,
    /// Incremented on each `Command::GoTo` so `tiles::stream_tiles` can emit `view_complete`.
    pub jump_seq: u64,
}

/// Smallest scale (world px per CSS px): about 5 screen px per map px at the deepest level.
pub const MIN_SCALE: f32 = 0.2;
/// Most ground in view, in grid cells (224 m square): 128 cells is about 6.4 km², e.g.
/// 14.3 x 8.9 cells on a 16:10 desktop or 7.6 x 16.7 on a phone held upright. Owner,
/// 2026-11-28: "a little" further out than the first 32 (to 72, 1.5x in each direction);
/// 2026-11-29: "a little bit more" (to 128, 1.33x in each direction). Still in the spirit of
/// Isometric Seattle, not a whole-city view: Itanhaém is a long 106 x 22 cell rectangle.
pub const MAX_VIEW_CELLS: f32 = 128.0;
/// How far the view may go past the map rectangle, as a fraction of the screen, so the
/// frame around it (`paper.rs`) shows at the edge.
pub const FRAME_MARGIN: f32 = 0.08;
/// Largest rubber-band overscroll past the pan limits, as a fraction of the screen.
pub const OVERSCROLL: f32 = 0.12;
/// Fling deceleration rate (1/s): a fling at speed v travels v / FLING_DECAY.
const FLING_DECAY: f32 = 6.0;
/// After release, a view that is less than this share drawn drifts towards the drawing.
const MIN_DRAWN: f32 = 0.6;
/// Zoom slows down over the last ln(1.3) before a limit.
const SOFT_ZOOM: f32 = 0.26;
/// Double tap / double click: zoom factor, longest press (s), most movement during a press
/// and between the two presses (CSS px), and longest gap between the two (s).
const DOUBLE_TAP_ZOOM: f32 = 2.0;
const TAP_SECS: f64 = 0.3;
const TAP_SLOP: f32 = 10.0;
const DOUBLE_TAP_SLOP: f32 = 32.0;
const DOUBLE_TAP_SECS: f64 = 0.35;
/// Mouse presses this soon after a touch are the browser's emulated mouse events: ignored.
const TOUCH_MOUSE_GAP: f64 = 0.8;

/// Rubber band: overscroll `d` shown as `d r / (d + r)`, which tends to `r`.
fn band(d: f32, r: f32) -> f32 {
    if r <= 0.0 {
        return 0.0;
    }
    d * r / (d.abs() + r)
}

/// Inverse of [`band`].
fn unband(o: f32, r: f32) -> f32 {
    if r <= 0.0 {
        return 0.0;
    }
    let o = o.clamp(-0.999 * r, 0.999 * r);
    o * r / (r - o.abs())
}

#[derive(Clone, Copy, Debug)]
struct Anim {
    from: (Vec2, f32),
    to: (Vec2, f32),
    t0: f64,
    secs: f32,
    /// Zoom about a point: this world point stays under this screen offset from the centre
    /// (y up) all the way, instead of the centre moving in a straight line.
    pivot: Option<(Vec2, Vec2)>,
}

impl Anim {
    /// Position at time `t`, and whether the move is over. Scale is eased in log space so a
    /// zoom feels even, and the centre follows the same curve.
    fn at(&self, t: f64) -> ((Vec2, f32), bool) {
        let k = (((t - self.t0) as f32) / self.secs).clamp(0.0, 1.0);
        let e = 1.0 - (1.0 - k).powi(3); // ease-out cubic
        let s = (self.from.1.ln() + (self.to.1.ln() - self.from.1.ln()) * e).exp();
        let c = match self.pivot {
            Some((anchor, off)) if k < 1.0 => anchor - off * s,
            _ => self.from.0.lerp(self.to.0, e),
        };
        ((c, s), k >= 1.0)
    }
}

impl CamState {
    pub fn new(bounds: Rect) -> Self {
        Self {
            center: MATRIZ,
            scale: 4.0,
            viewport: Vec2::new(800.0, 600.0),
            dpr: 1.0,
            moving: false,
            velocity: Vec2::ZERO,
            fitted_to: Vec2::ZERO,
            touched: false,
            bounds,
            home: (MATRIZ, 4.0),
            home_for: Vec2::ZERO,
            anim: None,
            settled: false,
            jump_seq: 0,
        }
    }

    pub fn view_rect(&self) -> Rect {
        Rect::from_center_size(self.center, self.viewport * self.scale)
    }
    /// World px per *physical* px: drives the pyramid level choice.
    pub fn world_per_physical_px(&self) -> f32 {
        self.scale / self.dpr
    }
    /// The centre the cameras render from: [`Self::center`] moved by less than half a
    /// physical px so the screen's pixel grid sits on whole multiples of a physical px in
    /// world space (#164). When a tile texel is exactly one physical px (or a whole number
    /// of them: the home view on a 2x screen, zoom steps of 2 from it), texels then land
    /// on pixels instead of straddling two, which bilinear sampling would blur into a
    /// 50 / 50 mix. Elsewhere it changes nothing visible.
    pub fn render_center(&self) -> Vec2 {
        let w = f64::from(self.world_per_physical_px());
        if w.is_nan() || w <= 0.0 {
            return self.center;
        }
        // f64: world px / (world px per physical px) exceeds f32's exact range when zoomed in
        let snap = |c: f32, size: f32| {
            let h = f64::from(size * self.dpr) / 2.0; // half the screen, physical px
            (((f64::from(c) / w - h).round() + h) * w) as f32
        };
        Vec2::new(
            snap(self.center.x, self.viewport.x),
            snap(self.center.y, self.viewport.y),
        )
    }
    pub fn screen_to_world(&self, p: Vec2) -> Vec2 {
        let d = p - self.viewport / 2.0;
        self.center + Vec2::new(d.x, -d.y) * self.scale
    }
    /// Most zoomed-out scale: the map rectangle fills the screen, and at most about
    /// [`MAX_VIEW_CELLS`] cells are in view. Recomputed from the viewport every frame.
    pub fn max_scale(&self) -> f32 {
        let s = self.bounds.size();
        let fill = (s.x / self.viewport.x).min(s.y / self.viewport.y);
        let hood =
            (MAX_VIEW_CELLS * CELL_PX * CELL_PX / (self.viewport.x * self.viewport.y)).sqrt();
        fill.min(hood).max(MIN_SCALE)
    }
    /// Scale after zooming by `factor`, easing off near the limits so wheel and pinch stop
    /// softly rather than at a wall.
    fn soft_zoom(&self, factor: f32) -> f32 {
        if !factor.is_finite() || factor <= 0.0 {
            return self.scale;
        }
        let (lo, hi) = (MIN_SCALE.ln(), self.max_scale().ln());
        let (ls, lf) = (self.scale.ln(), factor.ln());
        let room = if lf > 0.0 { hi - ls } else { ls - lo };
        let k = (room / SOFT_ZOOM).clamp(0.15, 1.0);
        (ls + lf * k).clamp(lo, hi.max(lo)).exp()
    }
    fn zoom_about(&mut self, screen: Vec2, factor: f32) {
        let anchor = self.screen_to_world(screen);
        self.scale = self.soft_zoom(factor);
        let d = screen - self.viewport / 2.0;
        // wheel and trackpad zoom stop at the pan limits right away: no rubber band, so
        // nothing eases back while the user is only scrolling
        self.center = self.clamped(anchor - Vec2::new(d.x, -d.y) * self.scale);
    }
    /// Where the view centre may be at `scale` so the view stays over the map rectangle, give
    /// or take [`FRAME_MARGIN`] (the rectangle's centre on an axis where the view is larger
    /// than it).
    fn limits_at(&self, scale: f32) -> Rect {
        let view = self.viewport * scale;
        let (half, margin) = (view / 2.0, view * FRAME_MARGIN);
        let b = self.bounds;
        let (mut min, mut max) = (b.min + half - margin, b.max - half + margin);
        for i in 0..2 {
            if min[i] > max[i] {
                let m = (b.min[i] + b.max[i]) / 2.0;
                (min[i], max[i]) = (m, m);
            }
        }
        Rect { min, max }
    }
    fn clamp(&mut self) {
        self.center = self.clamped(self.center);
    }
    fn clamped(&self, c: Vec2) -> Vec2 {
        self.clamped_at(c, self.scale)
    }
    fn clamped_at(&self, c: Vec2, scale: f32) -> Vec2 {
        let l = self.limits_at(scale);
        c.clamp(l.min, l.max)
    }
    /// Moves the view by `delta` (world px) under a finger: free inside the limits, a rubber
    /// band past them.
    fn drag_by(&mut self, delta: Vec2) {
        let l = self.limits_at(self.scale);
        let reach = self.viewport * self.scale * OVERSCROLL;
        for i in 0..2 {
            let (lo, hi, r) = (l.min[i], l.max[i], reach[i]);
            let c = self.center[i];
            let over = c - c.clamp(lo, hi);
            let raw = c - over + unband(over, r) + delta[i];
            let base = raw.clamp(lo, hi);
            self.center[i] = base + band(raw - base, r);
        }
    }
    /// No finger down: glide (fling inertia that decelerates into the edge instead of past
    /// it) and ease any overscroll back. Returns whether the view is still moving.
    fn settle(&mut self, dt: f32, set: &TileSet) -> bool {
        let l = self.limits_at(self.scale);
        let instant = reduced_motion();
        let mut springing = false;
        // some of the rectangle is still paper: there, drift towards the drawing until at
        // least MIN_DRAWN of the view's part of the rectangle is drawn (the frame margin
        // outside it does not count)
        // (only once any rubber-band overscroll has eased back: the clamp below cannot
        // represent overscroll and would snap it)
        let inside = self.center.cmpge(l.min).all() && self.center.cmple(l.max).all();
        if inside && self.velocity.length() <= self.scale * 20.0 {
            let view = self.view_rect().intersect(self.bounds);
            if let (share, Some(c)) = set.drawn_in(view)
                && share < MIN_DRAWN
            {
                let k = if instant {
                    1.0
                } else {
                    1.0 - (-dt * 6.0).exp()
                };
                let step = (c - self.center) * k;
                if step.length() > self.scale * 0.5 {
                    self.center = self.clamped(self.center + step);
                    springing = true;
                }
            }
        }
        for i in 0..2 {
            let (lo, hi) = (l.min[i], l.max[i]);
            let c = self.center[i];
            if c < lo || c > hi {
                let target = c.clamp(lo, hi);
                let back = target + (c - target) * (-dt * 14.0).exp();
                self.center[i] = if instant || (back - target).abs() < self.scale * 0.5 {
                    target
                } else {
                    springing = true;
                    back
                };
                self.velocity[i] = 0.0;
            } else {
                // exponential decay at FLING_DECAY travels v / FLING_DECAY: aim it at the edge
                let stop = c + self.velocity[i] / FLING_DECAY;
                if stop > hi {
                    self.velocity[i] = (hi - c) * FLING_DECAY;
                } else if stop < lo {
                    self.velocity[i] = (lo - c) * FLING_DECAY;
                }
            }
        }
        let decay = (-dt * FLING_DECAY).exp();
        self.center += self.velocity * (1.0 - decay) / FLING_DECAY;
        self.velocity *= decay;
        let gliding = self.velocity.length() > self.scale * 20.0;
        if !gliding {
            self.velocity = Vec2::ZERO;
        }
        gliding || springing
    }

    /// Starts an eased move to `to` (or jumps there when `animate` is off, for
    /// `prefers-reduced-motion`). Moves chain: a second click starts from the current target.
    fn move_to(&mut self, to: (Vec2, f32), animate: bool, now: f64) {
        self.move_to_about(to, None, animate, now);
    }

    /// [`Self::move_to`], keeping the world point `pivot.0` under the screen offset `pivot.1`
    /// while it eases (unless the pan limits move the target).
    fn move_to_about(
        &mut self,
        to: (Vec2, f32),
        pivot: Option<(Vec2, Vec2)>,
        animate: bool,
        now: f64,
    ) {
        let s = to.1.clamp(MIN_SCALE, self.max_scale());
        let c = self.clamped_at(to.0, s);
        let pivot = pivot.filter(|_| c.distance(to.0) < self.scale * 0.5 && s == to.1);
        let to = (c, s);
        self.velocity = Vec2::ZERO;
        self.touched = true;
        self.settled = false;
        if animate {
            self.anim = Some(Anim {
                from: (self.center, self.scale),
                to,
                t0: now,
                secs: 0.32,
                pivot,
            });
        } else {
            self.anim = None;
            (self.center, self.scale) = to;
        }
    }

    fn apply(&mut self, c: Command, now: f64) {
        // a new command continues from where the running move was heading
        let (center, scale) = self.anim.map_or((self.center, self.scale), |a| a.to);
        match c {
            Command::Zoom { factor, animate } => {
                self.move_to((center, scale * factor), animate, now)
            }
            Command::Pan { dx, dy, animate } => {
                self.move_to((center + Vec2::new(dx, -dy) * scale, scale), animate, now)
            }
            Command::Home { animate } => self.move_to(self.home, animate, now),
            // pyramid px are world px with y down (see report_view)
            Command::GoTo {
                x,
                y,
                scale,
                animate,
            } => {
                self.jump_seq = self.jump_seq.wrapping_add(1);
                self.move_to((Vec2::new(x, -y), scale), animate, now);
            }
        }
    }

    /// Double tap / double click: zoom in x2 about the screen point `at`.
    fn zoom_in_at(&mut self, at: Vec2, now: f64) {
        if let Some(a) = self.anim.take() {
            (self.center, self.scale) = a.to;
        }
        let anchor = self.screen_to_world(at);
        let s = (self.scale / DOUBLE_TAP_ZOOM).clamp(MIN_SCALE, self.max_scale());
        let d = at - self.viewport / 2.0;
        let off = Vec2::new(d.x, -d.y);
        self.move_to_about(
            (anchor - off * s, s),
            Some((anchor, off)),
            !reduced_motion(),
            now,
        );
    }
}

/// A press that may turn out to be a tap.
#[derive(Clone, Copy, Debug)]
struct Press {
    /// Touch id, or `None` for the mouse.
    id: Option<u64>,
    at: Vec2,
    t: f64,
    /// A second finger came down, or it moved too far: not a tap.
    spoilt: bool,
    /// The map was gliding when it came down: a tap that stops a fling selects nothing.
    stops_fling: bool,
}

/// A tap that may still become the first half of a double tap.
#[derive(Clone, Copy, Debug)]
struct Tap {
    at: Vec2,
    t: f64,
    touch: bool,
    /// The map point under it (Bevy world), taken when it was released.
    world: Vec2,
    stops_fling: bool,
}

/// Double tap / double click detection.
#[derive(Default, Debug)]
struct Taps {
    press: Option<Press>,
    /// The last tap, still waiting out the double-tap window.
    last: Option<Tap>,
    /// When a finger last touched the screen (`None`: never, so the mouse is real).
    last_touch: Option<f64>,
}

impl Taps {
    fn down(&mut self, id: Option<u64>, at: Vec2, t: f64, gliding: bool) {
        match &mut self.press {
            // a second finger: a pinch, not a tap
            Some(p) if id.is_some() => p.spoilt = true,
            Some(_) => {}
            None => {
                self.press = Some(Press {
                    id,
                    at,
                    t,
                    spoilt: false,
                    stops_fling: gliding,
                })
            }
        }
    }
    fn moved(&mut self, id: Option<u64>, at: Vec2) {
        if let Some(p) = &mut self.press
            && p.id == id
            && p.at.distance(at) > TAP_SLOP
        {
            p.spoilt = true;
        }
    }
    /// A release at screen point `at` (map point `world`): a double tap returns the point to
    /// zoom about; a lone tap is kept in `last` until [`Self::single`] gives it out.
    fn up(&mut self, id: Option<u64>, at: Vec2, world: Vec2, t: f64) -> Option<Vec2> {
        let p = self.press.filter(|p| p.id == id)?;
        self.press = None;
        let touch = id.is_some();
        if p.spoilt || t - p.t > TAP_SECS || p.at.distance(at) > TAP_SLOP {
            self.last = None;
            return None;
        }
        match self.last.take() {
            Some(l)
                if l.touch == touch
                    && t - l.t < DOUBLE_TAP_SECS
                    && l.at.distance(at) < DOUBLE_TAP_SLOP =>
            {
                Some(at)
            }
            _ => {
                self.last = Some(Tap {
                    at,
                    t,
                    touch,
                    world,
                    stops_fling: p.stops_fling,
                });
                None
            }
        }
    }
    /// The map point of a single tap whose double-tap window has passed with no second
    /// press, once (a tap that only stopped a fling is dropped).
    fn single(&mut self, t: f64) -> Option<Vec2> {
        let l = self.last?;
        if self.press.is_some() || t - l.t < DOUBLE_TAP_SECS {
            return None;
        }
        self.last = None;
        (!l.stops_fling).then_some(l.world)
    }
}

#[derive(Default)]
pub struct InputMem {
    mouse: Option<Vec2>,
    touches: HashMap<u64, Vec2>,
    now_touches: Vec<(u64, Vec2)>,
    taps: Taps,
}

fn home_offsets() -> &'static [Vec2] {
    static OFFSETS: OnceLock<Vec<Vec2>> = OnceLock::new();
    OFFSETS.get_or_init(|| {
        let n = (2.0 * CELL_PX / 128.0) as i32;
        let mut offsets: Vec<Vec2> = (-n..=n)
            .flat_map(|j| (-n..=n).map(move |i| Vec2::new(i as f32, j as f32) * 128.0))
            .collect();
        offsets.sort_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
        offsets
    })
}

/// The starting view: the Matriz with about 3 x 2 cells (670 m x 630 m of ground) in view,
/// moved (up to two cells) and, if that is not enough, zoomed in step by step until the whole
/// screen lies on drawn cells, so no aspect ratio opens on blank paper. The closest fit to
/// the Matriz wins.
fn home_view(size: Vec2, set: &TileSet) -> (Vec2, f32) {
    let fit = (2688.0 / size.x).max(1792.0 / size.y);
    // a little margin: drawn cells fade a few px at the edge of the drawing
    let fits = |c: Vec2, s: f32| set.rect_drawn(Rect::from_center_size(c, size * s).inflate(24.0));
    // candidate centres on a 128 px lattice within two cells, nearest first
    let offsets = home_offsets();
    for k in 0..8 {
        let s = fit / 1.2f32.powi(k);
        if let Some(o) = offsets.iter().find(|o| fits(MATRIZ + **o, s)) {
            return (MATRIZ + *o, s);
        }
    }
    (MATRIZ, fit)
}

pub fn update_viewport(
    windows: Query<&Window, With<PrimaryWindow>>,
    params: Res<Params>,
    set: Res<TileSet>,
    mut cam: ResMut<CamState>,
) {
    let Ok(win) = windows.single() else { return };
    let size = Vec2::new(win.width(), win.height());
    if size.x < 1.0 || size.y < 1.0 {
        return;
    }
    let dpr = win.scale_factor();
    if cam.viewport == size
        && cam.dpr == dpr
        && cam.home_for == size
        && (cam.touched || cam.fitted_to == size)
    {
        return;
    }
    if cam.viewport != size {
        cam.viewport = size;
    }
    if cam.dpr != dpr {
        cam.dpr = dpr;
    }
    // Fit the initial view, and re-fit while the canvas settles to its final size
    // (the first frames can still report winit's default window size).
    if cam.home_for != size {
        // the home view always lies within the limits
        let (c, s) = home_view(size, &set);
        let s = s.clamp(MIN_SCALE, cam.max_scale());
        cam.home = (cam.clamped_at(c, s), s);
        cam.home_for = size;
        // a resize or rotation can lower the zoom-out limit; the centre then eases back
        let max = cam.max_scale();
        if cam.scale > max {
            cam.scale = max;
        }
        cam.settled = false;
    }
    if !cam.touched && cam.fitted_to != size {
        (cam.center, cam.scale) = cam.home;
        if let Some([x, y, scale]) = params.view {
            cam.scale = scale.clamp(MIN_SCALE, cam.max_scale());
            cam.center = cam.clamped(Vec2::new(x, -y));
        }
        cam.fitted_to = size;
        cam.settled = false;
    }
}

#[allow(clippy::too_many_arguments)]
pub fn handle_input(
    windows: Query<&Window, With<PrimaryWindow>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut wheel: MessageReader<MouseWheel>,
    touches: Res<Touches>,
    time: Res<Time<Real>>,
    params: Res<Params>,
    set: Res<TileSet>,
    planes: Option<Res<PlaneHits>>,
    ships: Option<Res<ShipHits>>,
    eggs: Option<Res<EggHits>>,
    mut cam: ResMut<CamState>,
    mut mem: Local<InputMem>,
) {
    if params.bench_secs > 0.0 {
        wheel.clear();
        take_commands();
        return;
    }
    let Ok(win) = windows.single() else { return };
    let dt = time.delta_secs().max(1e-4);
    let t = time.elapsed_secs_f64();
    for c in take_commands() {
        cam.apply(c, t);
    }
    let mut drag: Option<Vec2> = None; // screen-space delta this frame
    let cursor = win.cursor_position();

    // double tap / double click: zoom in about that point; a single one goes to the shell
    let mut double: Option<Vec2> = None;
    let gliding = cam.velocity != Vec2::ZERO;
    for tc in touches.iter_just_pressed() {
        mem.taps.last_touch = Some(t);
        mem.taps.down(Some(tc.id()), tc.position(), t, gliding);
    }
    for tc in touches.iter() {
        mem.taps.last_touch = Some(t);
        mem.taps.moved(Some(tc.id()), tc.position());
    }
    for tc in touches.iter_just_released() {
        mem.taps.last_touch = Some(t);
        let world = cam.screen_to_world(tc.position());
        double = double.or(mem.taps.up(Some(tc.id()), tc.position(), world, t));
    }
    for tc in touches.iter_just_canceled() {
        if mem.taps.press.is_some_and(|p| p.id == Some(tc.id())) {
            mem.taps.press = None;
        }
    }
    let emulated = mem
        .taps
        .last_touch
        .is_some_and(|lt| t - lt < TOUCH_MOUSE_GAP);
    if let Some(p) = cursor.filter(|_| !emulated) {
        if mouse.just_pressed(MouseButton::Left) {
            mem.taps.down(None, p, t, gliding);
        } else if mouse.pressed(MouseButton::Left) {
            mem.taps.moved(None, p);
        }
        if mouse.just_released(MouseButton::Left) {
            let world = cam.screen_to_world(p);
            double = double.or(mem.taps.up(None, p, world, t));
        }
    }
    if let Some(w) = mem.taps.single(t) {
        // live aircraft (#58), vessels (#57), and landmarks/simulated boats (#79) win over the map
        if let Some(hit) = planes.as_ref().and_then(|p| p.at(w)) {
            send_aircraft(&hit.json());
        } else if let Some(hit) = ships.as_ref().and_then(|s| s.at(w)) {
            send_ship(&hit.json());
        } else if let Some(hit) = eggs.as_ref().and_then(|e| e.at(w)) {
            match &hit.kind {
                EggHitKind::Landmark { json } => send_landmark(json),
                EggHitKind::Ship(s) => send_ship(&s.json()),
            }
        } else {
            send_tap(w.x, -w.y, cam.scale);
        }
    }

    // mouse drag
    if mouse.pressed(MouseButton::Left) {
        if let (Some(p), Some(prev)) = (cursor, mem.mouse) {
            drag = Some(p - prev);
        }
        mem.mouse = cursor;
    } else {
        mem.mouse = None;
    }

    // wheel / trackpad: zoom about the cursor
    for ev in wheel.read() {
        if !ev.y.is_finite() {
            continue;
        }
        if let Some(a) = cam.anim.take() {
            // land the button move first, so the wheel zooms from where it was going
            (cam.center, cam.scale) = a.to;
        }
        let dy = match ev.unit {
            MouseScrollUnit::Line => ev.y * 40.0,
            MouseScrollUnit::Pixel => ev.y,
        }
        .clamp(-2000.0, 2000.0);
        let at = cursor.unwrap_or(cam.viewport / 2.0);
        cam.zoom_about(at, (-dy * 0.002).exp());
        cam.touched = true;
        cam.settled = false;
    }

    // touch: one finger pans, two fingers pinch-zoom + pan
    let mem = &mut *mem;
    mem.now_touches.clear();
    mem.now_touches
        .extend(touches.iter().map(|t| (t.id(), t.position())));
    mem.now_touches.sort_unstable_by_key(|t| t.0);
    match mem.now_touches.len() {
        1 => {
            if let Some(prev) = mem.touches.get(&mem.now_touches[0].0) {
                drag = Some(mem.now_touches[0].1 - *prev);
            }
        }
        n if n >= 2 => {
            let (a, b) = (mem.now_touches[0], mem.now_touches[1]);
            if let (Some(pa), Some(pb)) = (mem.touches.get(&a.0), mem.touches.get(&b.0)) {
                let prev_c = (*pa + *pb) / 2.0;
                let cur_c = (a.1 + b.1) / 2.0;
                let prev_d = pa.distance(*pb).max(1.0);
                let cur_d = a.1.distance(b.1).max(1.0);
                let anchor = cam.screen_to_world(prev_c);
                cam.scale = cam.soft_zoom(prev_d / cur_d);
                let d = cur_c - cam.viewport / 2.0;
                let to = anchor - Vec2::new(d.x, -d.y) * cam.scale;
                let from = cam.center;
                cam.drag_by(to - from);
                cam.velocity = Vec2::ZERO;
                cam.settled = false;
            }
        }
        _ => {}
    }
    mem.touches.clear();
    for &(id, pos) in &mem.now_touches {
        mem.touches.insert(id, pos);
    }
    if drag.is_some() || !mem.touches.is_empty() || mem.mouse.is_some() {
        cam.touched = true;
    }
    // any direct input takes over from a button move
    if drag.is_some() || !mem.touches.is_empty() {
        cam.anim = None;
    }
    if let Some(at) = double {
        cam.zoom_in_at(at, t);
        cam.touched = true;
    }
    if let Some(a) = cam.anim {
        let ((c, s), done) = a.at(t);
        // a resize or rotation during the move can lower the zoom-out limit
        (cam.center, cam.scale) = (c, s.min(cam.max_scale()));
        cam.moving = !done;
        if done {
            cam.anim = None;
            cam.settled = false;
        }
        cam.clamp();
        return;
    }

    if let Some(d) = drag {
        let world_delta = Vec2::new(-d.x, d.y) * cam.scale;
        let before = cam.center;
        cam.drag_by(world_delta);
        let v = (cam.center - before) / dt;
        cam.velocity = cam.velocity.lerp(v, 0.4);
        cam.moving = true;
        cam.settled = false;
    } else if mem.touches.len() >= 2 {
        cam.moving = true;
        cam.settled = false;
    } else if !cam.settled || cam.moving || cam.velocity != Vec2::ZERO {
        // inertia and overscroll after release
        let still_moving = cam.settle(dt, &set);
        if cam.moving != still_moving {
            cam.moving = still_moving;
        }
        if !still_moving {
            cam.settled = true;
        }
    }
}

/// Scripted camera for `?bench=N`: a Lissajous path over the town while zooming
/// in and out across pyramid levels, so panning, tile streaming and LRU eviction
/// all happen in a repeatable way on every device.
pub fn bench_path(
    time: Res<Time<Real>>,
    params: Res<Params>,
    start: Res<crate::stats::Startup>,
    mut cam: ResMut<CamState>,
) {
    if params.bench_secs <= 0.0 {
        return;
    }
    let Some(t0) = start.bench_started else {
        return;
    };
    let t = (time.elapsed_secs_f64() - t0) as f32;
    let tau = std::f32::consts::TAU;
    let g = Vec2::new(
        GROUND / 2.0 + GROUND * 0.38 * (tau * t / 23.0).sin(),
        GROUND / 2.0 + GROUND * 0.38 * (tau * t / 17.0).sin(),
    );
    cam.center = ground_to_world(g) + SANDBOX_OFFSET;
    // zoom between ~0.35 and ~3.5 world px per physical px
    let lo = 0.35_f32.ln();
    let hi = 3.5_f32.ln();
    let k = 0.5 - 0.5 * (tau * t / 11.0).cos();
    cam.scale = (lo + (hi - lo) * k).exp() * cam.dpr;
    cam.moving = true;
    cam.settled = false;
}

type AnyCam = Or<(With<MainCam>, With<DepthCam>)>;

/// Reports the view to the shell when it changes (zoom buttons' limits, `?debug=1` HUD).
pub fn report_view(cam: Res<CamState>, mut last: Local<[f32; 4]>) {
    let now = [cam.center.x, cam.center.y, cam.scale, cam.max_scale()];
    if now != *last {
        *last = now;
        send_view(now[0], -now[1], now[2], MIN_SCALE, now[3]);
    }
}

pub fn sync_cameras(cam: Res<CamState>, mut q: Query<(&mut Transform, &mut Projection), AnyCam>) {
    let target_pos = cam.render_center().extend(0.0);
    let target_w = cam.viewport.x * cam.scale;
    let target_h = cam.viewport.y * cam.scale;
    for (mut tf, mut proj) in &mut q {
        if tf.translation != target_pos {
            tf.translation = target_pos;
        }
        let proj_matches = matches!(
            &*proj,
            Projection::Orthographic(o)
                if o.scale == 1.0
                    && matches!(
                        o.scaling_mode,
                        ScalingMode::Fixed { width, height }
                            if width == target_w && height == target_h
                    )
        );
        if !proj_matches && let Projection::Orthographic(o) = &mut *proj {
            o.scale = 1.0;
            o.scaling_mode = ScalingMode::Fixed {
                width: target_w,
                height: target_h,
            };
        }
    }
}
