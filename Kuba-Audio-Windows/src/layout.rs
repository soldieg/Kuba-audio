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
fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(width, height))
}
impl Layout {
    pub fn new(
        width: f32,
        connected: bool,
        busy: bool,
        body_height: f32,
        error_height: f32,
    ) -> Self {
        let compact = width <= 700.0;
        let tiny = width <= 360.0;
        let shell_width = (width - if compact { 32.0 } else { 48.0 }).clamp(1.0, 1160.0);
        let shell_left = (width - shell_width) / 2.0;
        let mut connection_width = match (compact, connected) {
            (false, false) => 334.89,
            (false, true) => 305.0,
            (true, false) => 276.42,
            (true, true) => 280.0,
        };
        let mut button_width = match (compact, connected) {
            (false, false) => 96.69,
            (false, true) => 108.34,
            (true, false) => 78.02,
            (true, true) => 88.02,
        };
        if busy {
            connection_width += 24.0;
            button_width += 24.0;
        }
        let stacked = compact && (width <= 500.0 || shell_width < 166.0 + 12.0 + connection_width);
        let header_height = if stacked {
            112.0
        } else if compact {
            75.0
        } else {
            82.0
        };
        let logo = if compact {
            rect(shell_left, if stacked { 12.0 } else { 22.5 }, 58.0, 25.0)
        } else {
            rect(shell_left, 20.5, 64.0, 27.0)
        };
        let brand_rule = if compact {
            rect(shell_left + 68.0, logo.top() + 2.5, 1.0, 20.0)
        } else {
            rect(shell_left + 77.0, 22.0, 1.0, 24.0)
        };
        let brand_label = if compact {
            rect(shell_left + 80.0, logo.top() + 4.5, 85.81, 16.0)
        } else {
            rect(shell_left + 92.0, 26.0, 94.06, 16.0)
        };
        let connection = if stacked {
            rect(shell_left, 49.0, shell_width, 46.0)
        } else if compact {
            rect(
                shell_left + shell_width - connection_width,
                12.0,
                connection_width,
                46.0,
            )
        } else {
            rect(
                shell_left + shell_width - connection_width,
                6.0,
                connection_width,
                56.0,
            )
        };
        let button_padding = if compact { 7.0 } else { 8.0 };
        let button_height = if compact { 34.0 } else { 42.0 };
        let connect_button = rect(
            connection.right() - button_padding - button_width,
            connection.center().y - button_height / 2.0,
            button_width,
            button_height,
        );
        let dot_size = if compact { 7.0 } else { 8.0 };
        let status_dot = rect(
            connection.left() + if compact { 11.0 } else { 14.0 },
            connection.center().y - dot_size / 2.0,
            dot_size,
            dot_size,
        );
        let status_left = status_dot.right() + if compact { 7.0 } else { 9.0 };
        let status_text = rect(
            status_left,
            connection.top() + 3.0,
            (connect_button.left() - 8.0 - status_left).max(1.0),
            connection.height() - 6.0,
        );
        let section_y = header_height + if compact { 28.0 } else { 42.0 };
        let products_top = section_y + 16.0 + if compact { 14.0 } else { 18.0 };
        let product_height = if compact { 66.0 } else { 78.0 };
        let product_gap = if width <= 500.0 {
            8.0
        } else if compact {
            10.0
        } else {
            12.0
        };
        let (auri_width, mali_width): (f32, f32) = if tiny {
            (172.81, 124.39)
        } else if width <= 500.0 {
            (194.09, 140.83)
        } else if compact {
            (195.09, 141.83)
        } else {
            (241.66, 176.0)
        };
        let auri = rect(
            shell_left,
            products_top,
            auri_width.min(shell_width),
            product_height,
        );
        let mali = if auri_width + product_gap + mali_width <= shell_width {
            rect(
                auri.right() + product_gap,
                products_top,
                mali_width,
                product_height,
            )
        } else {
            rect(
                shell_left,
                products_top + product_height + product_gap,
                mali_width.min(shell_width),
                product_height,
            )
        };
        let panel_y = mali.bottom() + if compact { 28.0 } else { 40.0 };
        let panel_padding = if tiny {
            17.0
        } else if compact {
            21.0
        } else {
            29.0
        };
        let inner_width = (shell_width - 2.0 * panel_padding).max(1.0);
        let photo_width = if compact {
            inner_width.min(260.0)
        } else {
            310.0
        };
        let photo_height = photo_width * 1.25;
        let details_height = 16.0
            + (if compact { 12.0 } else { 14.0 })
            + (if compact { 44.0 } else { 53.0 })
            + 12.0
            + body_height
            + error_height;
        let (photo, copy, panel_height) = if compact {
            let image_rect = rect(
                shell_left + (shell_width - photo_width) / 2.0,
                panel_y + panel_padding,
                photo_width,
                photo_height,
            );
            let details_rect = rect(
                shell_left + panel_padding,
                image_rect.bottom() + 24.0,
                inner_width,
                details_height,
            );
            (
                image_rect,
                details_rect,
                2.0 * panel_padding + photo_height + 24.0 + details_height,
            )
        } else {
            let height = photo_height.max(details_height);
            let image_rect = rect(
                shell_left + panel_padding,
                panel_y + panel_padding,
                photo_width,
                photo_height,
            );
            let details_rect = rect(
                image_rect.right() + 32.0,
                panel_y + panel_padding,
                (inner_width - photo_width - 32.0).max(1.0),
                details_height,
            );
            (image_rect, details_rect, 2.0 * panel_padding + height)
        };
        let panel = rect(shell_left, panel_y, shell_width, panel_height);
        let height = panel.bottom() + 48.0;
        Self {
            compact,
            tiny,
            shell: rect(shell_left, 0.0, shell_width, height),
            logo,
            brand_rule,
            brand_label,
            connection,
            connect_button,
            status_dot,
            status_text,
            header_rule_y: header_height - 0.5,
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
        let layout = Layout::new(1312.0, false, false, 46.5, 0.0);
        near(layout.shell.left(), 76.0);
        near(layout.shell.width(), 1160.0);
        near(layout.auri.top(), 158.0);
        near(layout.auri.width(), 241.66);
        near(layout.mali.left(), 329.66);
        near(layout.panel.top(), 276.0);
        near(layout.panel.height(), 445.5);
        near(layout.photo.left(), 105.0);
        near(layout.photo.top(), 305.0);
        near(layout.copy.left(), 447.0);
        near(layout.copy.top(), 305.0);
        near(layout.connection.left(), 901.11);
    }
    #[test]
    fn compact_reference_geometry() {
        let layout = Layout::new(390.0, false, false, 65.0625, 0.0);
        near(layout.auri.top(), 170.0);
        near(layout.mali.left(), 218.09);
        near(layout.panel.top(), 264.0);
        near(layout.photo.top(), 285.0);
        near(layout.copy.top(), 634.0);
        near(layout.panel.height(), 540.0625);
        let layout = Layout::new(320.0, false, false, 86.75, 0.0);
        near(layout.mali.top(), 244.0);
        near(layout.panel.top(), 338.0);
        near(layout.photo.width(), 254.0);
    }
    #[test]
    fn no_horizontal_overflow() {
        for width in [
            320., 359., 360., 361., 390., 499., 500., 501., 699., 700., 701., 900., 1248., 1312.,
            1920.,
        ] {
            for connected in [false, true] {
                for busy in [false, true] {
                    let layout = Layout::new(width, connected, busy, 100., 32.);
                    for rect in [
                        layout.auri,
                        layout.mali,
                        layout.panel,
                        layout.photo,
                        layout.copy,
                        layout.connection,
                        layout.connect_button,
                    ] {
                        assert!(
                            rect.left() >= -0.01 && rect.right() <= width + 0.01,
                            "{width}: {rect:?}"
                        );
                    }
                    assert!(layout.panel.contains_rect(layout.photo));
                    assert!(layout.panel.contains_rect(layout.copy));
                }
            }
        }
    }
}
