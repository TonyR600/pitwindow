//! Masken als Bild (RGBA8, vormultipliertes Alpha, Zeile 0 = oben).
//!
//! Innerhalb der Form steht die Key-Farbe mit voller Deckkraft, ausserhalb ist
//! alles durchsichtig. Kanten sind bewusst hart: halbtransparente Kantenpixel
//! wuerden mit dem Spielbild gemischt und ergaeben einen Farbsaum, den
//! Virtual Desktop nicht als Key-Farbe erkennt.

use crate::config::{Mask, SMOOTH_STEPS, Shape, smooth_closed};

#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    /// RGBA8, vormultipliert, Zeile fuer Zeile ohne Luecken.
    pub rgba: Vec<u8>,
}

impl Image {
    pub fn new(width: u32, height: u32) -> Image {
        Image { width, height, rgba: vec![0; (width * height * 4) as usize] }
    }

    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * self.width + x) * 4) as usize;
        [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2], self.rgba[i + 3]]
    }

    pub fn set(&mut self, x: u32, y: u32, p: [u8; 4]) {
        let i = ((y * self.width + x) * 4) as usize;
        self.rgba[i..i + 4].copy_from_slice(&p);
    }

    /// Tauscht Rot und Blau (fuer BGRA-Formate).
    pub fn swap_red_blue(&mut self) {
        for px in self.rgba.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
    }

    /// Rechnet sRGB-Farbwerte in lineare Werte um (fuer Swapchains ohne _SRGB).
    /// Alpha bleibt; bei vormultiplizierten Pixeln mit Alpha 0 oder 255 exakt.
    pub fn srgb_to_linear_in_place(&mut self) {
        let lut: Vec<u8> = (0..256)
            .map(|v| (srgb_to_linear(v as f32 / 255.0) * 255.0).round() as u8)
            .collect();
        for px in self.rgba.chunks_exact_mut(4) {
            for c in &mut px[..3] {
                *c = lut[*c as usize];
            }
        }
    }
}

pub fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// Texturgroesse fuer eine Maske.
pub fn texture_size(mask: &Mask, pixels_per_meter: f32, max: u32) -> (u32, u32) {
    let px = |m: f32| ((m * pixels_per_meter).round() as u32).clamp(16, max.max(16));
    (px(mask.width), px(mask.height))
}

/// Liegt der Punkt (in Metern, Mittelpunkt = 0) innerhalb der Form?
pub fn inside(mask: &Mask, x: f32, y: f32) -> bool {
    let hw = mask.width * 0.5;
    let hh = mask.height * 0.5;
    if x.abs() > hw || y.abs() > hh {
        return false;
    }
    match mask.shape {
        Shape::Rectangle => true,
        Shape::Ellipse => (x / hw).powi(2) + (y / hh).powi(2) <= 1.0,
        Shape::Ring => {
            let d = (x / hw).powi(2) + (y / hh).powi(2);
            let inner = (1.0 - mask.ring_thickness.clamp(0.0, 1.0)).max(0.0);
            d <= 1.0 && d >= inner * inner
        }
        Shape::RoundedRectangle => {
            let r = mask.corner_radius.clamp(0.0, 1.0) * hw.min(hh);
            let cx = x.abs() - (hw - r);
            let cy = y.abs() - (hh - r);
            if cx <= 0.0 || cy <= 0.0 {
                true
            } else {
                cx * cx + cy * cy <= r * r
            }
        }
        Shape::Polygon => {
            let path = mask.polygon_path();
            point_in_polygon(&path, x / mask.width, y / mask.height)
        }
    }
}

/// Gerade-Ungerade-Regel.
pub fn point_in_polygon(path: &[[f32; 2]], x: f32, y: f32) -> bool {
    let n = path.len();
    if n < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let (a, b) = (path[i], path[j]);
        if (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Fuellt ein Polygon (Pixelkoordinaten) zeilenweise; Pixelmitten zaehlen.
fn fill_polygon(path: &[[f32; 2]], width: u32, height: u32) -> Vec<bool> {
    let mut bits = vec![false; (width * height) as usize];
    let n = path.len();
    if n < 3 {
        return bits;
    }
    let mut xs: Vec<f32> = Vec::with_capacity(16);
    for py in 0..height {
        let y = py as f32 + 0.5;
        xs.clear();
        let mut j = n - 1;
        for i in 0..n {
            let (a, b) = (path[i], path[j]);
            if (a[1] > y) != (b[1] > y) {
                xs.push(a[0] + (y - a[1]) * (b[0] - a[0]) / (b[1] - a[1]));
            }
            j = i;
        }
        xs.sort_by(|a, b| a.total_cmp(b));
        for pair in xs.chunks_exact(2) {
            // Pixel x, deren Mitte x+0.5 im Intervall liegt.
            let from = (pair[0] - 0.5).ceil().max(0.0) as u32;
            let to = (pair[1] - 0.5).ceil().min(width as f32) as u32;
            for px in from..to.max(from) {
                bits[(py * width + px) as usize] = true;
            }
        }
    }
    bits
}

/// Welche Pixel gehoeren zur Form?
fn coverage(mask: &Mask, width: u32, height: u32) -> Vec<bool> {
    if mask.shape == Shape::Polygon {
        let path: Vec<[f32; 2]> = mask
            .polygon_path()
            .iter()
            .map(|p| [(p[0] + 0.5) * width as f32, (0.5 - p[1]) * height as f32])
            .collect();
        return fill_polygon(&path, width, height);
    }
    let mpx_x = mask.width / width as f32;
    let mpx_y = mask.height / height as f32;
    let mut bits = Vec::with_capacity((width * height) as usize);
    for py in 0..height {
        for px in 0..width {
            let x = (px as f32 + 0.5) * mpx_x - mask.width * 0.5;
            let y = mask.height * 0.5 - (py as f32 + 0.5) * mpx_y;
            bits.push(inside(mask, x, y));
        }
    }
    bits
}

/// Zeichnet die Maske. `outline` = (Farbe, Breite in Pixeln) fuer den
/// Bearbeitungsmodus: ein farbiger Rand innen an der Kante.
pub fn rasterize_mask(
    mask: &Mask,
    key: [u8; 3],
    width: u32,
    height: u32,
    outline: Option<([u8; 3], u32)>,
) -> Image {
    let mut img = Image::new(width, height);
    let bits = coverage(mask, width, height);
    let at = |x: i64, y: i64| -> bool {
        x >= 0 && y >= 0 && x < width as i64 && y < height as i64 && bits[(y as u32 * width + x as u32) as usize]
    };
    for py in 0..height {
        for px in 0..width {
            if !bits[(py * width + px) as usize] {
                continue;
            }
            let mut color = key;
            if let Some((oc, w)) = outline {
                let w = w as i64;
                let (x, y) = (px as i64, py as i64);
                let near_edge = [(-w, 0), (w, 0), (0, -w), (0, w), (-w, -w), (w, w), (-w, w), (w, -w)]
                    .iter()
                    .any(|(dx, dy)| !at(x + dx, y + dy));
                if near_edge {
                    color = oc;
                }
            }
            img.set(px, py, [color[0], color[1], color[2], 255]);
        }
    }
    img
}

fn stamp_disc(img: &mut Image, cx: f32, cy: f32, r: f32, color: [u8; 4]) {
    let (x0, x1) = ((cx - r).floor().max(0.0) as u32, ((cx + r).ceil() as u32).min(img.width));
    let (y0, y1) = ((cy - r).floor().max(0.0) as u32, ((cy + r).ceil() as u32).min(img.height));
    for y in y0..y1 {
        for x in x0..x1 {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            if dx * dx + dy * dy <= r * r {
                img.set(x, y, color);
            }
        }
    }
}

fn draw_line(img: &mut Image, a: [f32; 2], b: [f32; 2], r: f32, color: [u8; 4]) {
    let (x0, x1) = ((a[0].min(b[0]) - r).floor().max(0.0) as u32, ((a[0].max(b[0]) + r).ceil() as u32).min(img.width));
    let (y0, y1) = ((a[1].min(b[1]) - r).floor().max(0.0) as u32, ((a[1].max(b[1]) + r).ceil() as u32).min(img.height));
    let (vx, vy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = (vx * vx + vy * vy).max(1e-6);
    for y in y0..y1 {
        for x in x0..x1 {
            let (px, py) = (x as f32 + 0.5 - a[0], y as f32 + 0.5 - a[1]);
            let t = ((px * vx + py * vy) / len2).clamp(0.0, 1.0);
            let (dx, dy) = (px - t * vx, py - t * vy);
            if dx * dx + dy * dy <= r * r {
                img.set(x, y, color);
            }
        }
    }
}

/// Zeichenflaeche fuer den Freiform-Modus im Headset: ueberall Key-Farbe
/// (dort ist die echte Umgebung zu sehen), darauf die bisherigen Punkte und
/// Kanten in auffaelligen Farben. `points_m` in Metern relativ zur Mitte.
pub fn rasterize_draw_canvas(
    canvas_m: [f32; 2],
    points_m: &[[f32; 2]],
    smooth: bool,
    key: [u8; 3],
    width: u32,
    height: u32,
) -> Image {
    let mut img = Image::new(width, height);
    for px in img.rgba.chunks_exact_mut(4) {
        px.copy_from_slice(&[key[0], key[1], key[2], 255]);
    }
    let to_px = |p: [f32; 2]| [(p[0] / canvas_m[0] + 0.5) * width as f32, (0.5 - p[1] / canvas_m[1]) * height as f32];
    let unit = width.max(height) as f32 / 300.0;
    let border = [255, 255, 255, 255];
    // Rahmen der Zeichenflaeche.
    let (w, h) = (width as f32, height as f32);
    for (a, b) in [([0.0, 0.0], [w, 0.0]), ([w, 0.0], [w, h]), ([w, h], [0.0, h]), ([0.0, h], [0.0, 0.0])] {
        draw_line(&mut img, a, b, unit * 1.5, border);
    }
    let pts: Vec<[f32; 2]> = points_m.iter().map(|p| to_px(*p)).collect();
    let edge = [0, 230, 255, 255];
    if pts.len() >= 2 {
        let path = if smooth && pts.len() >= 3 { smooth_closed(&pts, SMOOTH_STEPS) } else { pts.clone() };
        let closed = pts.len() >= 3;
        let segs = if closed { path.len() } else { path.len() - 1 };
        for i in 0..segs {
            draw_line(&mut img, path[i], path[(i + 1) % path.len()], unit * 1.2, edge);
        }
    }
    for (i, p) in pts.iter().enumerate() {
        let r = if i == 0 { unit * 4.0 } else { unit * 3.0 };
        stamp_disc(&mut img, p[0], p[1], r + unit, [0, 0, 0, 255]);
        stamp_disc(&mut img, p[0], p[1], r, if i == 0 { [255, 210, 0, 255] } else { [255, 255, 255, 255] });
    }
    img
}

/// Fadenkreuz fuer den Zeichenmodus (weiss mit dunklem Rand, sonst durchsichtig).
pub fn crosshair(size: u32) -> Image {
    let mut img = Image::new(size, size);
    let c = size as f32 * 0.5;
    let u = size as f32 / 32.0;
    let dark = [0, 0, 0, 200];
    let light = [255, 255, 255, 255];
    for (r, col) in [(1.6 * u, dark), (0.9 * u, light)] {
        for (a, b) in [
            ([c, 2.0 * u], [c, c - 4.0 * u]),
            ([c, c + 4.0 * u], [c, size as f32 - 2.0 * u]),
            ([2.0 * u, c], [c - 4.0 * u, c]),
            ([c + 4.0 * u, c], [size as f32 - 2.0 * u, c]),
        ] {
            draw_line(&mut img, a, b, r, col);
        }
    }
    stamp_disc(&mut img, c, c, 2.2 * u, dark);
    stamp_disc(&mut img, c, c, 1.3 * u, [255, 210, 0, 255]);
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mask(shape: Shape) -> Mask {
        Mask { shape, width: 0.4, height: 0.2, ..Mask::default() }
    }

    #[test]
    fn ellipse_center_keyed_corner_clear() {
        let m = mask(Shape::Ellipse);
        let img = rasterize_mask(&m, [255, 0, 255], 80, 40, None);
        assert_eq!(img.pixel(40, 20), [255, 0, 255, 255]);
        assert_eq!(img.pixel(0, 0), [0, 0, 0, 0]);
        assert_eq!(img.pixel(79, 39), [0, 0, 0, 0]);
    }

    #[test]
    fn rectangle_fills_everything() {
        let img = rasterize_mask(&mask(Shape::Rectangle), [0, 255, 0], 20, 10, None);
        assert!(img.rgba.chunks_exact(4).all(|p| p == [0, 255, 0, 255]));
    }

    #[test]
    fn ring_has_hole() {
        let m = Mask { ring_thickness: 0.3, ..mask(Shape::Ring) };
        let img = rasterize_mask(&m, [255, 0, 255], 100, 50, None);
        assert_eq!(img.pixel(50, 25)[3], 0, "Mitte frei");
        assert_eq!(img.pixel(3, 25)[3], 255, "Rand gefuellt");
    }

    #[test]
    fn rounded_rect_cuts_corners_only() {
        let m = Mask { corner_radius: 1.0, ..mask(Shape::RoundedRectangle) };
        let img = rasterize_mask(&m, [255, 0, 255], 80, 40, None);
        assert_eq!(img.pixel(0, 0)[3], 0);
        assert_eq!(img.pixel(40, 0)[3], 255);
        assert_eq!(img.pixel(0, 20)[3], 255);
    }

    #[test]
    fn outline_marks_edge_not_center() {
        let img = rasterize_mask(&mask(Shape::Rectangle), [255, 0, 255], 40, 20, Some(([255, 220, 0], 2)));
        assert_eq!(img.pixel(0, 10), [255, 220, 0, 255]);
        assert_eq!(img.pixel(20, 10), [255, 0, 255, 255]);
    }

    #[test]
    fn polygon_triangle_fills_inside_only() {
        let m = Mask {
            shape: Shape::Polygon,
            width: 0.4,
            height: 0.4,
            points: vec![[-0.5, -0.5], [0.5, -0.5], [0.0, 0.5]],
            ..Mask::default()
        };
        let img = rasterize_mask(&m, [255, 0, 255], 100, 100, None);
        assert_eq!(img.pixel(50, 90)[3], 255, "unten Mitte");
        assert_eq!(img.pixel(50, 5)[3], 255, "Spitze");
        assert_eq!(img.pixel(5, 5)[3], 0, "oben links frei");
        assert_eq!(img.pixel(95, 5)[3], 0, "oben rechts frei");
        // Gleiches Ergebnis wie die langsame Einzelpunkt-Pruefung.
        for (x, y) in [(20u32, 60u32), (70, 30), (50, 50), (10, 95), (30, 20)] {
            let xm = (x as f32 + 0.5) / 100.0 * 0.4 - 0.2;
            let ym = 0.2 - (y as f32 + 0.5) / 100.0 * 0.4;
            assert_eq!(img.pixel(x, y)[3] == 255, inside(&m, xm, ym), "({x},{y})");
        }
    }

    #[test]
    fn polygon_outline_and_smoothing() {
        let mut m = Mask { shape: Shape::Polygon, points: crate::config::default_polygon(), ..Mask::default() };
        let img = rasterize_mask(&m, [255, 0, 255], 80, 80, Some(([255, 210, 0], 3)));
        assert_eq!(img.pixel(40, 40), [255, 0, 255, 255]);
        assert_eq!(img.pixel(40, 3), [255, 210, 0, 255]);
        m.smooth = true;
        let path = m.polygon_path();
        assert_eq!(path.len(), 8 * crate::config::SMOOTH_STEPS);
        let img = rasterize_mask(&m, [255, 0, 255], 80, 80, None);
        assert_eq!(img.pixel(40, 40)[3], 255);
        assert_eq!(img.pixel(1, 1)[3], 0);
    }

    #[test]
    fn draw_canvas_is_keyed_with_marks() {
        let pts = [[-0.1, -0.1], [0.1, -0.1], [0.0, 0.1]];
        let img = rasterize_draw_canvas([0.8, 0.6], &pts, false, [255, 0, 255], 400, 300);
        assert_eq!(img.pixel(100, 150), [255, 0, 255, 255]);
        // Erster Punkt (gelb) bei (-0.1, -0.1) -> Pixel (150, 200).
        assert_eq!(img.pixel(150, 200), [255, 210, 0, 255]);
        let cross = crosshair(64);
        assert_eq!(cross.pixel(0, 0)[3], 0);
        assert_eq!(cross.pixel(32, 32), [255, 210, 0, 255]);
    }

    #[test]
    fn texture_size_clamped() {
        let m = Mask { width: 0.01, height: 10.0, ..Mask::default() };
        assert_eq!(texture_size(&m, 800.0, 2048), (16, 2048));
    }

    #[test]
    fn linear_conversion_keeps_pure_colors() {
        let mut img = rasterize_mask(&mask(Shape::Rectangle), [255, 0, 255], 4, 4, None);
        img.srgb_to_linear_in_place();
        assert_eq!(img.pixel(1, 1), [255, 0, 255, 255]);
    }
}
