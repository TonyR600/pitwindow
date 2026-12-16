//! Die Buehne: Vorschau der Masken von vorne und der Freiform-Editor.
//! Reine Geometrie plus Zeichnen auf eine GPUI-Leinwand.

use gpui_kit::*;
use pitwindow_core::config::{Mask, SMOOTH_STEPS, Shape, smooth_closed};
use pitwindow_core::math::{Quat, Vec3};

use super::style::*;

/// Sichtbarer Ausschnitt in Metern.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldRect {
    pub cx: f32,
    pub cy: f32,
    pub hw: f32,
    pub hh: f32,
}

/// Umrechnung Meter <-> Bildschirm.
#[derive(Debug, Clone, Copy)]
pub struct Xf {
    pub scale: f32,
    ox: f32,
    oy: f32,
}

impl Xf {
    pub fn fit(bounds: Bounds<Pixels>, r: &WorldRect) -> Xf {
        let bw = bounds.size.width.as_f32().max(1.0);
        let bh = bounds.size.height.as_f32().max(1.0);
        let scale = (bw / (2.0 * r.hw)).min(bh / (2.0 * r.hh));
        let c = bounds.center();
        Xf { scale, ox: c.x.as_f32() - r.cx * scale, oy: c.y.as_f32() + r.cy * scale }
    }
    pub fn to_screen(&self, p: [f32; 2]) -> Point<Pixels> {
        point(px(self.ox + p[0] * self.scale), px(self.oy - p[1] * self.scale))
    }
    pub fn to_world(&self, p: Point<Pixels>) -> [f32; 2] {
        [(p.x.as_f32() - self.ox) / self.scale, (self.oy - p.y.as_f32()) / self.scale]
    }
}

/// Umriss einer Maske in Metern relativ zur Mitte (Ring: zwei Linienzuege).
pub fn outline_local(m: &Mask) -> Vec<Vec<[f32; 2]>> {
    let (hw, hh) = (m.width * 0.5, m.height * 0.5);
    let ellipse = |sx: f32, sy: f32| -> Vec<[f32; 2]> {
        (0..72)
            .map(|i| {
                let a = i as f32 / 72.0 * std::f32::consts::TAU;
                [a.cos() * sx, a.sin() * sy]
            })
            .collect()
    };
    match m.shape {
        Shape::Ellipse => vec![ellipse(hw, hh)],
        Shape::Ring => {
            let k = (1.0 - m.ring_thickness).max(0.0);
            vec![ellipse(hw, hh), ellipse(hw * k, hh * k)]
        }
        Shape::Rectangle => vec![vec![[-hw, -hh], [hw, -hh], [hw, hh], [-hw, hh]]],
        Shape::RoundedRectangle => {
            let r = m.corner_radius.clamp(0.0, 1.0) * hw.min(hh);
            let mut v = Vec::new();
            for (cx, cy, start) in [(hw - r, hh - r, 0.0f32), (-hw + r, hh - r, 90.0), (-hw + r, -hh + r, 180.0), (hw - r, -hh + r, 270.0)] {
                for k in 0..=10 {
                    let a = (start + k as f32 * 9.0).to_radians();
                    v.push([cx + a.cos() * r, cy + a.sin() * r]);
                }
            }
            vec![v]
        }
        Shape::Polygon => vec![m.polygon_path().iter().map(|p| [p[0] * m.width, p[1] * m.height]).collect()],
    }
}

/// Punkt auf der Maske (Meter relativ zur Mitte) -> Ansicht von vorne (x, y in Metern).
pub fn project(m: &Mask, p: [f32; 2]) -> [f32; 2] {
    let q = Quat::from_euler_deg(m.rotation);
    let w = q.rotate(Vec3::new(p[0], p[1], 0.0));
    [m.position[0] + w.x, m.position[1] + w.y]
}

pub fn outline_world(m: &Mask) -> Vec<Vec<[f32; 2]>> {
    outline_local(m).into_iter().map(|l| l.into_iter().map(|p| project(m, p)).collect()).collect()
}

pub fn point_in_loops(loops: &[Vec<[f32; 2]>], p: [f32; 2]) -> bool {
    loops.iter().filter(|l| pitwindow_core::raster::point_in_polygon(l, p[0], p[1])).count() % 2 == 1
}

/// Ausschnitt, in dem alle Masken Platz haben.
pub fn fit_masks(masks: &[Mask]) -> WorldRect {
    let (mut x0, mut x1, mut y0, mut y1) = (-0.4f32, 0.4f32, 0.65f32, 1.3f32);
    for m in masks {
        for l in outline_world(m) {
            for p in l {
                x0 = x0.min(p[0]);
                x1 = x1.max(p[0]);
                y0 = y0.min(p[1]);
                y1 = y1.max(p[1]);
            }
        }
    }
    let (hw, hh) = ((x1 - x0) * 0.5 * 1.15 + 0.05, (y1 - y0) * 0.5 * 1.15 + 0.05);
    WorldRect { cx: (x0 + x1) * 0.5, cy: (y0 + y1) * 0.5, hw, hh }
}

/// Abstand eines Punktes zu einer Strecke, und wo auf der Strecke (0..1).
pub fn dist_to_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> (f32, f32) {
    let (vx, vy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = (vx * vx + vy * vy).max(1e-12);
    let t = (((p[0] - a[0]) * vx + (p[1] - a[1]) * vy) / len2).clamp(0.0, 1.0);
    let (dx, dy) = (p[0] - a[0] - t * vx, p[1] - a[1] - t * vy);
    ((dx * dx + dy * dy).sqrt(), t)
}

pub struct MaskDraw {
    pub loops: Vec<Vec<[f32; 2]>>,
    pub center: [f32; 2],
    pub name: SharedString,
    pub enabled: bool,
    pub selected: bool,
}

pub struct ShapeDraw {
    /// Punkte in Metern relativ zur Mitte.
    pub points: Vec<[f32; 2]>,
    pub smooth: bool,
    pub box_wh: [f32; 2],
    pub active_point: Option<usize>,
}

pub enum Scene {
    Front { masks: Vec<MaskDraw>, rect: WorldRect, key: Hsla },
    Shape { shape: ShapeDraw, rect: WorldRect, key: Hsla },
}

fn path_of(loops: &[Vec<Point<Pixels>>], builder: PathBuilder, close: bool) -> Option<Path> {
    let mut b = builder;
    let mut any = false;
    for l in loops {
        if l.len() < 2 {
            continue;
        }
        b.move_to(l[0]);
        for p in &l[1..] {
            b.line_to(*p);
        }
        if close {
            b.close();
        }
        any = true;
    }
    if !any {
        return None;
    }
    b.build().ok()
}

/// Rasterabstand in Metern: die Punkte liegen mindestens 22 px auseinander.
pub fn grid_step(scale: f32) -> f32 {
    [0.01f32, 0.02, 0.05, 0.1, 0.2, 0.5, 1.0].into_iter().find(|s| s * scale >= 22.0).unwrap_or(1.0)
}

fn grid(bounds: Bounds<Pixels>, xf: &Xf, window: &mut Window) {
    let step = grid_step(xf.scale);
    let tl = xf.to_world(bounds.origin);
    let br = xf.to_world(bounds.bottom_right());
    let (x0, x1) = ((tl[0] / step).floor() as i32, (br[0] / step).ceil() as i32);
    let (y0, y1) = ((br[1] / step).floor() as i32, (tl[1] / step).ceil() as i32);
    if (x1 - x0) as i64 * (y1 - y0) as i64 > 6000 {
        return;
    }
    for ix in x0..=x1 {
        for iy in y0..=y1 {
            let major = ix % 5 == 0 && iy % 5 == 0;
            let p = xf.to_screen([ix as f32 * step, iy as f32 * step]);
            let r = if major { 1.5 } else { 1.0 };
            let b = Bounds::new(point(p.x - px(r), p.y - px(r)), size(px(r * 2.0), px(r * 2.0)));
            window.paint_quad(fill(b, ca(TEXT, if major { 0.16 } else { 0.07 })).corner_radii(Corners::all(px(r))));
        }
    }
}

fn label(text: &SharedString, at: Point<Pixels>, color: Hsla, window: &mut Window, cx: &mut App) {
    let font = window.text_style().font();
    let run = TextRun { len: text.len(), font, color, background_color: None, underline: None, strikethrough: None };
    let line = window.text_system().shape_line(text.clone(), px(12.0), &[run], None);
    let w = line.width;
    let pad = px(6.0);
    let bg = Bounds::new(point(at.x - w / 2.0 - pad, at.y - px(10.0)), size(w + pad * 2.0, px(20.0)));
    window.paint_quad(fill(bg, ca(0x000000, 0.55)).corner_radii(Corners::all(px(6.0))));
    let _ = line.paint(point(at.x - w / 2.0, at.y - px(8.0)), px(16.0), TextAlign::Left, None, window, cx);
}

fn handle(at: Point<Pixels>, r: f32, fill_col: Hsla, ring: Hsla, window: &mut Window) {
    let b = Bounds::new(point(at.x - px(r), at.y - px(r)), size(px(r * 2.0), px(r * 2.0)));
    window.paint_quad(
        fill(b, fill_col).corner_radii(Corners::all(px(r))).border_widths(Edges::all(px(2.0))).border_color(ring),
    );
}

pub fn paint(bounds: Bounds<Pixels>, scene: Scene, window: &mut Window, cx: &mut App) {
    match scene {
        Scene::Front { masks, rect, key } => {
            let xf = Xf::fit(bounds, &rect);
            grid(bounds, &xf, window);
            // Mittellinie (x = 0).
            let top = xf.to_screen([0.0, rect.cy + rect.hh * 4.0]);
            let bottom = xf.to_screen([0.0, rect.cy - rect.hh * 4.0]);
            if let Some(p) = path_of(&[vec![top, bottom]], PathBuilder::stroke(px(1.0)).dash_array(&[px(4.0), px(6.0)]), false) {
                window.paint_path(p, ca(TEXT, 0.12));
            }
            for m in &masks {
                let loops: Vec<Vec<Point<Pixels>>> = m.loops.iter().map(|l| l.iter().map(|p| xf.to_screen(*p)).collect()).collect();
                if m.selected {
                    if let Some(p) = path_of(&loops, PathBuilder::stroke(px(10.0)), true) {
                        window.paint_path(p, ca(CYAN, 0.18));
                    }
                }
                let fill_col = if m.enabled { key.alpha(0.92) } else { ca(SUBTLE, 0.22) };
                if let Some(p) = path_of(&loops, PathBuilder::fill(), true) {
                    window.paint_path(p, fill_col);
                }
                let (w, col) = if m.selected { (2.0, c(CYAN)) } else { (1.0, ca(TEXT, if m.enabled { 0.35 } else { 0.25 })) };
                let stroke = if m.enabled { PathBuilder::stroke(px(w)) } else { PathBuilder::stroke(px(w)).dash_array(&[px(5.0), px(4.0)]) };
                if let Some(p) = path_of(&loops, stroke, true) {
                    window.paint_path(p, col);
                }
            }
            for m in &masks {
                label(&m.name, xf.to_screen(m.center), if m.selected { c(TEXT) } else { ca(TEXT, 0.8) }, window, cx);
            }
        }
        Scene::Shape { shape, rect, key } => {
            let xf = Xf::fit(bounds, &rect);
            grid(bounds, &xf, window);
            // Rahmen der Maske.
            let [bw, bh] = shape.box_wh;
            let frame: Vec<Point<Pixels>> =
                [[-bw / 2.0, -bh / 2.0], [bw / 2.0, -bh / 2.0], [bw / 2.0, bh / 2.0], [-bw / 2.0, bh / 2.0]].iter().map(|p| xf.to_screen(*p)).collect();
            if let Some(p) = path_of(&[frame], PathBuilder::stroke(px(1.0)).dash_array(&[px(4.0), px(4.0)]), true) {
                window.paint_path(p, ca(TEXT, 0.25));
            }
            // Mittelpunkt.
            let o = xf.to_screen([0.0, 0.0]);
            for (a, b) in [([-6.0, 0.0], [6.0, 0.0]), ([0.0, -6.0], [0.0, 6.0])] {
                let seg = vec![point(o.x + px(a[0]), o.y + px(a[1])), point(o.x + px(b[0]), o.y + px(b[1]))];
                if let Some(p) = path_of(&[seg], PathBuilder::stroke(px(1.5)), false) {
                    window.paint_path(p, ca(TEXT, 0.4));
                }
            }
            let pts: Vec<Point<Pixels>> = shape.points.iter().map(|p| xf.to_screen(*p)).collect();
            if pts.len() >= 3 {
                let curve: Vec<Point<Pixels>> = if shape.smooth {
                    smooth_closed(&shape.points, SMOOTH_STEPS).iter().map(|p| xf.to_screen(*p)).collect()
                } else {
                    pts.clone()
                };
                if let Some(p) = path_of(&[curve.clone()], PathBuilder::fill(), true) {
                    window.paint_path(p, key.alpha(0.55));
                }
                if let Some(p) = path_of(&[curve], PathBuilder::stroke(px(2.0)), true) {
                    window.paint_path(p, c(CYAN));
                }
                if shape.smooth {
                    // Kontrollpolygon duenn anzeigen.
                    if let Some(p) = path_of(&[pts.clone()], PathBuilder::stroke(px(1.0)).dash_array(&[px(3.0), px(4.0)]), true) {
                        window.paint_path(p, ca(TEXT, 0.3));
                    }
                }
            } else if pts.len() == 2 {
                if let Some(p) = path_of(&[pts.clone()], PathBuilder::stroke(px(2.0)), false) {
                    window.paint_path(p, c(CYAN));
                }
            }
            for (i, p) in pts.iter().enumerate() {
                let active = shape.active_point == Some(i);
                let (r, fill_col) = if i == 0 { (7.0, c(AMBER)) } else { (6.0, c(0xffffff)) };
                handle(*p, if active { r + 2.0 } else { r }, fill_col, if active { c(ACCENT) } else { c(0x0b0b0e) }, window);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn ring_hit_test_has_hole() {
        let m = Mask { shape: Shape::Ring, ring_thickness: 0.3, ..Mask::default() };
        let loops = outline_world(&m);
        assert!(!point_in_loops(&loops, [0.0, 1.0]), "Loch in der Mitte");
        assert!(point_in_loops(&loops, [0.19, 1.0]), "Ring");
        assert!(!point_in_loops(&loops, [0.3, 1.0]), "aussen");
    }

    #[test]
    fn yaw_shrinks_front_view() {
        let m = Mask { shape: Shape::Rectangle, rotation: [60.0, 0.0, 0.0], ..Mask::default() };
        let w = outline_world(&m)[0].iter().map(|p| p[0]).fold(f32::MIN, f32::max);
        assert!((w - 0.1).abs() < 1e-4, "{w}");
    }

    #[test]
    fn segment_distance() {
        let (d, t) = dist_to_segment([0.5, 1.0], [0.0, 0.0], [1.0, 0.0]);
        assert!((d - 1.0).abs() < 1e-6 && (t - 0.5).abs() < 1e-6);
    }
}
