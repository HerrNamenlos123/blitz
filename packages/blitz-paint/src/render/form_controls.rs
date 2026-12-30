use super::ElementCx;
use crate::color::Color;
use anyrender::{AntiAliasing, PaintScene};
use blitz_dom::local_name;
use kurbo::{Affine, BezPath, Cap, Circle, Join, Point, Rect, RoundedRect, Stroke};
use peniko::Fill;

impl ElementCx<'_, '_> {
    pub(super) fn draw_input(&self, scene: &mut impl PaintScene) {
        if self.element.name.local != local_name!("input") {
            return;
        }
        let Some(checked) = self.element.checkbox_input_checked() else {
            return;
        };

        let type_attr = self.node.attr(local_name!("type")).unwrap_or_default();
        let disabled = self.node.attr(local_name!("disabled")).is_some();

        // TODO: `accent-color`, which Stylo doesn't expose for Servo
        let (accent, outline, fill) = if disabled {
            (DISABLED, DISABLED, DISABLED_FILL)
        } else {
            (ACCENT, OUTLINE, Color::WHITE)
        };

        // A square in the middle of the box, whatever its shape
        let border_box = self.frame.border_box;
        let size = border_box.width().min(border_box.height());
        let square = Rect::from_center_size(border_box.center(), (size, size));
        let scale = size / SIZE;

        if type_attr.eq_ignore_ascii_case("checkbox") {
            let colors = if checked {
                (accent, accent)
            } else {
                (outline, fill)
            };
            draw_checkbox(scene, checked, square, self.transform, colors, scale);
        } else if type_attr.eq_ignore_ascii_case("radio") {
            let ring = if checked { accent } else { outline };
            let center = square.center();
            draw_radio_button(scene, checked, center, self.transform, (ring, fill), scale);
        }
    }
}

/// The colors of Chrome's controls
const ACCENT: Color = Color::from_rgb8(0, 117, 255);
const OUTLINE: Color = Color::from_rgb8(118, 118, 118);
const DISABLED: Color = Color::from_rgb8(209, 209, 209);
const DISABLED_FILL: Color = Color::from_rgb8(248, 248, 248);

/// The default size of a checkbox and radio button in CSS pixels, which the shapes are drawn for
const SIZE: f64 = 13.0;

/// `colors` are those of the outline and of the inside.
fn draw_checkbox(
    scene: &mut impl PaintScene,
    checked: bool,
    square: Rect,
    transform: Affine,
    (outline, fill): (Color, Color),
    scale: f64,
) {
    let mut fill_shape = |color: Color, shape: &RoundedRect| {
        scene.fill(
            Fill::NonZero,
            transform,
            color,
            None,
            shape,
            AntiAliasing::Enabled,
        );
    };
    fill_shape(outline, &square.to_rounded_rect(2.0 * scale));
    if !checked {
        let inside = square.inset(-scale);
        fill_shape(fill, &inside.to_rounded_rect(scale));
        return;
    }

    let mut tick = BezPath::new();
    tick.move_to((2.9, 6.8));
    tick.line_to((5.4, 9.3));
    tick.line_to((10.2, 3.6));
    tick.apply_affine(Affine::translate(square.origin().to_vec2()) * Affine::scale(scale));
    let style = Stroke::new(1.8 * scale)
        .with_caps(Cap::Butt)
        .with_join(Join::Miter);
    scene.stroke(
        &style,
        transform,
        Color::WHITE,
        None,
        &tick,
        AntiAliasing::Enabled,
    );
}

fn draw_radio_button(
    scene: &mut impl PaintScene,
    checked: bool,
    center: Point,
    transform: Affine,
    (outline, fill): (Color, Color),
    scale: f64,
) {
    let mut circle = |radius: f64, color: Color| {
        scene.fill(
            Fill::NonZero,
            transform,
            color,
            None,
            &Circle::new(center, radius * scale),
            AntiAliasing::Enabled,
        );
    };
    circle(6.5, outline);
    circle(5.5, fill);
    if checked {
        circle(3.5, outline);
    }
}
