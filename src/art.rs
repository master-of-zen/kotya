// The rig is projected from a ground plane. All distances are in cat units.
// One set of joints drives the desktop overlay, the inspector and the sheet.
pub mod cursor;
use crate::motion::{
    Action::*, Coat, DOT_RADIUS, Face, Look, PAW_CONTACT, PAW_HOLD, Pose, Pt, Settings, TAKEOFF,
    TOUCHDOWN, Track, smooth,
};
use cairo::{Context, Format, ImageSurface, LineCap, LineJoin};
use std::cell::Cell;
use std::f64::consts::{PI, TAU};

const WHITE: u32 = 0xfffefa;
const INK: u32 = 0x15151b;
const HONEY: u32 = 0xffc337;
struct Palette {
    fur: u32,
    shade: u32,
    detail: u32,
    eye: u32,
    rim: u32,
}
fn palette(coat: Coat) -> Palette {
    let (fur, shade, detail, eye, rim) = match coat {
        Coat::Midnight => (0x0e0e14, 0x060609, 0x34333e, 0xffc545, WHITE),
        Coat::Ginger => (0xffa43a, 0xe58027, 0xd46923, 0xa95422, WHITE),
        Coat::Snow => (0xfffbf5, 0xede7de, 0xd8ced2, 0x63b9c0, 0x383440),
        Coat::Smoke => (0x767c91, 0x575f74, 0x444960, 0xffdd84, WHITE),
        Coat::Calico => (0xfdf7ee, 0xe5d8c6, 0x27242b, 0xe79533, 0x41393c),
        Coat::Mocha => (0xb67c5a, 0x915c40, 0x613b2c, 0xdf9146, WHITE),
    };
    Palette {
        fur,
        shade,
        detail,
        eye,
        rim,
    }
}
pub fn color(c: &Context, col: u32, alpha: f64) {
    c.set_source_rgba(
        (col >> 16) as f64 / 255.,
        ((col >> 8) & 255) as f64 / 255.,
        (col & 255) as f64 / 255.,
        alpha,
    )
}
fn ellipse(c: &Context, p: Pt, w: f64, h: f64) {
    c.save().unwrap();
    c.translate(p.0, p.1);
    c.scale(w.max(0.01), h.max(0.01));
    c.new_sub_path();
    c.arc(0., 0., 1., 0., TAU);
    c.restore().unwrap();
}
fn fill(c: &Context, col: u32) {
    color(c, col, 1.);
    c.fill().unwrap();
}
fn oval(c: &Context, p: Pt, w: f64, h: f64, col: u32) {
    ellipse(c, p, w, h);
    fill(c, col);
}
fn line(c: &Context, points: &[Pt], width: f64, col: u32) {
    c.move_to(points[0].0, points[0].1);
    for p in &points[1..] {
        c.line_to(p.0, p.1);
    }
    stroke(c, width, col);
}
fn stroke(c: &Context, width: f64, col: u32) {
    color(c, col, 1.);
    c.set_line_width(width);
    c.stroke().unwrap();
}
fn joints(c: &Context, points: &[Pt], col: u32) {
    line(c, points, 0.85, col);
    for p in points {
        oval(c, *p, 1.05, 1.05, WHITE);
        oval(c, *p, 0.65, 0.65, col);
    }
}
fn head_shape(c: &Context, profile: f64) {
    c.move_to(-17., -2.);
    c.curve_to(-16., -10., -15.2, -15., -13.6, -19.4);
    c.curve_to(-12.5, -22.6, -10.6, -22.7, -8.2, -20.);
    c.curve_to(-6.2, -18., -4.7, -15.4, -3., -13.8);
    c.curve_to(-1.7, -14., 1.7, -14., 3., -13.8);
    c.curve_to(4.7, -15.4, 6.3, -18., 8.4, -20. + profile * 3.);
    c.curve_to(
        10.6,
        -22.7 + profile * 3.,
        12.6,
        -22.5 + profile * 3.,
        13.7,
        -19.2 + profile * 3.,
    );
    c.curve_to(15.8, -11., 17.4, -6., 17.4, -0.2);
    c.curve_to(17.4, 9.6, 10.6, 15., 0., 15.);
    c.curve_to(-11., 15., -18.8, 10., -17., -2.);
    c.close_path();
}
// All presets share the animated squint and the downward sleeping arc.
fn eye(c: &Context, look: Look, far: bool, lid: f64, iris: u32, dark_fur: bool) {
    let face = look.face;
    // The Calico patch runs across the eye. Edge the lighter marks with ink.
    let patch = look.coat == Coat::Calico && dark_fur;
    let ink = if dark_fur { 0xffdc8b } else { 0x392333 };
    if lid.abs() > 0.76 {
        c.move_to(-3., lid);
        c.curve_to(-1.6, -2.1 * lid, 1.6, -2.1 * lid, 3., lid);
        stroke(c, 1.65, ink);
        return;
    }
    if face == Face::Happy || (face == Face::Cheeky && far) {
        c.move_to(-3.1, 1.2);
        c.curve_to(-1.8, -2.85, 1.8, -2.85, 3.1, 1.2);
        if patch {
            color(c, INK, 1.);
            c.set_line_width(3.4);
            c.stroke_preserve().unwrap();
        }
        stroke(c, 2., ink);
        return;
    }
    c.scale(1., 1. - lid.abs());
    let base = if dark_fur { iris } else { 0x2c1921 };
    match face {
        Face::Simple => {
            // A single ring. Keep the edge of a Calico patch out of its center.
            ellipse(c, Pt::default(), 3.55, 3.55);
            if look.coat == Coat::Calico {
                color(c, if patch { INK } else { palette(look.coat).fur }, 1.);
                c.fill_preserve().unwrap();
            }
            if patch {
                color(c, INK, 1.);
                c.set_line_width(3.1);
                c.stroke_preserve().unwrap();
            }
            let ring = if dark_fur || look.coat == Coat::Smoke {
                iris
            } else {
                ink
            };
            stroke(c, 1.85, ring);
        }
        Face::Button => {
            if patch {
                oval(c, Pt(0., 0.6), 2.9, 3.35, INK);
            }
            oval(c, Pt(0., 0.6), 2.1, 2.55, ink);
        }
        Face::Sleepy => {
            // The upper lid hides the top half of the iris.
            c.move_to(-3.45, 0.);
            c.curve_to(-3., 4.8, 3., 4.8, 3.45, 0.);
            c.close_path();
            fill(c, if patch { INK } else { base });
            oval(c, Pt(0., 1.35), 2.55, 1.7, iris);
            oval(c, Pt(0., 0.7), 1.95, 1.65, 0x241921);
            line(c, &[Pt(-3.6, 0.), Pt(3.6, 0.)], 1.6, ink);
        }
        Face::Starry => {
            oval(c, Pt(0., 0.), 4.15, 4.35, base);
            oval(c, Pt(0., 0.48), 3.65, 3.55, iris);
            oval(c, Pt(0., -0.37), 3.55, 3.58, 0x241921);
            c.move_to(0., -3.6);
            c.curve_to(0.7, -1.3, 1., -1., 3.2, -0.35);
            c.curve_to(1., 0.3, 0.7, 0.6, 0., 2.9);
            c.curve_to(-0.7, 0.6, -1., 0.3, -3.2, -0.35);
            c.curve_to(-1., -1., -0.7, -1.3, 0., -3.6);
            fill(c, WHITE);
        }
        _ => {
            oval(c, Pt(0., 0.), 3.65, 3.85, base);
            oval(c, Pt(0., 0.65), 3.1, 2.9, iris);
            oval(c, Pt(0., -0.53), 3.15, 3.02, 0x241921);
            oval(c, Pt(-1.12, -1.47), 1.37, 1.37, WHITE);
            oval(c, Pt(1.48, 0.97), 0.63, 0.63, WHITE);
        }
    }
}

// The cheek sits just below the eye. Local x points toward the ear.
fn cheek(c: &Context, look: Look, at: Pt, width: f64, dark: bool) {
    c.save().unwrap();
    c.translate(at.0, at.1);
    c.scale(width, 1.);
    let light = matches!(look.coat, Coat::Snow | Coat::Calico | Coat::Ginger);
    let pink = if light { 0xe85d72 } else { 0xffafb8 };
    match look.face {
        Face::Simple => {}
        Face::Classic => {
            ellipse(c, Pt::default(), 2.6, 1.28);
            color(c, if dark { 0xffa5af } else { 0xf58286 }, 0.74);
            c.fill().unwrap();
        }
        Face::Button => {
            let freckles = if light { 0x9e4837 } else { 0xffcb9c };
            for p in [Pt(-1.7, 0.), Pt(0.5, 1.25), Pt(1.9, -0.8)] {
                oval(c, p, 0.83, 0.83, freckles);
            }
        }
        Face::Happy => {
            oval(c, Pt(0., -0.75), 3.15, 2.55, pink);
            oval(c, Pt(-0.85, -1.55), 0.85, 0.55, 0xffd4cf);
        }
        Face::Sleepy => {
            let whisker = if light { 0xa86a5f } else { 0xefd2c1 };
            for y in [-0.9, 1.25] {
                c.move_to(-2.8, y);
                c.curve_to(-0.7, y - 0.4, 1.8, y, 3.5, y + 0.8);
                stroke(c, 1.05, whisker);
            }
        }
        Face::Cheeky => {
            for x in [-1.65, 0.65] {
                line(c, &[Pt(x - 0.4, 1.45), Pt(x + 1.4, -0.95)], 1.45, pink);
            }
        }
        Face::Starry => {
            let gold = if light { 0xc46713 } else { 0xffd249 };
            c.move_to(1.45, -2.45);
            for p in [
                Pt(2.1, -0.65),
                Pt(3.8, 0.),
                Pt(2.1, 0.65),
                Pt(1.45, 2.45),
                Pt(0.8, 0.65),
                Pt(-0.9, 0.),
                Pt(0.8, -0.65),
            ] {
                c.line_to(p.0, p.1);
            }
            fill(c, gold);
            oval(c, Pt(-2.4, 1.25), 0.8, 0.8, gold);
        }
    }
    c.restore().unwrap();
}

fn nose(c: &Context, look: Look, x: f64, profile: f64, meow: f64) {
    let dark = matches!(look.coat, Coat::Midnight | Coat::Smoke);
    let pink = if dark { 0xffadad } else { 0x994e4e };
    c.save().unwrap();
    c.translate(x, 5.25);
    if look.face != Face::Classic {
        c.translate(0., -2.45 * meow);
        c.scale(1. - 0.28 * profile, 1.);
    }
    let rose = if dark { 0xff879e } else { 0xad224c };
    match look.face {
        Face::Simple => {}
        Face::Classic => {
            c.move_to(-1.15, 0.25);
            c.line_to(1.15, 0.25);
            c.line_to(0., 1.4);
            c.close_path();
            color(c, pink, 1.);
            c.fill_preserve().unwrap();
            stroke(c, 0.91, pink);
        }
        Face::Button => oval(c, Pt(0., 0.), 1.7, 1.55, 0x4a2731),
        Face::Happy => {
            c.move_to(0., 1.55);
            c.curve_to(-4.1, -0.55, -1.85, -2.85, 0., -1.1);
            c.curve_to(1.85, -2.85, 4.1, -0.55, 0., 1.55);
            fill(c, rose);
        }
        Face::Sleepy => line(c, &[Pt(-1.4, 0.45), Pt(1.4, 0.45)], 1.5, pink),
        Face::Cheeky => {
            c.move_to(-1.9, -0.55);
            c.curve_to(-1.4, -1.85, 1.75, -1.65, 1.55, -0.1);
            c.curve_to(1.25, 1.9, -2.4, 1.15, -1.9, -0.55);
            fill(c, rose);
        }
        Face::Starry => {
            c.move_to(0., -1.75);
            c.line_to(2., 0.);
            c.line_to(0., 1.75);
            c.line_to(-2., 0.);
            c.close_path();
            color(c, HONEY, 1.);
            c.fill_preserve().unwrap();
            stroke(c, 0.7, if dark { 0xffe5a8 } else { 0xa25014 });
        }
    }
    c.restore().unwrap();
}

fn face(c: &Context, look: Look, pal: &Palette, yaw: f64, lid: f64, meow: f64, rim: bool) {
    let Look { coat, face } = look;
    let (dx, dy) = yaw.sin_cos();
    let profile = dx.abs();
    c.save().unwrap();
    if dx > 0. {
        c.scale(-1., 1.);
    }
    c.scale(1. - 0.14 * profile, 1.);
    head_shape(c, profile);
    if rim {
        color(c, pal.rim, 1.);
        c.fill_preserve().unwrap();
        stroke(c, 5.3, pal.rim);
        c.restore().unwrap();
        return;
    }
    fill(c, pal.fur);
    c.save().unwrap();
    head_shape(c, profile);
    c.clip();
    if coat == Coat::Calico {
        oval(c, Pt(-10., -12.), 13., 16., 0xf69a42);
        oval(c, Pt(13., -11.), 10., 17., INK);
    }
    if matches!(coat, Coat::Ginger | Coat::Smoke) {
        for i in -1i32..=1 {
            let x = i as f64 * 5.6 - 9. * profile;
            line(
                c,
                &[Pt(x, -14.), Pt(x, -7. - f64::from(i.abs()) * 2.3)],
                2.4,
                pal.detail,
            );
        }
    }
    if dy > -0.45 && face != Face::Simple {
        for s in [-1., 1.] {
            let x = 11. * s;
            let offset = if s > 0. { profile * 3. } else { 0. };
            c.move_to(x, -17.6 + offset);
            c.line_to(x * 1.2, -10.4 + offset);
            c.line_to(x * 0.59, -12.6 + offset);
            c.close_path();
            let pink = if coat == Coat::Midnight {
                0xdf879a
            } else {
                0xffacac
            };
            color(c, pink, 0.88);
            c.fill_preserve().unwrap();
            stroke(c, 0.85, pink);
        }
    }
    if dy > -0.33 {
        let shift = -11.4 * profile;
        // Keep the profile nose and muzzle visible as long as the near eye.
        // Equivalent quarter turns can land either side of zero in cos().
        let near_visible = dy >= -0.2;
        for side in [-1., 1.] {
            if (side < 0. && dy < 0.47) || (side > 0. && !near_visible) {
                continue;
            }
            // Leave room for the muzzle on profile views and tuck the far
            // cheek inside the silhouette as the head turns.
            let mut offset = 7.35 * (0.15 + 0.85 * dy.max(0.));
            if face != Face::Classic && side > 0. {
                offset = offset.max(6.35);
            }
            let x = shift + side * offset;
            let y = 2.15 + 0.36 * side * profile;
            let w = 1. - profile * (0.22 - side * 0.18);
            let dark = coat == Coat::Midnight || (coat == Coat::Calico && x > 4.);
            c.save().unwrap();
            c.translate(x, y);
            c.scale(w, 1.);
            eye(c, look, side < 0., lid, pal.eye, dark);
            c.restore().unwrap();
            let mut cheek_x = x + 2.9 * side;
            if face != Face::Classic {
                cheek_x = cheek_x.max(-13.);
            }
            cheek(c, look, Pt(cheek_x, y + 4.8), side * w, dark);
        }
        if face == Face::Button && near_visible {
            oval(c, Pt(shift, 7.05), 5.2 - 1.8 * profile, 3.8, 0xffe2c4);
        }
        if meow > 0.02 && face != Face::Simple {
            oval(c, Pt(shift, 9.), 3.6, 4.4 * meow, 0x701f37);
            oval(c, Pt(shift, 9. + 2.0 * meow), 2.6, 1.9 * meow, 0xff8e96);
        } else if profile < 0.9 && face != Face::Simple {
            let mouth = if coat == Coat::Midnight && face != Face::Button {
                0xffd2bb
            } else {
                0x5c3432
            };
            let awake = smooth(1. + lid);
            if face == Face::Happy && awake > 0. {
                c.move_to(shift - 3.6, 7.1);
                c.curve_to(
                    shift - 3.4,
                    7.1 + 6.7 * awake,
                    shift + 3.4,
                    7.1 + 6.7 * awake,
                    shift + 3.6,
                    7.1,
                );
                c.close_path();
                color(c, 0x701f37, 1.);
                c.fill_preserve().unwrap();
                stroke(c, 1., mouth);
                oval(
                    c,
                    Pt(shift, 7.1 + 3.45 * awake),
                    2.4,
                    1.45 * awake,
                    0xff8698,
                );
            } else if face == Face::Sleepy {
                c.move_to(shift - 2.45, 8.);
                c.curve_to(shift - 1.4, 8.95, shift + 1.4, 8.95, shift + 2.45, 8.);
                stroke(c, 1.1, mouth);
            } else if face == Face::Starry && awake > 0. {
                oval(c, Pt(shift, 9.1), 1.45, 1.6 * awake, mouth);
            } else {
                if face == Face::Cheeky && awake > 0. {
                    oval(
                        c,
                        Pt(shift + 0.7, 8. + 1.5 * awake),
                        2.25,
                        3.05 * awake,
                        0x932d49,
                    );
                    oval(
                        c,
                        Pt(shift + 0.7, 8. + 1.5 * awake),
                        1.85,
                        2.6 * awake,
                        0xff899e,
                    );
                }
                c.move_to(shift - 2.8, 7.5);
                c.curve_to(shift - 2.4, 9., shift - 0.6, 8.9, shift, 7.4);
                c.curve_to(shift + 0.6, 8.9, shift + 2.4, 9., shift + 2.8, 7.5);
                stroke(c, 1.05, mouth);
            }
        }
        if (profile < 0.9 && meow <= 0.02) || (face != Face::Classic && near_visible) {
            nose(c, look, shift, profile, meow);
        }
    }
    c.restore().unwrap();
    c.move_to(4., 14.5);
    c.curve_to(12., 13.2, 17.3, 8., 17.2, 1.);
    stroke(
        c,
        0.8,
        if coat == Coat::Midnight {
            pal.detail
        } else {
            pal.shade
        },
    );
    c.restore().unwrap();
}
pub fn portrait(c: &Context, at: Pt, diameter: f64, look: Look) {
    c.save().unwrap();
    c.translate(at.0, at.1 + diameter * 0.09);
    c.scale(diameter / 44., diameter / 44.);
    c.set_line_join(LineJoin::Round);
    c.set_line_cap(LineCap::Round);
    for rim in [true, false] {
        face(c, look, &palette(look.coat), 0., 0., 0., rim);
    }
    c.restore().unwrap();
}

fn heart(c: &Context, at: Pt, size: f64) {
    // A shake starts a new heart at zero scale, which Cairo cannot invert.
    if size < 0.02 {
        return;
    }
    c.save().unwrap();
    c.translate(at.0, at.1);
    c.scale(size, size);
    c.move_to(0., 4.);
    c.curve_to(-11., -3., -3., -9., 0., -4.);
    c.curve_to(3., -9., 11., -3., 0., 4.);
    color(c, HONEY, 1.);
    c.fill_preserve().unwrap();
    stroke(c, 1.25, WHITE);
    c.restore().unwrap();
}
pub fn yarn(c: &Context, p: Pt, r: f64, angle: f64) {
    c.save().unwrap();
    c.translate(p.0, p.1);
    c.scale(r / 11., r / 11.);
    c.set_line_cap(LineCap::Round);
    c.move_to(0., 9.);
    c.curve_to(14., 18., 16., 4., 25., 10.);
    stroke(c, 1.45, 0xd89326);
    c.rotate(angle);
    oval(c, Pt(0., 0.), 12., 12., WHITE);
    oval(c, Pt(0., 0.), 11., 11., 0xe4a127);
    c.arc(0., 0., 10.7, 0., TAU);
    c.clip();
    for i in -3..=3 {
        let dx = i as f64 * 3.1;
        c.move_to(dx - 7., -11.);
        c.curve_to(dx - 4., -5., dx + 5., 3., dx + 7., 11.);
        stroke(c, 1.1, 0xffdb70);
    }
    c.move_to(-12., -11.);
    c.line_to(10., -11.);
    c.curve_to(-5., -7., -6., 4., -12., 5.);
    fill(c, 0xe4a127);
    for i in 0..3 {
        let a = i as f64 * 3.;
        c.move_to(-11., 2. - a);
        c.curve_to(-6., -4. - a, -2., -8. - a, 8., -11. - a);
        stroke(c, 1.15, 0xffda75);
    }
    c.restore().unwrap();
}
fn bubble(c: &Context, at: Pt, text: &str, scale: f64) {
    if scale < 0.02 {
        return;
    }
    c.save().unwrap();
    c.translate(at.0, at.1);
    c.scale(scale, scale);
    oval(c, Pt(-5., 12.), 2., 2., WHITE);
    oval(c, Pt(-2., 9.), 2.7, 2.7, WHITE);
    ellipse(c, Pt(0., 0.), 22., 8.6);
    color(c, WHITE, 1.);
    c.fill_preserve().unwrap();
    stroke(c, 1.25, INK);
    c.select_font_face("Sans", cairo::FontSlant::Normal, cairo::FontWeight::Bold);
    c.set_font_size(9.3);
    let e = c.text_extents(text).unwrap();
    c.move_to(
        -e.width() / 2. - e.x_bearing(),
        -e.height() / 2. - e.y_bearing(),
    );
    c.show_text(text).unwrap();
    c.restore().unwrap();
}

/// The live click point and Kotya's independent facing target, in canvas pixels.
#[derive(Clone, Copy)]
pub struct Cursor {
    pub point: Pt,
    pub aim: Pt,
}

const SIDE_MARGIN: f64 = 0.42;
const RIPPLE_RADIUS: f64 = 17.;

pub fn max_cursor_size(bounds: Pt, settings: &Settings) -> f64 {
    // Leave a route around the pointer on both axes, even at the widest gap.
    let radius = settings.marker_radius();
    let width = (bounds.0 * 0.5 - radius) / (SIDE_MARGIN + settings.reach_ratio());
    let height = (bounds.1 * 0.5 - radius) / (0.46 + settings.reach_ratio());
    width.min(height)
}

pub fn max_demo_size(room: f64, settings: &Settings) -> f64 {
    // Reserve the full ring including its white outline before a tap starts.
    (room - settings.marker_radius()) / (settings.reach_ratio() + (RIPPLE_RADIUS + 1.6) / 80.)
}

pub fn demo_point(at: Pt, yaw: f64, size: f64, settings: &Settings) -> Pt {
    let forward = Pt(yaw.sin(), yaw.cos());
    at + forward * settings.cursor_distance(size, forward)
}

/// The tracking point follows the mouse. Keep the body outside the click
/// area even if the pointer cuts back across the cat or hugs a screen edge.
/// Placement depends on the resting stance, never on the active paw.
pub fn cursor_center(
    anchor: Pt,
    pointer: Pt,
    bounds: Pt,
    size: f64,
    settings: &Settings,
    approach: Pt,
    was_left: &Cell<bool>,
) -> Pt {
    let reach = settings.cursor_distance(size, approach);
    let margin = size * SIDE_MARGIN;
    let top = size * 0.45;
    let right = bounds.0 - margin;
    let bottom = bounds.1 - size * 0.46;
    let preferred = anchor - approach * reach;
    let mut center = Pt(
        preferred.0.clamp(margin, right),
        preferred.1.clamp(top, bottom),
    );
    let away = preferred - pointer;
    let distance = (center - pointer).norm();
    let desired = away.norm();
    let radius = desired.max(reach);
    if distance < reach - 1e-6 || distance > radius + 1e-6 {
        // Clamping against a screen edge can either cover the pointer or
        // leave it out of reach. Slide along the edge to preserve the gap.
        let mut best = f64::INFINITY;
        let mut offer = |p: Pt| {
            if (margin..=right).contains(&p.0) && (top..=bottom).contains(&p.1) {
                let score = (p - preferred).norm();
                let same_side = (p.0 < pointer.0) == was_left.get();
                let switching = (center.0 < pointer.0) != was_left.get();
                if score < best - 1. || ((score - best).abs() <= 1. && same_side && switching) {
                    best = score;
                    center = p;
                }
            }
        };
        if desired > 1e-6 {
            offer(pointer + away * (radius / desired));
        } else {
            offer(pointer - Pt(0., radius));
        }
        for sign in [-1., 1.] {
            for y in [top, bottom] {
                let dx2 = radius.powi(2) - (y - pointer.1).powi(2);
                if dx2 >= 0. {
                    offer(Pt(pointer.0 + sign * dx2.sqrt(), y));
                }
            }
            for x in [margin, right] {
                let dy2 = radius.powi(2) - (x - pointer.0).powi(2);
                if dy2 >= 0. {
                    offer(Pt(x, pointer.1 + sign * dy2.sqrt()));
                }
            }
        }
    }
    was_left.set(center.0 < pointer.0);
    center
}

/// The playground and both desktop tiles share the same tracking geometry.
pub fn tracked_cat(
    track: &Track,
    anchor: Pt,
    bounds: Pt,
    size: f64,
    settings: &Settings,
    pose: &mut Pose,
) -> (Pt, Cursor) {
    let origin = track.position - anchor;
    let at = cursor_center(
        anchor,
        track.destination() - origin,
        bounds,
        size,
        settings,
        track.approach(),
        &track.left_of_pointer,
    );
    let at = track.settle(at + origin, size, settings, pose) - origin;
    let cursor = Cursor {
        point: track.input.point - origin,
        aim: track.foot_target() - origin,
    };
    (at, cursor)
}

#[derive(Clone, Copy)]
struct Tap {
    legs: &'static [usize],
    lift: f64,
    press: f64,
    release: f64,
}
impl Tap {
    fn new(pose: Pose) -> Option<Self> {
        let legs: &[usize] = match pose.action {
            Left => &[2],
            Right => &[3],
            Both => &[2, 3],
            _ => return None,
        };
        let t = pose.phase;
        let peak = 0.145;
        let strike = smooth((t - peak) / (PAW_CONTACT - peak));
        let release = smooth((t - PAW_HOLD) / (1. - PAW_HOLD));
        Some(Self {
            legs,
            lift: smooth(t / peak) * (1. - strike),
            press: strike * (1. - release),
            release,
        })
    }
    fn foot(self, rest: Pt, forward: Pt, outward: Pt, distance: f64) -> Pt {
        // Meet the near edge of the dot with the toes. Never lengthen the
        // stroke to chase a distant pointer, even at a wide custom gap.
        let mut landing = if self.legs.len() == 2 {
            // Land on opposite sides of the same dot so both paws stay visible.
            forward * (distance - 5.).clamp(0., 40.5) + outward * 6.5
        } else {
            forward * (distance - 7.).clamp(0., 38.5) + outward * 2.6
        };
        // A profile view projects the dot higher than the paws. Keep the
        // wrist below the cheek and bound its travel from the resting stance.
        landing.1 = landing.1.max(rest.1 - 11.);
        let lift = self.lift * 6. + 3.3 * (PI * self.release).sin();
        rest + (landing - rest).limit(15.) * self.press + outward * (0.8 * self.lift) - Pt(0., lift)
    }
}

fn dot(c: &Context, p: Pt, radius: f64) {
    for (r, col) in [(1., 0xffffff), (0.77, 0x171520), (0.51, 0xffca41)] {
        oval(c, p, radius * r, radius * r, col);
    }
}

pub fn draw_cat(
    c: &Context,
    at: Pt,
    size: f64,
    look: Look,
    pose: Pose,
    bones: bool,
    cursor: Option<Cursor>,
) {
    let coat = look.coat;
    let (a, t) = pose.body();
    let scale = size / 80.;
    let tap = Tap::new(pose);
    let tapping = tap.map_or(&[][..], |tap| tap.legs);
    let pointer = cursor.map_or_else(
        || demo_point(at, pose.yaw, size, &Settings::default()),
        |cur| cur.point,
    );
    let target = (cursor.map_or(pointer, |cur| cur.aim) - at) * (1. / scale);
    let click = (pointer - at) * (1. / scale);
    // In profile the toes lie below the chest. Align the ground plane to
    // the marker before posing the cat, independently of clicks and gait.
    let profile = if cursor.is_some() && matches!(a, Idle | Sit | Run | Walk | Yarn) {
        smooth(1. - pose.yaw.cos().abs() / 0.62)
    } else if cursor.is_some() {
        smooth(1. - target.1.abs() / (target.norm() * 0.62).max(1.))
    } else {
        0.
    };
    let toe_line = Pt(0., (profile * 12.).min((at.1 / scale - 36.).max(0.)));
    let at = at - toe_line * scale;
    let press = tap.map_or(0., |p| p.press);
    let lift = tap.map_or(0., |p| p.lift);
    let phase = TAU * t;
    let arc = (PI * t).sin().max(0.);
    let breath = phase.sin();
    let fall = if a == Tumble {
        smooth((t - 0.32) / 0.2) * (1. - smooth((t - 0.78) / 0.22))
    } else {
        0.
    };
    let curl = match a {
        Nap => 1.,
        Lie => smooth(t),
        Wake => 1. - smooth(t * 1.75),
        Roll => smooth(arc * 2.5),
        _ => 0.,
    };
    let sit = match a {
        Sit | Loading => 1.,
        Lie => 1. - curl,
        _ => 0.,
    };
    let stretch = match a {
        Stretch => smooth(arc * 1.45),
        Wake => smooth(((t - 0.35) * PI / 0.65).sin()),
        _ => 0.,
    };
    let gait = matches!(a, Walk | Run | Yarn);
    let run = a == Run;
    let pouncing = a == Pounce;
    let flight = if pouncing {
        ((t - TAKEOFF) / (TOUCHDOWN - TAKEOFF)).clamp(0., 1.)
    } else {
        0.
    };
    // A ballistic arc lifts the whole skeleton above its ground shadow.
    // Keep room for the ears when the chase runs along the top of a screen.
    let air = 4. * flight * (1. - flight);
    let elevation = air * (at.1 / scale - 39.).clamp(0., 42.);
    let crouch = if pouncing {
        smooth(t / 0.1) * (1. - smooth((t - 0.1) / 0.11))
    } else {
        0.
    };
    let landing = if pouncing {
        smooth((t - TOUCHDOWN + 0.09) / 0.13) * (1. - smooth((t - TOUCHDOWN - 0.04) / 0.22))
    } else {
        0.
    };
    let catch = if pouncing {
        smooth((t - TOUCHDOWN + 0.21) / 0.21) * (1. - smooth((t - TOUCHDOWN - 0.08) / 0.18))
    } else {
        0.
    };
    let bob = if run {
        4. * (phase * 2.).cos()
    } else if pouncing {
        6. * crouch + 6.5 * landing
    } else if gait {
        1.5 * (2. * phase).cos()
    } else {
        breath * 0.6
    };
    let yaw = if cursor.is_some() && a == Stretch && target.0 < 0. {
        // Stretch into free space instead of covering a left-edge pointer.
        pose.yaw.abs()
    } else {
        pose.yaw
    } + match a {
        Purr => TAU * smooth(t),
        Tumble => TAU * 1.55 * smooth(t * 2.3),
        _ => 0.,
    };
    let (dx, dy) = yaw.sin_cos();
    let forward = Pt(dx, dy);
    let across = Pt(dy, -dx);
    let project = |l: f64, w: f64, h: f64| {
        Pt(
            dx * l + dy * w,
            25. + 0.34 * (dy * l - dx * w) - h - elevation,
        )
    };
    let length = 15. + stretch * 6. - curl * 4. - sit * 5. + 5. * air - 2. * crouch;
    let pitch = air * (1. - 2. * flight) * 11.;
    let hip = project(
        -length,
        0.,
        19. - bob - 5. * sit - 5. * curl + 5. * stretch - pitch,
    );
    let chest = project(
        length,
        0.,
        19. - bob + 5. * sit - 6. * curl - 10. * stretch + pitch,
    );
    let head = project(
        length + 5. - sit * 7.,
        0.,
        31. - bob + 6. * sit - 18. * curl - 13. * stretch + pitch - 2. * landing
            + arc * f64::from(a == Meow) * 6.,
    );
    // A three-quarter rear view projects the far ear beyond the toes.
    // Tuck the chin to keep the click point clear of the ear.
    let tuck = if cursor.is_some() {
        smooth((-dy - 0.28) / 0.33) * smooth((dx.abs() - 0.16) / 0.29)
    } else {
        0.
    };
    let head = head - forward * (6. * tuck);
    let tail0 = hip + Pt(0., -4.);
    let down = (sit + curl + fall).min(1.);
    let swing = (phase + 0.8).sin();
    let trail = if run {
        1.
    } else if pouncing {
        1. - smooth((t - 0.44) / 0.5)
    } else {
        0.
    };
    let tail_end = tail0
        + Pt(
            -dx * (12. + 17. * trail + 8. * air) + dy * (9. + swing * 7.),
            -39. + swing * 4. + 16. * trail + 12. * air,
        );
    let mut end = tail_end
        .mix(hip + Pt(32., 11.), down)
        .mix(chest + Pt(-10., 11.), curl);
    if cursor.is_some() {
        end.1 = end.1.max(5. - at.1 / scale);
    }
    let control = tail0 + Pt(-dx * 15. + dy * 16., -21. + 20. * air);
    let middle = control
        .mix(hip + Pt(20., 16.), down)
        .mix(hip + Pt(17., 20.), curl);
    let mut legs = [[Pt::default(); 3]; 4];
    for (i, leg) in legs.iter_mut().enumerate() {
        let front = i >= 2;
        let side = if i % 2 == 0 { -1. } else { 1. };
        let k = if front { 1. } else { -1. };
        let base = k * length;
        let cycle = phase
            + if run {
                if front { 0. } else { PI }
            } else if side * k > 0. {
                PI
            } else {
                0.
            }
            + if run { side * 0.42 } else { 0. };
        let stride = if gait {
            cycle.sin() * if run { 12. } else { 7. }
        } else {
            0.
        };
        let step_height = if gait {
            cycle.cos().max(0.) * if run { 10. } else { 6. }
        } else {
            0.
        };
        let shoulder = if front { chest } else { hip } + Pt(dy * side * 6., -dx * side * 2.);
        let mut foot = project(
            base + stride
                + if front {
                    3. + stretch * 13.
                } else {
                    2. - 4. * stretch
                },
            side * 7.,
            step_height + 3.,
        );
        foot = foot.mix(if front { chest } else { hip }, curl);
        if front && matches!(a, Idle | Sit) {
            foot.0 += dx * profile * (5. + 3. * sit);
        }
        if front && a == Yarn {
            foot = foot.mix(project(33., side * 9., 8.), 0.85);
        }
        if pouncing {
            // Hind legs push off, then tuck under the hips. Both forepaws
            // reach ahead and plant together before the shoulders settle.
            if front {
                let reach = project(length + 21., side * 9., 12. - 6. * dy.max(0.));
                foot = foot.mix(reach, air);
                let contact =
                    toe_line + forward * (target.norm() - 5.).clamp(0., 39.) + across * (side * 6.)
                        - Pt(0., elevation);
                foot = foot + (contact - foot).limit(14.) * catch;
            } else {
                foot = foot.mix(
                    project(
                        -length - 24. + 31. * smooth((flight - 0.31) / 0.64),
                        side * 8.,
                        5. + 12. * flight,
                    ),
                    air,
                );
            }
        }
        if let Some(tap) = tap.filter(|p| p.legs.contains(&i)) {
            // Let the wrist follow small corrections without swivelling the body.
            let angle = click.0.atan2(click.1) - yaw;
            let turn = angle.sin().atan2(angle.cos()).clamp(-0.25, 0.25);
            let direction = forward * turn.cos() + across * turn.sin();
            let outward = across * side;
            let rest = if cursor.is_some() && dy < -0.25 {
                // From behind, the wrist is hidden by the head. Show only
                // the short stroke that emerges past the silhouette.
                forward * 26. + outward * 5.
            } else {
                foot - toe_line
            };
            foot = tap.foot(rest, direction, outward, click.norm()) + toe_line;
        }
        let mut knee = shoulder.mix(foot, 0.58) + Pt(-dx * k * 3.5, if front { 1. } else { -2. });
        if tapping.contains(&i) {
            knee = knee + across * side * (1.1 * lift + 2.2 * press);
        }
        *leg = [shoulder, knee, foot];
    }
    let pal = palette(coat);
    let seam = if coat == Coat::Midnight {
        pal.detail
    } else {
        pal.shade
    };
    c.save().unwrap();
    c.translate(at.0, at.1);
    c.scale(scale, scale);
    c.set_line_cap(LineCap::Round);
    c.set_line_join(LineJoin::Round);
    for i in 0..6 {
        let v = i as f64;
        ellipse(
            c,
            Pt(0., 27.),
            (28. - v * 2.) * (1. - curl * 0.2 - air * 0.35 + landing * 0.12),
            (8. - v * 0.8) * (1. - 0.32 * air),
        );
        color(c, 0x382b28, 0.032 * (1. - air * 0.45));
        c.fill().unwrap();
    }
    c.save().unwrap();
    if a == Roll {
        c.rotate(TAU * smooth(t) * if pose.reverse { -1. } else { 1. });
    }
    if a == Tumble {
        c.translate(0., -15. * (t.min(0.5) * TAU).sin());
        c.rotate(fall * 1.72);
    }
    if a == Purr {
        c.translate((phase * 16.).sin() * 0.9, 0.);
    }
    for rim in [true, false] {
        let edge = if rim { 5.3 } else { 0. };
        let fur = if rim { pal.rim } else { pal.fur };
        let tail = || {
            let mut prev = tail0;
            for i in 1..=20 {
                let f = i as f64 / 20.;
                let p = tail0.mix(middle, f).mix(middle.mix(end, f), f);
                let col = if !rim
                    && ((coat == Coat::Ginger && i % 6 < 3) || (coat == Coat::Calico && i > 7))
                {
                    pal.detail
                } else {
                    fur
                };
                line(c, &[prev, p], (8. - 4.4 * f) + edge, col);
                prev = p;
            }
        };
        let draw_head = || {
            c.save().unwrap();
            c.translate(head.0, head.1);
            let tilt = if a == Meow {
                0.14 * arc
            } else {
                -dx * pitch * 0.032
            };
            c.rotate(0.23 * curl + dx * bob * 0.018 + tilt);
            let head_yaw = yaw * (1. - curl) - 0.18 * curl;
            let lid = match pose.action {
                Idle | Sit => smooth((t - 0.69) / 0.03) * smooth((0.77 - t) / 0.04),
                Left | Right | Both => {
                    smooth((pose.phase - 0.21) / 0.10) * smooth((PAW_HOLD - pose.phase) / 0.095)
                }
                Purr => 1.,
                Pounce => landing + 0.28 * crouch,
                _ if curl > 0. => -smooth(curl * 1.55),
                _ => smooth(stretch * 1.5),
            };
            face(
                c,
                look,
                &pal,
                head_yaw,
                lid,
                if a == Meow { smooth(arc * 1.6) } else { 0. },
                rim,
            );
            c.restore().unwrap();
        };
        let foreleg = |i: usize| {
            let [shoulder, elbow, foot] = legs[i];
            let arm = |width, col| {
                c.move_to(shoulder.0, shoulder.1);
                c.curve_to(elbow.0, elbow.1, elbow.0, elbow.1, foot.0, foot.1);
                stroke(c, width, col);
            };
            if !rim {
                arm(10.3 + 2. * (press + lift), seam);
            }
            arm(10.3 + edge, fur);
            // The paw flattens a little at contact. A short curved seam
            // separates the knuckles from the wrist on solid coats.
            if !rim && press > 0. {
                c.save().unwrap();
                c.translate(foot.0, foot.1);
                c.rotate(-yaw);
                c.move_to(-5.8, 0.);
                c.curve_to(-5.8, -6.6, 5.8, -6.6, 5.8, 0.);
                stroke(c, 3. * press, pal.detail);
                c.restore().unwrap();
            }
            oval(
                c,
                foot,
                5.8 + 1.25 * press + edge / 2.,
                5.2 + edge / 2.,
                fur,
            );
        };
        if dy < -0.25 {
            for &i in tapping {
                foreleg(i);
            }
        }
        if dy >= 0. || down > 0. {
            tail();
        }
        if dy < -0.25 && curl < 0.1 {
            draw_head();
        }
        for near in [false, true] {
            if near {
                line(c, &[hip, chest], 25. + edge, fur);
                oval(c, hip, 14.5 + edge / 2., 14.2 + edge / 2., fur);
                oval(c, chest, 13.5 + edge / 2., 13.5 + edge / 2., fur);
                if !rim && coat == Coat::Calico {
                    oval(c, hip + Pt(-2., -3.), 9., 8., 0x302731);
                    oval(c, chest + Pt(1., -4.), 6., 6., 0xee9140);
                }
                if !rim && matches!(coat, Coat::Ginger | Coat::Smoke) {
                    for f in [0.25, 0.46, 0.67] {
                        let p = hip.mix(chest, f);
                        line(c, &[p + Pt(0., -10.), p + Pt(1., -4.)], 2.9, pal.detail);
                    }
                }
            }
            for (i, leg) in legs.iter().enumerate() {
                if tapping.contains(&i) {
                    continue;
                }
                if (i % 2 == usize::from(dx < 0.)) != near {
                    continue;
                }
                let col = if near || rim { fur } else { pal.shade };
                line(c, leg, 10.3 + edge, col);
                oval(c, leg[2], 5.8 + edge / 2., 5.2 + edge / 2., col);
            }
        }
        // The foreleg runs behind the cheek. Only the paw can come forward.
        if dy >= -0.25 {
            for &i in tapping {
                foreleg(i);
            }
        }
        if dy >= -0.25 || curl >= 0.1 {
            draw_head();
        }
        if dy < 0. && down == 0. {
            tail();
        }
        if !rim && dy >= -0.25 {
            for &i in tapping {
                let foot = legs[i][2];
                for d in [-1., 1.] {
                    let toe = foot + across * (d * 2.9) + forward * 4.1;
                    line(c, &[toe, toe - forward * 1.8], 0.96, pal.detail);
                }
            }
        }
    }
    if pouncing && t >= TOUCHDOWN {
        let progress = (t - TOUCHDOWN) / (1. - TOUCHDOWN);
        let spark = (PI * progress).sin();
        for angle in [0.1_f64, 0.9, PI - 0.9, PI - 0.1] {
            let ray = Pt(angle.cos(), angle.sin());
            let start = target + toe_line + ray * (10. + 5. * progress);
            let end = start + ray * (6. * spark);
            line(c, &[start, end], 3.4 * spark, WHITE);
            line(c, &[start, end], 1.9 * spark, HONEY);
        }
    }
    if tap.is_some() && (PAW_CONTACT..PAW_HOLD).contains(&pose.phase) {
        let f = (pose.phase - PAW_CONTACT) / (PAW_HOLD - PAW_CONTACT);
        let ripple_scale = if cursor.is_some() {
            scale.max(0.75) / scale
        } else {
            1.
        };
        let radius = (RIPPLE_RADIUS - (RIPPLE_RADIUS - 4.) * (1. - f).powi(2)) * ripple_scale;
        let fade = 1. - smooth((f - 0.28) / 0.72);
        for (width, col) in [(3.2, WHITE), (1.65, 0xffa50d)] {
            c.arc(click.0, click.1 + toe_line.1, radius, 0., TAU);
            color(c, col, fade);
            c.set_line_width(width * ripple_scale);
            c.stroke().unwrap();
        }
    }
    if a == Yarn {
        yarn(c, project(38., 0., 8.), 10.5, phase);
    }
    if bones {
        joints(c, &[hip, chest, head], 0xf2c554);
        for (i, leg) in legs.iter().enumerate() {
            joints(c, leg, if i % 2 == 0 { 0xff668c } else { 0x4cd8ff });
        }
        joints(
            c,
            &[head + Pt(-10., -20.), head, head + Pt(10., -19.)],
            0x43cf9a,
        );
        let tail: Vec<_> = (0..=12)
            .map(|i| {
                let t = i as f64 / 12.;
                tail0.mix(middle, t).mix(middle.mix(end, t), t)
            })
            .collect();
        joints(c, &tail, 0xae8bff);
    }
    c.restore().unwrap();
    match a {
        Meow => bubble(c, head + Pt(1., -41.), "MEOW!", smooth(arc * 1.6)),
        Nap => bubble(c, Pt(9., -24. + 2. * breath), "Z z z", 0.75),
        Purr => {
            for i in 0..3 {
                let f = (t * 1.5 + i as f64 / 3.).fract();
                heart(
                    c,
                    Pt((i as f64 - 1.) * 14., -25. - f * 28.),
                    (f * PI).sin() * 0.86,
                );
            }
        }
        Loading => {
            for i in 0..8 {
                let b = TAU * (i as f64 / 8. + t);
                oval(
                    c,
                    Pt(11. * b.cos(), -45. + 4. * b.sin()),
                    1.1 + i as f64 * 0.16,
                    1.1 + i as f64 * 0.16,
                    HONEY,
                );
            }
        }
        Tumble if fall > 0.2 => {
            for i in 0..3 {
                let b = phase * 2. + i as f64 * TAU / 3.;
                let p = Pt(11. + b.cos() * 15., -34. + b.sin() * 4.);
                for j in 0..2 {
                    let d = if j == 0 { Pt(0., 3.) } else { Pt(3., 0.) };
                    line(c, &[p - d, p + d], 2., HONEY);
                }
            }
        }
        _ => {}
    }
    c.restore().unwrap();
    if cursor.is_none() && tap.is_some() {
        dot(c, pointer, (3.6 * scale).min(DOT_RADIUS));
    }
}

pub fn image(w: i32, h: i32, draw: impl FnOnce(&Context)) -> ImageSurface {
    let surface = ImageSurface::create(Format::ARgb32, w, h).expect("valid image size");
    let c = Context::new(&surface).unwrap();
    draw(&c);
    surface
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::{Action, CursorStyle, Movement, Sample, Track, direction};

    #[test]
    fn short_runs_and_pounces_stop_on_the_approach_side_and_stay_there() {
        let aim = Pt(960., 800.);
        for i in 0..8 {
            let (dx, dy) = direction(i).sin_cos();
            let forward = Pt(dx, dy);
            for movement in [Movement::Pull, Movement::Chase] {
                let s = Settings {
                    movement,
                    ..Settings::default()
                };
                let reach = s.cursor_distance(s.size, forward);
                let center = |tr: &Track| {
                    cursor_center(
                        tr.position,
                        tr.destination(),
                        Pt(1920., 1600.),
                        s.size,
                        &s,
                        tr.approach(),
                        &tr.left_of_pointer,
                    )
                };
                for distance in [150., 600.] {
                    let mut tr = Track::default();
                    let sample = |point, buttons| Sample {
                        point,
                        buttons,
                        ..Default::default()
                    };
                    tr.feed(sample(aim - forward * distance, 0), 0., s.sleep_after);
                    tr.feed(sample(aim, 0), 0., s.sleep_after);
                    let mut pounced = false;
                    for n in 1..=120 {
                        let pose = tr.advance(n as f64 / 60., &s);
                        pounced |= pose.action == Pounce;
                        let remaining = (tr.position - aim).norm();
                        if remaining < reach {
                            let expected = aim - forward * (reach + remaining);
                            assert!(
                                (center(&tr) - expected).norm() < 1e-6,
                                "{movement:?} {i} {n}"
                            );
                        }
                    }
                    assert_eq!(pounced, movement == Movement::Chase && distance == 600.);
                    let landing = aim - forward * reach;
                    for (time, buttons) in [(2.1, 4), (2.4, 0), (4., 0), (20., 0)] {
                        tr.feed(sample(aim + Pt(3., -4.), buttons), time, s.sleep_after);
                        tr.advance(time, &s);
                        assert!((center(&tr) - landing).norm() < 1e-6);
                    }
                }
            }
        }
    }

    #[test]
    fn passing_through_the_cat_turns_smoothly_even_on_the_first_idle_frame() {
        use crate::motion::{Movement, Sample};
        for movement in [Movement::Pull, Movement::Chase] {
            for speed in [10., 50., 100.] {
                let s = Settings {
                    movement,
                    pull_turn_speed: speed,
                    chase_turn_speed: speed,
                    ..Default::default()
                };
                for hz in [30, 60, 120] {
                    for distance in [48., 64., 120.] {
                        let mut track = Track::default();
                        let mut prev = None;
                        for frame in 0..=hz * 2 {
                            let now = f64::from(frame) / f64::from(hz);
                            let point = Pt(600., if frame == 0 { 440. } else { 440. - distance });
                            track.feed(
                                Sample {
                                    point,
                                    ..Default::default()
                                },
                                now,
                                s.sleep_after,
                            );
                            let mut pose = track.advance(now, &s);
                            // Reposition the desktop tile on every frame.
                            let origin = track.position - Pt(110., 110.);
                            let (local, cursor) = tracked_cat(
                                &track,
                                Pt(110., 110.),
                                Pt(220., 220.),
                                s.size,
                                &s,
                                &mut pose,
                            );
                            let center = local + origin;
                            assert!((cursor.point + origin - point).norm() < 1e-6);
                            if let Some((at, yaw)) = prev {
                                let change: f64 = pose.yaw - yaw;
                                let rate = change.sin().atan2(change.cos()).abs() * f64::from(hz);
                                assert!(
                                    rate < if speed == 10. { 5. } else { 16. },
                                    "{movement:?} {frame} {rate}"
                                );
                                if distance == 48. {
                                    assert!((center - at).norm() * f64::from(hz) < 1250.);
                                }
                            }
                            if frame == hz * 2 {
                                let aim = point - center;
                                assert!(
                                    (aim.norm() - s.cursor_distance(s.size, track.approach()))
                                        .abs()
                                        < 1e-4
                                );
                                assert!(
                                    (aim * (1. / aim.norm()) - Pt(pose.yaw.sin(), pose.yaw.cos()))
                                        .norm()
                                        < 1e-6
                                );
                            }
                            prev = Some((center, pose.yaw));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_subpixel_trail_keeps_the_same_side_as_the_cat_catches_up() {
        let bounds = Pt(1200., 800.);
        for pointer in [Pt(502., 420.), Pt(502., 12.)] {
            let side = Cell::default();
            let center = |lag: f64| {
                cursor_center(
                    pointer + Pt(-lag, 40. * lag),
                    pointer,
                    bounds,
                    56.,
                    &Settings::default(),
                    Pt(0., 1.),
                    &side,
                )
            };
            let (before, after) = (center(0.55), center(0.45));
            assert!((before - after).norm() < 8., "{before:?} -> {after:?}");
            assert!((center(0.001) - center(0.)).norm() < 3.);
        }
    }

    #[test]
    fn horizontal_approach_stays_on_its_side_at_the_top_edge() {
        let pointer = Pt(620., 12.);
        for side in [-1., 1.] {
            let was_left = Cell::default();
            for distance in [48., 34., 28., 0.5, 0., -0.5] {
                let anchor = pointer + Pt(side * distance, 0.);
                let pos = cursor_center(
                    anchor,
                    pointer,
                    Pt(1200., 800.),
                    56.,
                    &Settings::default(),
                    Pt(0., 1.),
                    &was_left,
                );
                assert!((pos.0 - pointer.0) * side > 0., "{side} {distance} {pos:?}");
            }
        }
    }

    #[test]
    fn stretching_leaves_the_pointer_clear_at_both_edges() {
        for point in [Pt(0., 43.4), Pt(299., 43.4)] {
            let at = cursor_center(
                point,
                point,
                Pt(300., 160.),
                56.,
                &Settings::default(),
                Pt(0., 1.),
                &Cell::default(),
            );
            let mut area = image(6, 6, |c| {
                c.translate(3. - point.0, 3. - point.1);
                draw_cat(
                    c,
                    at,
                    56.,
                    Look::default(),
                    Pose::new(Stretch, 0.5, -1.1),
                    false,
                    Some(Cursor { point, aim: point }),
                );
            });
            assert!(area.data().unwrap().iter().all(|&v| v < 128), "{point:?}");
        }
    }

    #[test]
    fn ears_and_paws_leave_each_cursor_style_clear_at_rest() {
        let at = Pt(120., 120.);
        for size in [28., 56., 112.] {
            for cursor_style in CursorStyle::ALL {
                let s = Settings {
                    cursor_style,
                    size,
                    ..Settings::default()
                };
                for degrees in (0..360).step_by(15) {
                    let yaw = f64::from(degrees).to_radians();
                    let point = demo_point(at, yaw, size, &s);
                    let pose = Pose::new(Idle, 0.3, yaw);
                    let mut cat = image(48, 48, |c| {
                        c.translate(24. - point.0, 24. - point.1);
                        draw_cat(
                            c,
                            at,
                            size,
                            s.look(),
                            pose,
                            false,
                            Some(Cursor { point, aim: point }),
                        );
                    });
                    let mut marker = image(48, 48, |c| {
                        cursor::draw(c, Pt(24., 24.), pose, &s);
                    });
                    let cat = cat.data().unwrap();
                    let marker = marker.data().unwrap();
                    let opaque = |p: &[u8; 4]| u32::from_ne_bytes(*p) >> 24 >= 128;
                    let overlap = cat
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .zip(marker.as_chunks::<4>().0)
                        .any(|(a, b)| opaque(a) && opaque(b));
                    assert!(!overlap, "{size} {degrees} {cursor_style:?}");
                }
            }
        }
    }

    #[test]
    fn cursor_gap_keeps_the_dot_clear_at_every_edge() {
        let bounds = Pt(1920., 1080.);
        for pointer in [
            Pt(0., 0.),
            Pt(1919., 0.),
            Pt(0., 1079.),
            Pt(1919., 1079.),
            Pt(0., 440.),
            Pt(1919., 440.),
            Pt(900., 440.),
            Pt(900., 24.),
        ] {
            for size in [28., 56., 112.] {
                for gap in [Settings::MIN_GAP, 18., Settings::MAX_GAP] {
                    for i in 0..8 {
                        let (dx, dy) = direction(i).sin_cos();
                        let at = cursor_center(
                            pointer,
                            pointer,
                            bounds,
                            size,
                            &Settings {
                                gap,
                                ..Settings::default()
                            },
                            Pt(dx, dy),
                            &Cell::default(),
                        );
                        let clear = (pointer - at).norm() - 0.45 * size - DOT_RADIUS;
                        assert!(clear + 1e-6 >= size * gap / 100.);
                        if pointer.1 == 440. {
                            assert!((clear - size * gap / 100.).abs() < 1e-6);
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn both_paws_stay_short_and_forward_even_when_the_pointer_is_far_away() {
        for i in 0..8 {
            let (dx, dy) = direction(i).sin_cos();
            let forward = Pt(dx, dy);
            for (action, side) in [(Left, -1.), (Right, 1.), (Both, -1.), (Both, 1.)] {
                let outward = Pt(dy, -dx) * side;
                let rest = Pt(
                    18. * dx + 7. * outward.0,
                    22. + 0.34 * (18. * dy + 7. * outward.1),
                );
                let foot = |phase, distance| {
                    Tap::new(Pose::new(action, phase, direction(i)))
                        .unwrap()
                        .foot(rest, forward, outward, distance)
                };
                for distance in [42., 48., 75., 1000.] {
                    let contact = foot(PAW_CONTACT, distance);
                    let stroke = contact - rest;
                    assert!(stroke.norm() <= 15. + 1e-6);
                    assert!(stroke.0 * dx + stroke.1 * dy > 0.);
                    assert_eq!(contact, foot(PAW_HOLD, distance));
                    assert!((foot(1., distance) - rest).norm() < 1e-6);
                }
                assert_eq!(foot(PAW_CONTACT, 48.), foot(PAW_CONTACT, 1000.));
            }
        }
    }
    #[test]
    fn ears_and_tail_stay_pixel_aligned_during_all_taps() {
        // Above the eyes, no part of the silhouette should change. Try both
        // a preview target and an off-center desktop pointer at double scale.
        for cursor in [
            None,
            Some(Cursor {
                point: Pt(190., 210.),
                aim: Pt(190., 210.),
            }),
        ] {
            let silhouette = |pose| {
                let mut frame = image(300, 300, |c| {
                    draw_cat(
                        c,
                        Pt(150., 150.),
                        160.,
                        Look {
                            coat: Coat::Ginger,
                            ..Look::default()
                        },
                        pose,
                        false,
                        cursor,
                    )
                });
                let end = 140 * frame.stride() as usize;
                frame.data().unwrap()[..end].to_vec()
            };
            let idle = silhouette(Pose::new(Idle, 0., 0.));
            assert!(idle.contains(&255));
            for action in [Left, Right, Both] {
                for phase in [0.14, PAW_CONTACT, 0.45, PAW_HOLD, 0.81, 1.] {
                    let frame = silhouette(Pose::new(action, phase, 0.));
                    assert!(frame == idle, "{action:?} moved the body at {phase}");
                }
            }
        }
    }
    #[test]
    fn a_purr_can_start_and_repeat_with_invisible_hearts() {
        for phase in [0., 2. / 9., 4. / 9., 2. / 3.] {
            let mut frame = image(144, 144, |c| {
                draw_cat(
                    c,
                    Pt(72., 72.),
                    56.,
                    Look::default(),
                    Pose::new(Purr, phase, 0.),
                    false,
                    None,
                )
            });
            assert!(frame.data().unwrap().contains(&255));
        }
    }

    #[test]
    fn presets_are_distinct_in_the_picker_and_on_desktop_even_during_naps() {
        use std::collections::HashSet;
        for coat in Coat::ALL {
            let mut portraits = HashSet::new();
            let mut awake = HashSet::new();
            let mut asleep = HashSet::new();
            for face in Face::ALL {
                let look = Look { coat, face };
                let mut icon = image(43, 38, |c| portrait(c, Pt(21.5, 19.), 39., look));
                portraits.insert(icon.data().unwrap().to_vec());
                for (action, seen) in [(Idle, &mut awake), (Nap, &mut asleep)] {
                    let mut frame = image(96, 96, |c| {
                        draw_cat(
                            c,
                            Pt(48., 48.),
                            56.,
                            look,
                            Pose::new(action, 0.2, 0.),
                            false,
                            None,
                        )
                    });
                    seen.insert(frame.data().unwrap().to_vec());
                }
            }
            assert_eq!(portraits.len(), Face::ALL.len(), "{coat:?} picker");
            assert_eq!(awake.len(), Face::ALL.len(), "{coat:?} desktop");
            assert_eq!(asleep.len(), Face::ALL.len(), "{coat:?} nap");
        }
    }
    #[test]
    fn simple_midnight_has_gold_rings_and_a_plain_face() {
        let look = Look {
            face: Face::Simple,
            ..Look::default()
        };
        let pal = palette(look.coat);
        for meow in [0., 1.] {
            let mut frame = image(160, 192, |c| {
                c.translate(80., 96.);
                c.scale(4., 4.);
                face(c, look, &pal, 0., 0., meow, false);
            });
            let stride = frame.stride() as usize;
            let data = frame.data().unwrap();
            let pixel = |x: f64, y: f64| {
                let i = (96. + y * 4.) as usize * stride + (80. + x * 4.) as usize * 4;
                u32::from_ne_bytes(data[i..i + 4].try_into().unwrap()) & 0xffffff
            };
            for side in [-1., 1.] {
                assert_eq!(pixel(7.35 * side, 2.15), pal.fur);
                assert_eq!(pixel(10.9 * side, 2.15), pal.eye);
                assert_eq!(pixel(10. * side, -14.), pal.fur);
                assert_eq!(pixel(10. * side, 7.), pal.fur);
            }
            assert_eq!(pixel(0., 5.75), pal.fur);
            assert_eq!(pixel(0., 9.), pal.fur);
        }
    }

    #[test]
    fn right_facing_profiles_match_in_the_inspector_and_on_desktop() {
        for preset in Face::ALL {
            let look = Look {
                face: preset,
                ..Look::default()
            };
            let render = |yaw| {
                image(96, 96, |c| {
                    c.translate(48., 48.);
                    c.scale(2., 2.);
                    face(c, look, &palette(look.coat), yaw, 0., 0., false);
                })
                .data()
                .unwrap()
                .to_vec()
            };
            assert!(render(direction(6)) == render(PI / 2.), "{preset:?}");
        }
    }

    #[test]
    fn sleeping_eyes_relax_but_cheeks_and_noses_keep_their_traits() {
        use std::collections::HashSet;
        for coat in Coat::ALL {
            // Sample the closed eyes, cheek and nose in head coordinates.
            for (x, y, w, h, expected) in [
                (-12., 0., 24, 3, 1),
                (6., 5., 9, 5, Face::ALL.len()),
                (-3., 4., 6, 3, Face::ALL.len()),
            ] {
                let mut crops = HashSet::new();
                for preset in Face::ALL {
                    let look = Look { coat, face: preset };
                    let mut crop = image(w * 2, h * 2, |c| {
                        c.scale(2., 2.);
                        c.translate(-x, -y);
                        face(c, look, &palette(coat), 0., -1., 0., false);
                    });
                    crops.insert(crop.data().unwrap().to_vec());
                }
                assert_eq!(crops.len(), expected, "{coat:?} at {x}, {y}");
            }
        }
    }
    #[test]
    fn every_pose_and_coat_produces_a_visible_transparent_sprite() {
        for action in Action::ALL {
            for (i, coat) in Coat::ALL.into_iter().enumerate() {
                let mut frame = image(144, 144, |c| {
                    draw_cat(
                        c,
                        Pt(72., 72.),
                        54.,
                        Look {
                            coat,
                            ..Look::default()
                        },
                        Pose::new(action, 0.46, direction(i)),
                        i % 2 == 0,
                        None,
                    )
                });
                let data = frame.data().unwrap();
                assert!(data.contains(&255));
                assert!(data[..144 * 4].iter().all(|v| *v == 0));
                assert!(data[data.len() - 144 * 4..].iter().all(|v| *v == 0));
            }
        }
    }
}
