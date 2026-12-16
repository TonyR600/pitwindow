//! Textfeld fuer die Anzeige im Headset (Bearbeitungsmodus und Tastenhilfe).
//! Nutzt eine Windows-Systemschrift; fehlt sie, gibt es keine Textanzeige.

use crate::raster::Image;

pub struct TextRenderer {
    font: fontdue::Font,
}

#[derive(Clone, Debug)]
pub struct Line {
    pub text: String,
    pub color: [u8; 3],
    /// Groesse relativ zur Grundschrift (1.0 = normal).
    pub scale: f32,
}

impl Line {
    pub fn new(text: impl Into<String>) -> Line {
        Line { text: text.into(), color: [235, 235, 235], scale: 1.0 }
    }
    pub fn title(text: impl Into<String>) -> Line {
        Line { text: text.into(), color: [255, 205, 40], scale: 1.15 }
    }
    pub fn dim(text: impl Into<String>) -> Line {
        Line { text: text.into(), color: [160, 170, 185], scale: 0.9 }
    }
    pub fn warn(text: impl Into<String>) -> Line {
        Line { text: text.into(), color: [255, 120, 90], scale: 1.0 }
    }
}

impl TextRenderer {
    pub fn from_bytes(bytes: &[u8]) -> Option<TextRenderer> {
        fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default())
            .ok()
            .map(|font| TextRenderer { font })
    }

    pub fn from_system() -> Option<TextRenderer> {
        let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
        for name in ["segoeui.ttf", "arial.ttf", "tahoma.ttf", "verdana.ttf"] {
            let path = std::path::Path::new(&windir).join("Fonts").join(name);
            if let Ok(bytes) = std::fs::read(&path) {
                if let Some(r) = TextRenderer::from_bytes(&bytes) {
                    return Some(r);
                }
            }
        }
        None
    }

    /// Zeichnet ein Feld mit dunklem Hintergrund. `width` in Pixeln,
    /// `px` = Schriftgroesse in Pixeln. Die Hoehe ergibt sich aus den Zeilen.
    pub fn render_panel(&self, lines: &[Line], width: u32, px: f32) -> Image {
        let pad = (px * 0.8).round() as u32;
        let line_h = |scale: f32| (px * scale * 1.35).ceil() as u32;
        let height = (pad * 2 + lines.iter().map(|l| line_h(l.scale)).sum::<u32>()).max(8);
        let mut img = Image::new(width, height);

        // Hintergrund mit abgerundeten Ecken.
        let bg = [18.0f32, 20.0, 26.0];
        let bg_a = 0.88f32;
        let radius = pad as f32;
        for y in 0..height {
            for x in 0..width {
                let cx = (x as f32 + 0.5).min(width as f32 - x as f32 - 0.5);
                let cy = (y as f32 + 0.5).min(height as f32 - y as f32 - 0.5);
                if cx < radius && cy < radius {
                    let dx = radius - cx;
                    let dy = radius - cy;
                    if dx * dx + dy * dy > radius * radius {
                        continue;
                    }
                }
                img.set(
                    x,
                    y,
                    [
                        (bg[0] * bg_a) as u8,
                        (bg[1] * bg_a) as u8,
                        (bg[2] * bg_a) as u8,
                        (255.0 * bg_a) as u8,
                    ],
                );
            }
        }

        let mut baseline_top = pad;
        for line in lines {
            let size = px * line.scale;
            let ascent = self
                .font
                .horizontal_line_metrics(size)
                .map(|m| m.ascent)
                .unwrap_or(size * 0.8);
            let baseline = baseline_top as f32 + ascent + (line_h(line.scale) as f32 - size * 1.2) * 0.5;
            let mut pen_x = pad as f32;
            for ch in line.text.chars() {
                let (m, bitmap) = self.font.rasterize(ch, size);
                let gx = (pen_x + m.xmin as f32).round() as i32;
                let gy = (baseline - m.height as f32 - m.ymin as f32).round() as i32;
                for by in 0..m.height {
                    for bx in 0..m.width {
                        let cov = bitmap[by * m.width + bx] as f32 / 255.0;
                        if cov <= 0.0 {
                            continue;
                        }
                        let x = gx + bx as i32;
                        let y = gy + by as i32;
                        if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
                            continue;
                        }
                        let d = img.pixel(x as u32, y as u32);
                        let mix = |src: u8, dst: u8| (src as f32 * cov + dst as f32 * (1.0 - cov)).round() as u8;
                        img.set(
                            x as u32,
                            y as u32,
                            [
                                mix(line.color[0], d[0]),
                                mix(line.color[1], d[1]),
                                mix(line.color[2], d[2]),
                                mix(255, d[3]),
                            ],
                        );
                    }
                }
                pen_x += m.advance_width;
                if pen_x > width as f32 - pad as f32 {
                    break;
                }
            }
            baseline_top += line_h(line.scale);
        }
        img
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_has_text_pixels() {
        let Some(r) = TextRenderer::from_system() else {
            eprintln!("keine Systemschrift gefunden, Test uebersprungen");
            return;
        };
        let img = r.render_panel(&[Line::title("PitWindow"), Line::new("Maske 1/2: Lenkrad")], 600, 28.0);
        assert!(img.height > 60);
        // Mindestens ein heller Textpixel.
        assert!(img.rgba.chunks_exact(4).any(|p| p[0] > 200 && p[3] > 200));
        // Hintergrund ist nicht die Key-Farbe.
        assert!(!img.rgba.chunks_exact(4).any(|p| p == [255, 0, 255, 255]));
    }
}
