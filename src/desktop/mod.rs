#[cfg(all(target_os = "linux", feature = "plasma"))]
mod plasma;
#[cfg(windows)]
mod windows;
#[cfg(target_os = "linux")]
mod x11;
use crate::{art, motion::*};
use anyhow::Result;

pub trait Desktop {
    fn name(&self) -> &'static str;
    fn supports_replacement(&self) -> bool {
        true
    }
    fn poll(&mut self, track: &mut Track, s: &Settings, now: f64) -> Result<bool>;
    fn show(&mut self, track: &Track, pose: Pose, s: &Settings) -> Result<()>;
    fn hide(&mut self) -> Result<()>;
}

#[cfg(windows)]
pub fn open() -> Result<Box<dyn Desktop>> {
    Ok(Box::new(windows::Windows::new()?))
}

#[cfg(target_os = "linux")]
pub fn open() -> Result<Box<dyn Desktop>> {
    if std::env::var_os("WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("wayland")
    {
        #[cfg(feature = "plasma")]
        return Ok(Box::new(plasma::Plasma::new()?));
        #[cfg(not(feature = "plasma"))]
        anyhow::bail!("This build supports X11 only. Rebuild with the plasma feature.");
    }
    Ok(Box::new(x11::X11::new()?))
}

// A cat can sleep on one monitor while the hot spot crosses to another.
// Keep both surfaces small, independent and click-through.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Cat,
    Marker,
}
impl Part {
    const ALL: [Self; 2] = [Self::Cat, Self::Marker];
    fn anchor(self, track: &Track, s: &Settings) -> Option<Pt> {
        match self {
            Self::Cat if s.movement == Movement::Chase => Some(track.position),
            Self::Cat => Some(track.foot_target()),
            Self::Marker if s.replace => Some(track.input.point),
            Self::Marker => None,
        }
    }
    fn tile(self, point: Pt, origin: Pt, dimensions: Pt, s: &Settings, scale: i32) -> Tile {
        let side = match self {
            Self::Cat => {
                let reach = s.size * s.reach_ratio() + s.marker_radius();
                (s.size * 3.6 + 12.)
                    .max(2. * (reach + s.size * 0.75))
                    .ceil() as i32
            }
            Self::Marker => 2 * (s.marker_radius().ceil() as i32 + 2),
        };
        let local = point - origin;
        let corner = |coord: f64, limit: f64| {
            (coord - side as f64 / 2.)
                .round()
                .clamp(0., (limit - side as f64).max(0.)) as i32
        };
        let left = corner(local.0, dimensions.0);
        let top = corner(local.1, dimensions.1);
        Tile {
            part: self,
            left,
            top,
            side,
            scale,
            local: local - Pt(left as f64, top as f64),
        }
    }
}
struct Tile {
    part: Part,
    left: i32,
    top: i32,
    side: i32,
    scale: i32,
    local: Pt,
}
impl Tile {
    fn render(&self, track: &Track, pose: Pose, s: &Settings) -> cairo::ImageSurface {
        let pixel = self.side * self.scale;
        art::image(pixel, pixel, |c| {
            c.scale(self.scale as f64, self.scale as f64);
            if self.part == Part::Marker {
                art::cursor::draw(c, self.local, pose, s);
                return;
            }
            let lag = track.position - track.foot_target();
            let cat = match s.movement {
                Movement::Pull => self.local + lag,
                Movement::Chase => self.local,
            };
            let mut pose = pose;
            let (pos, cursor) = art::tracked_cat(
                track,
                cat,
                Pt(self.side.into(), self.side.into()),
                s.size,
                s,
                &mut pose,
            );
            art::draw_cat(c, pos, s.size, s.look(), pose, false, Some(cursor));
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_marker_scales_around_its_hotspot_without_clipping() {
        let p = Pt(500.45, 400.55);
        for cursor_style in CursorStyle::ALL {
            for scale in [1, 2] {
                let mut area = 0;
                for cursor_size in [50., 100., 200.] {
                    let s = Settings {
                        cursor_style,
                        cursor_size,
                        ..Default::default()
                    };
                    let tile = Part::Marker.tile(p, Pt::default(), Pt(1200., 800.), &s, scale);
                    assert_eq!(tile.local + Pt(tile.left.into(), tile.top.into()), p);
                    let mut image =
                        tile.render(&Track::default(), Pose::new(Action::Idle, 0., 0.), &s);
                    let n = image.width() as usize;
                    let data = image.data().unwrap();
                    let mut painted = 0;
                    for (i, pixel) in data.as_chunks::<4>().0.iter().enumerate() {
                        if *pixel != [0; 4] {
                            assert!(
                                (1..n - 1).contains(&(i % n)) && (1..n - 1).contains(&(i / n)),
                                "{cursor_style:?} {cursor_size}%"
                            );
                            painted += 1;
                        }
                    }
                    assert!(painted > area);
                    area = painted;
                    let system = Settings {
                        replace: false,
                        ..s
                    };
                    assert_eq!(system.marker_radius(), DOT_RADIUS);
                }
            }
        }
    }
    #[test]
    fn resting_cat_pixels_stay_put_when_the_marker_moves() {
        let bounds = Pt(1920., 1080.);
        for movement in [Movement::Pull, Movement::Chase] {
            let s = Settings {
                movement,
                ..Default::default()
            };
            for point in [Pt(720., 500.), Pt(700., 12.), Pt(1918., 500.)] {
                for now in [0.5, 3.1, 15.1] {
                    let mut track = Track::default();
                    track.feed(
                        Sample {
                            point,
                            ..Default::default()
                        },
                        0.,
                        s.sleep_after,
                    );
                    let frame = |track: &Track, pose| {
                        assert_eq!(Part::Cat.anchor(track, &s), Some(point));
                        let tile = Part::Cat.tile(point, Pt::default(), bounds, &s, 1);
                        tile.render(track, pose, &s).data().unwrap().to_vec()
                    };
                    let pose = track.advance(now, &s);
                    let before = frame(&track, pose);
                    let nudge = point + Pt(-3., -4.);
                    track.feed(
                        Sample {
                            point: nudge,
                            ..Default::default()
                        },
                        now,
                        s.sleep_after,
                    );
                    let pose = track.advance(now, &s);
                    assert_eq!(Part::Marker.anchor(&track, &s), Some(nudge));
                    assert!(
                        frame(&track, pose) == before,
                        "{movement:?} {point:?} {now}"
                    );
                }
            }
        }
    }

    #[test]
    fn chase_surfaces_follow_their_own_monitors_and_scales() {
        let mut track = Track::default();
        let mut s = Settings {
            movement: Movement::Chase,
            ..Default::default()
        };
        track.feed(
            Sample {
                point: Pt(-500., 400.),
                ..Default::default()
            },
            0.,
            15.,
        );
        track.feed(
            Sample {
                point: Pt(1900., 800.),
                ..Default::default()
            },
            0.01,
            15.,
        );
        let pose = track.advance(0.02, &s);
        for (part, origin, scale, expected) in [
            (Part::Cat, Pt(-1920., 0.), 1, track.position),
            (Part::Marker, Pt(0., 0.), 2, track.input.point),
        ] {
            let point = part.anchor(&track, &s).unwrap();
            let tile = part.tile(point, origin, Pt(1920., 1080.), &s, scale);
            assert!(
                (tile.local + Pt(tile.left.into(), tile.top.into()) + origin - expected).norm()
                    < 1e-6
            );
            let mut pixels = tile.render(&track, pose, &s);
            assert!(pixels.data().unwrap().contains(&255));
            assert!(tile.side < 250);
        }
        s.replace = false;
        assert!(Part::Marker.anchor(&track, &s).is_none());
    }
    #[test]
    fn toes_touch_the_dot_on_press_and_leave_it_clear_at_rest() {
        let p = Pt(600., 400.);
        for (size, scale) in [(28., 3), (56., 1), (64., 1), (112., 2)] {
            let s = Settings {
                size,
                ..Default::default()
            };
            let tile = Part::Cat.tile(p, Pt::default(), Pt(1200., 800.), &s, scale);
            // Hide the dot to inspect the pixels just under its near edge.
            let radius = 0.55 * DOT_RADIUS;
            let x = (tile.local.0 * scale as f64) as usize;
            let y = ((tile.local.1 - radius) * scale as f64).floor() as usize;
            for movement in [Movement::Pull, Movement::Chase] {
                let s = Settings {
                    size,
                    movement,
                    replace: false,
                    ..Default::default()
                };
                let opacity = |track: &Track, pose| {
                    let mut frame = tile.render(track, pose, &s);
                    let i = y * frame.stride() as usize + x * 4;
                    let bytes = frame.data().unwrap();
                    u32::from_ne_bytes(bytes[i..i + 4].try_into().unwrap()) >> 24
                };
                for start in [0.2, 3.2] {
                    for buttons in [1, 2] {
                        let mut track = Track::default();
                        let input = Sample {
                            point: p,
                            ..Default::default()
                        };
                        track.feed(input, 0., 15.);
                        let rest = track.advance(start, &s);
                        assert!(opacity(&track, rest) < 64);
                        track.feed(Sample { buttons, ..input }, start, 15.);
                        let hold = track.advance(start + 0.4, &s);
                        assert!(
                            opacity(&track, hold) > 160,
                            "{size} {movement:?} {buttons} {start}"
                        );
                        track.feed(input, start + 0.5, 15.);
                        let end = track.advance(start + 0.8, &s);
                        assert!(opacity(&track, end) < 64);
                    }
                }
            }
        }
    }

    #[test]
    fn middle_click_puts_a_paw_on_each_side_of_the_dot() {
        let point = Pt(600., 400.);
        for movement in [Movement::Pull, Movement::Chase] {
            for (size, scale) in [(28., 3), (56., 1), (64., 1), (112., 2)] {
                let s = Settings {
                    movement,
                    size,
                    ..Settings::default()
                };
                let tile = Part::Cat.tile(point, Pt::default(), Pt(1200., 800.), &s, scale);
                let contacts = |track: &Track, pose| {
                    let mut frame = tile.render(track, pose, &s);
                    let stride = frame.stride() as usize;
                    let data = frame.data().unwrap();
                    // Inspect the fur on each toe above the separate marker.
                    [-1., 1.].map(|side| {
                        let x = (tile.local.0 + side * 6.5 * size / 80.) * scale as f64;
                        let y = (tile.local.1 - 4.5 * size / 80. - 2.) * scale as f64;
                        let i = y as usize * stride + x as usize * 4;
                        let [a, r, g, b] =
                            u32::from_ne_bytes(data[i..i + 4].try_into().unwrap()).to_be_bytes();
                        a > 192 && r.max(g).max(b) < 100
                    })
                };
                for start in [0.5, 3.1] {
                    let mut tr = Track::default();
                    let sample = Sample {
                        point,
                        ..Sample::default()
                    };
                    tr.feed(sample, 0., s.sleep_after);
                    let rest = tr.advance(start, &s);
                    assert_eq!(contacts(&tr, rest), [false, false]);
                    tr.feed(
                        Sample {
                            buttons: 4,
                            ..sample
                        },
                        start,
                        s.sleep_after,
                    );
                    let held = tr.advance(start + 0.5, &s);
                    assert_eq!(
                        contacts(&tr, held),
                        [true, true],
                        "{movement:?} {size} {start}"
                    );
                    tr.feed(sample, start + 0.6, s.sleep_after);
                    let released = tr.advance(start + 0.9, &s);
                    assert_eq!(contacts(&tr, released), [false, false]);
                }
            }
        }
    }

    #[test]
    fn ripple_and_marker_follow_the_pointer_even_with_lag_and_edge_clamping() {
        let origin = Pt(-1920., 0.);
        let screen = Pt(1920., 1080.);
        for (size, scale) in [(28., 3), (56., 1), (112., 2)] {
            for p in [origin, Pt(-1., 1079.), Pt(-900., 540.), Pt(-801., 13.)] {
                for replace in [true, false] {
                    let s = Settings {
                        size,
                        replace,
                        ..Default::default()
                    };
                    let tile = Part::Cat.tile(p, origin, screen, &s, scale);
                    for (buttons, action) in
                        [(1, Action::Left), (2, Action::Right), (4, Action::Both)]
                    {
                        let mut track = Track::default();
                        track.feed(
                            Sample {
                                point: p,
                                buttons,
                                ..Default::default()
                            },
                            0.,
                            15.,
                        );
                        track.position = p + Pt(0.65, -0.45) * size;
                        let pose = track.advance(0.15, &s);
                        assert_eq!(pose.action, action);
                        let mut image = tile.render(&track, pose, &s);
                        let stride = image.stride() as usize;
                        let data = image.data().unwrap();
                        let x = tile.local.0 as usize * scale as usize;
                        let y = tile.local.1 as usize * scale as usize;
                        let pixel = |x: usize, y: usize| {
                            let i = y * stride + x * 4;
                            u32::from_ne_bytes(data[i..i + 4].try_into().unwrap())
                        };
                        // Look for the gold ring along an inward radius, clear
                        // of both the center dot and the clipped screen edge.
                        let reach = (size / 80.).max(0.75) * scale as f64;
                        let ring = ((10. * reach) as usize..=(15. * reach) as usize).any(|d| {
                            let u = if x < tile.side as usize * scale as usize / 2 {
                                x + d
                            } else {
                                x - d
                            };
                            let [_, r, g, b] = pixel(u, y).to_be_bytes();
                            r > 120 && r > g && g > b
                        });
                        assert!(ring, "{size} {p:?} {replace} {action:?}");
                        let marker = Part::Marker.anchor(&track, &s);
                        assert_eq!(marker, replace.then_some(p));
                        if let Some(point) = marker {
                            // The small gold center is antialiased at 1×.
                            let tile = Part::Marker.tile(point, origin, screen, &s, scale);
                            let mut dot = tile.render(&track, pose, &s);
                            let i = (tile.local.1 as usize * dot.stride() as usize
                                + tile.local.0 as usize * 4)
                                * scale as usize;
                            let data = dot.data().unwrap();
                            let [_, r, g, b] =
                                u32::from_ne_bytes(data[i..i + 4].try_into().unwrap())
                                    .to_be_bytes();
                            assert!(r > 230 && (175..215).contains(&g) && b < 85);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn hot_spot_tracks_the_pointer_across_edges_and_scaled_outputs() {
        for p in [Pt(-1920., 0.), Pt(-1., 1079.), Pt(-603., 550.)] {
            let origin = Pt(-1920., 0.);
            let tile = Part::Marker.tile(p, origin, Pt(1920., 1080.), &Settings::default(), 2);
            assert_eq!(
                tile.local + Pt(tile.left.into(), tile.top.into()) + origin,
                p
            );
            assert!(
                tile.left >= 0
                    && tile.left + tile.side <= 1920
                    && tile.top >= 0
                    && tile.top + tile.side <= 1080
            );
            let mut track = Track::default();
            track.feed(
                Sample {
                    point: p,
                    ..Sample::default()
                },
                0.,
                15.,
            );
            let mut image = tile.render(
                &track,
                Pose::new(Action::Walk, 0.25, 0.),
                &Settings::default(),
            );
            let stride = image.stride() as usize;
            let i = tile.local.1 as usize * 2 * stride + tile.local.0 as usize * 8;
            let data = image.data().unwrap();
            assert_eq!(
                u32::from_ne_bytes(data[i..i + 4].try_into().unwrap()),
                0xffffca41
            );
            // The hot spot can itself occupy a corner. The rest of the tile must be transparent.
            let empty = data
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| **p == [0; 4])
                .count();
            assert!(empty > data.len() / 8);
        }
    }
}
