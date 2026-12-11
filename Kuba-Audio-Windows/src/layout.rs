//! Native geometry, in logical pixels. Values measured from the v4 reference.
use eframe::egui::{pos2, vec2, Rect};

pub struct Layout {
    pub compact: bool,
    pub tiny: bool,
    pub shell: Rect,
    pub logo: Rect,
    pub brand_rule: Rect,
    pub brand_label: Rect,
    pub connection: Rect,
    pub connect_button: Rect,
    pub status_dot: Rect,
    pub status_text: Rect,
    pub header_rule_y: f32,
    pub section_y: f32,
    pub auri: Rect,
    pub mali: Rect,
    pub panel: Rect,
    pub photo: Rect,
    pub copy: Rect,
    pub height: f32,
}
fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
impl Layout {
    pub fn new(width: f32, connected: bool, busy: bool, body_h: f32, error_h: f32) -> Self {
        let compact = width <= 700.0;
        let tiny = width <= 360.0;
        let sw = (width - if compact { 32.0 } else { 48.0 }).clamp(1.0, 1160.0);
        let sx = (width - sw) / 2.0;
        let mut cw = match (compact, connected) {
            (false, false) => 334.89,
            (false, true) => 305.0,
            (true, false) => 276.42,
            (true, true) => 280.0,
        };
        let mut bw = match (compact, connected) {
            (false, false) => 96.69,
            (false, true) => 108.34,
            (true, false) => 78.02,
            (true, true) => 88.02,
        };
        if busy {
            cw += 24.0;
            bw += 24.0;
        }
        let stacked = compact && (width <= 500.0 || sw < 166.0 + 12.0 + cw);
        let hh = if stacked {
            112.0
        } else if compact {
            75.0
        } else {
            82.0
        };
        let logo = if compact {
            r(sx, if stacked { 12.0 } else { 22.5 }, 58.0, 25.0)
        } else {
            r(sx, 20.5, 64.0, 27.0)
        };
        let brand_rule = if compact {
            r(sx + 68.0, logo.top() + 2.5, 1.0, 20.0)
        } else {
            r(sx + 77.0, 22.0, 1.0, 24.0)
        };
        let brand_label = if compact {
            r(sx + 80.0, logo.top() + 4.5, 85.81, 16.0)
        } else {
            r(sx + 92.0, 26.0, 94.06, 16.0)
        };
        let connection = if stacked {
            r(sx, 49.0, sw, 46.0)
        } else if compact {
            r(sx + sw - cw, 12.0, cw, 46.0)
        } else {
            r(sx + sw - cw, 6.0, cw, 56.0)
        };
        let bp = if compact { 7.0 } else { 8.0 };
        let bh = if compact { 34.0 } else { 42.0 };
        let connect_button = r(
            connection.right() - bp - bw,
            connection.center().y - bh / 2.0,
            bw,
            bh,
        );
        let ds = if compact { 7.0 } else { 8.0 };
        let status_dot = r(
            connection.left() + if compact { 11.0 } else { 14.0 },
            connection.center().y - ds / 2.0,
            ds,
            ds,
        );
        let stx = status_dot.right() + if compact { 7.0 } else { 9.0 };
        let status_text = r(
            stx,
            connection.top() + 3.0,
            (connect_button.left() - 8.0 - stx).max(1.0),
            connection.height() - 6.0,
        );
        let section_y = hh + if compact { 28.0 } else { 42.0 };
        let py = section_y + 16.0 + if compact { 14.0 } else { 18.0 };
        let ph = if compact { 66.0 } else { 78.0 };
        let gap = if width <= 500.0 {
            8.0
        } else if compact {
            10.0
        } else {
            12.0
        };
        let (aw, mw): (f32, f32) = if tiny {
            (172.81, 124.39)
        } else if width <= 500.0 {
            (194.09, 140.83)
        } else if compact {
            (195.09, 141.83)
        } else {
            (241.66, 176.0)
        };
        let auri = r(sx, py, aw.min(sw), ph);
        let mali = if aw + gap + mw <= sw {
            r(auri.right() + gap, py, mw, ph)
        } else {
            r(sx, py + ph + gap, mw.min(sw), ph)
        };
        let panel_y = mali.bottom() + if compact { 28.0 } else { 40.0 };
        let pad = if tiny {
            17.0
        } else if compact {
            21.0
        } else {
            29.0
        };
        let inner_w = (sw - 2.0 * pad).max(1.0);
        let photo_w = if compact { inner_w.min(260.0) } else { 310.0 };
        let photo_h = photo_w * 1.25;
        let copy_h = 16.0
            + (if compact { 12.0 } else { 14.0 })
            + (if compact { 44.0 } else { 53.0 })
            + 12.0
            + body_h
            + error_h;
        let (photo, copy, panel_h) = if compact {
            let img = r(sx + (sw - photo_w) / 2.0, panel_y + pad, photo_w, photo_h);
            let text = r(sx + pad, img.bottom() + 24.0, inner_w, copy_h);
            (img, text, 2.0 * pad + photo_h + 24.0 + copy_h)
        } else {
            let h = photo_h.max(copy_h);
            let img = r(sx + pad, panel_y + pad, photo_w, photo_h);
            let text = r(
                img.right() + 32.0,
                panel_y + pad,
                (inner_w - photo_w - 32.0).max(1.0),
                copy_h,
            );
            (img, text, 2.0 * pad + h)
        };
        let panel = r(sx, panel_y, sw, panel_h);
        let height = panel.bottom() + 48.0;
        Self {
            compact,
            tiny,
            shell: r(sx, 0.0, sw, height),
            logo,
            brand_rule,
            brand_label,
            connection,
            connect_button,
            status_dot,
            status_text,
            header_rule_y: hh - 0.5,
            section_y,
            auri,
            mali,
            panel,
            photo,
            copy,
            height,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn near(a: f32, b: f32) {
        assert!((a - b).abs() < 0.06, "{a} != {b}");
    }
    #[test]
    fn desktop_reference_geometry() {
        let l = Layout::new(1312.0, false, false, 46.5, 0.0);
        near(l.shell.left(), 76.0);
        near(l.shell.width(), 1160.0);
        near(l.auri.top(), 158.0);
        near(l.auri.width(), 241.66);
        near(l.mali.left(), 329.66);
        near(l.panel.top(), 276.0);
        near(l.panel.height(), 445.5);
        near(l.photo.left(), 105.0);
        near(l.photo.top(), 305.0);
        near(l.copy.left(), 447.0);
        near(l.copy.top(), 305.0);
        near(l.connection.left(), 901.11);
    }
    #[test]
    fn compact_reference_geometry() {
        let l = Layout::new(390.0, false, false, 65.0625, 0.0);
        near(l.auri.top(), 170.0);
        near(l.mali.left(), 218.09);
        near(l.panel.top(), 264.0);
        near(l.photo.top(), 285.0);
        near(l.copy.top(), 634.0);
        near(l.panel.height(), 540.0625);
        let l = Layout::new(320.0, false, false, 86.75, 0.0);
        near(l.mali.top(), 244.0);
        near(l.panel.top(), 338.0);
        near(l.photo.width(), 254.0);
    }
    #[test]
    fn no_horizontal_overflow() {
        for width in [
            320., 360., 390., 500., 501., 700., 701., 900., 1248., 1312., 1920.,
        ] {
            for connected in [false, true] {
                for busy in [false, true] {
                    let l = Layout::new(width, connected, busy, 100., 32.);
                    for rect in [
                        l.auri,
                        l.mali,
                        l.panel,
                        l.photo,
                        l.copy,
                        l.connection,
                        l.connect_button,
                    ] {
                        assert!(
                            rect.left() >= -0.01 && rect.right() <= width + 0.01,
                            "{width}: {rect:?}"
                        );
                    }
                    assert!(l.panel.contains_rect(l.photo));
                    assert!(l.panel.contains_rect(l.copy));
                }
            }
        }
    }
}
