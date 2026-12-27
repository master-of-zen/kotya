use super::{HONEY, INK, Tap, WHITE, color, dot, ellipse, fill, oval, stroke};
use crate::motion::{ARROW_OUTLINE, ARROW_POINTS, CursorStyle, DOT_RADIUS, Pose, Pt, Settings};
use cairo::{Context, LineCap, LineJoin};

// Two keylines keep the silhouette visible over both light and dark windows.
fn outline(c: &Context, inside: u32) {
    for (ink, width) in [(WHITE, 2. * ARROW_OUTLINE), (INK, 2.4)] {
        color(c, ink, 1.);
        c.set_line_width(width);
        c.stroke_preserve().unwrap();
    }
    fill(c, inside);
}

fn arrow(c: &Context) {
    c.move_to(0., 0.);
    for Pt(x, y) in ARROW_POINTS {
        c.line_to(x, y);
    }
    c.close_path();
    outline(c, HONEY);
}

fn ring(c: &Context) {
    ellipse(c, Pt::default(), 5.3, 5.3);
    color(c, WHITE, 1.);
    c.set_line_width(4.2);
    c.stroke_preserve().unwrap();
    stroke(c, 2.1, INK);
}

fn crosshair(c: &Context) {
    for (width, ink) in [(4., WHITE), (2., INK)] {
        for sign in [-1., 1.] {
            c.move_to(4. * sign, 0.);
            c.line_to(8. * sign, 0.);
            c.move_to(0., 4. * sign);
            c.line_to(0., 8. * sign);
        }
        stroke(c, width, ink);
    }
    dot(c, Pt::default(), 2.75);
}

fn paw(c: &Context) {
    for side in [-1., 1.] {
        ellipse(c, Pt(side * 2., -4.25), 1.28, 1.7);
        ellipse(c, Pt(side * 5.4, -1.7), 1.13, 1.48);
    }
    c.move_to(-4.4, 3.3);
    c.curve_to(-4.4, 1.8, -2., -1., 0., -1.);
    c.curve_to(2., -1., 4.4, 1.8, 4.4, 3.3);
    c.curve_to(4.4, 6., 1.8, 5.3, 0., 4.75);
    c.curve_to(-1.8, 5.3, -4.4, 6., -4.4, 3.3);
    c.close_path();
    outline(c, 0xffadb8);
}

fn heart(c: &Context) {
    c.move_to(0., 5.6);
    c.curve_to(-12., -2., -3.8, -8.8, 0., -3.4);
    c.curve_to(3.8, -8.8, 12., -2., 0., 5.6);
    c.close_path();
    outline(c, 0xff627e);
    oval(c, Pt(-2.95, -2.45), 1.1, 0.95, WHITE);
}

fn paint(c: &Context, p: Pt, style: CursorStyle, scale: f64) {
    c.save().unwrap();
    c.translate(p.0, p.1);
    c.scale(scale, scale);
    c.set_line_cap(LineCap::Round);
    c.set_line_join(LineJoin::Round);
    match style {
        CursorStyle::Dot => dot(c, Pt::default(), DOT_RADIUS),
        CursorStyle::Arrow => arrow(c),
        CursorStyle::Ring => ring(c),
        CursorStyle::Crosshair => crosshair(c),
        CursorStyle::Paw => paw(c),
        CursorStyle::Heart => heart(c),
    }
    c.restore().unwrap();
}

/// Scale around the arrow tip or the center of each other style.
pub fn draw(c: &Context, p: Pt, pose: Pose, settings: &Settings) {
    let press = Tap::new(pose).map_or(0., |tap| tap.press);
    let shrink = if settings.cursor_style == CursorStyle::Dot {
        0.45
    } else {
        0.22
    };
    paint(
        c,
        p,
        settings.cursor_style,
        settings.cursor_scale() * (1. - shrink * press),
    );
}

pub fn preview(c: &Context, center: Pt, style: CursorStyle) {
    let (tip, zoom) = match style {
        CursorStyle::Dot => (Pt::default(), 2.4),
        CursorStyle::Arrow => (Pt(-6., -9.), 1.32),
        _ => (Pt::default(), 1.55),
    };
    paint(c, center + tip * zoom, style, zoom);
}

#[test]
fn markers_shrink_on_press_around_the_same_hotspot() {
    use crate::motion::Action;
    for style in CursorStyle::ALL {
        let coverage = |action| {
            let mut image = super::image(48, 48, |c| {
                draw(
                    c,
                    Pt(24., 24.),
                    Pose::new(action, 0.4, 0.),
                    &Settings {
                        cursor_style: style,
                        ..Default::default()
                    },
                );
            });
            let data = image.data().unwrap();
            let (pixels, _) = data.as_chunks::<4>();
            let alpha = |pixel: &[u8; 4]| u32::from_ne_bytes(*pixel) >> 24;
            assert_eq!(
                alpha(&pixels[24 * 48 + 24]) == 0,
                style == CursorStyle::Ring,
                "{style:?}"
            );
            pixels.iter().map(alpha).sum::<u32>()
        };
        let idle = coverage(Action::Idle);
        for click in [Action::Left, Action::Right, Action::Both] {
            let pressed = coverage(click);
            assert!(pressed > 0 && pressed < idle, "{style:?} {click:?}");
        }
    }
}
