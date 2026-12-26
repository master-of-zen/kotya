use super::*;
use anyhow::{Context, ensure};
use x11rb::connection::Connection;
use x11rb::protocol::{Event, shape, xfixes, xinput, xproto::*};
use x11rb::protocol::{
    shape::ConnectionExt as _, xfixes::ConnectionExt as _, xinput::ConnectionExt as _,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

pub struct X11 {
    conn: RustConnection,
    root: Window,
    windows: [Window; 2],
    gc: Gcontext,
    dimensions: Pt,
    mapped: [bool; 2],
    hidden: bool,
    busy: bool,
    compositor: Atom,
    last_check: f64,
}
impl X11 {
    pub fn new() -> Result<Self> {
        let (conn, index) = x11rb::connect(None)?;
        let screen = &conn.setup().roots[index];
        let root = screen.root;
        let dimensions = Pt(
            screen.width_in_pixels.into(),
            screen.height_in_pixels.into(),
        );
        let visual = screen
            .allowed_depths
            .iter()
            .find(|d| d.depth == 32)
            .and_then(|d| {
                d.visuals
                    .iter()
                    .find(|v| v.class == VisualClass::TRUE_COLOR)
            })
            .context("X11 does not have a 32-bit visual")?
            .visual_id;
        let compositor = conn
            .intern_atom(false, format!("_NET_WM_CM_S{index}").as_bytes())?
            .reply()?
            .atom;
        ensure!(
            conn.get_selection_owner(compositor)?.reply()?.owner != 0,
            "Enable X11 compositing for transparent cursors"
        );
        conn.xfixes_query_version(5, 0)?.reply()?;
        conn.xinput_xi_query_version(2, 1)?.reply()?;
        conn.xinput_xi_select_events(
            root,
            &[xinput::EventMask {
                deviceid: 1,
                mask: vec![
                    xinput::XIEventMask::RAW_BUTTON_PRESS
                        | xinput::XIEventMask::RAW_BUTTON_RELEASE
                        | xinput::XIEventMask::RAW_MOTION,
                ],
            }],
        )?
        .check()?;
        let colormap = conn.generate_id()?;
        conn.create_colormap(ColormapAlloc::NONE, colormap, root, visual)?
            .check()?;
        let create_overlay = |name: &[u8]| -> Result<Window> {
            let window = conn.generate_id()?;
            conn.create_window(
                32,
                window,
                root,
                0,
                0,
                1,
                1,
                0,
                WindowClass::INPUT_OUTPUT,
                visual,
                &CreateWindowAux::new()
                    .background_pixel(0)
                    .border_pixel(0)
                    .override_redirect(1)
                    .colormap(colormap),
            )?
            .check()?;
            conn.change_property8(
                PropMode::REPLACE,
                window,
                AtomEnum::WM_NAME,
                AtomEnum::STRING,
                name,
            )?;
            conn.shape_rectangles(
                shape::SO::SET,
                shape::SK::INPUT,
                ClipOrdering::UNSORTED,
                window,
                0,
                0,
                &[],
            )?
            .check()?;
            Ok(window)
        };
        let windows = [
            create_overlay(b"Kotya Overlay")?,
            create_overlay(b"Kotya Marker")?,
        ];
        conn.xfixes_select_cursor_input(root, xfixes::CursorNotifyMask::DISPLAY_CURSOR)?
            .check()?;
        let gc = conn.generate_id()?;
        conn.create_gc(gc, windows[0], &CreateGCAux::new())?
            .check()?;
        Ok(Self {
            conn,
            root,
            windows,
            gc,
            dimensions,
            compositor,
            last_check: 0.,
            mapped: [false; 2],
            hidden: false,
            busy: false,
        })
    }
    fn unmap(&mut self, i: usize) -> Result<()> {
        if self.mapped[i] {
            self.conn.unmap_window(self.windows[i])?;
            self.mapped[i] = false;
        }
        Ok(())
    }
    fn set_hidden(&mut self, hide: bool) -> Result<()> {
        if hide != self.hidden {
            if hide {
                self.conn.xfixes_hide_cursor(self.root)?.check()?;
            } else {
                self.conn.xfixes_show_cursor(self.root)?.check()?;
            }
            self.hidden = hide;
        }
        Ok(())
    }
}
impl Desktop for X11 {
    fn name(&self) -> &'static str {
        "X11"
    }
    fn poll(&mut self, track: &mut Track, s: &Settings, now: f64) -> Result<bool> {
        let mut transitions = Vec::new();
        let mut moved = false;
        while let Some(event) = self.conn.poll_for_event()? {
            let (button, down) = match event {
                Event::XinputRawButtonPress(e) => (e.detail, true),
                Event::XinputRawButtonRelease(e) => (e.detail, false),
                Event::XinputRawMotion(_) => {
                    moved = true;
                    continue;
                }
                Event::XfixesCursorNotify(e) => {
                    self.busy = e.name != 0
                        && matches!(
                            self.conn.get_atom_name(e.name)?.reply()?.name.as_slice(),
                            b"wait" | b"progress" | b"watch" | b"left_ptr_watch"
                        );
                    continue;
                }
                Event::Error(e) => anyhow::bail!("X11 overlay error {e:?}"),
                _ => continue,
            };
            if s.enabled && track.ready {
                transitions.push((button, down, moved));
            }
        }
        if !s.enabled {
            return Ok(false);
        }
        if now - self.last_check > 1. {
            self.last_check = now;
            ensure!(
                self.conn
                    .get_selection_owner(self.compositor)?
                    .reply()?
                    .owner
                    != 0,
                "X11 compositor stopped"
            );
            let geometry = self.conn.get_geometry(self.root)?.reply()?;
            self.dimensions = Pt(geometry.width.into(), geometry.height.into());
        }
        let p = self.conn.query_pointer(self.root)?.reply()?;
        // Raw button events have no coordinates. Keep their order relative to
        // motion so moving then pressing and pressing then dragging in one
        // frame remain distinct, even for a click between two polls.
        let point = Pt(p.root_x.into(), p.root_y.into());
        for (button, down, after_motion) in transitions {
            let mut input = Sample {
                point: if after_motion {
                    point
                } else {
                    track.input.point
                },
                buttons: track.input.buttons,
                wheel: 0,
                busy: self.busy,
            };
            match button {
                1..=3 => {
                    let bit = [1, 4, 2][button as usize - 1];
                    if down {
                        input.buttons |= bit;
                    } else {
                        input.buttons &= !bit;
                    }
                }
                4..=7 if down => input.wheel = if button % 2 == 0 { -1 } else { 1 },
                _ => continue,
            }
            track.feed(input, now, s.sleep_after);
        }
        let flag = |k| i32::from(p.mask.contains(k));
        let buttons = flag(KeyButMask::BUTTON1)
            + flag(KeyButMask::BUTTON3) * 2
            + flag(KeyButMask::BUTTON2) * 4;
        track.feed(
            Sample {
                point,
                buttons,
                wheel: 0,
                busy: self.busy,
            },
            now,
            s.sleep_after,
        );
        Ok(p.same_screen)
    }
    fn show(&mut self, track: &Track, pose: Pose, s: &Settings) -> Result<()> {
        for (i, part) in Part::ALL.into_iter().enumerate() {
            let window = self.windows[i];
            let Some(anchor) = part.anchor(track, s) else {
                self.unmap(i)?;
                continue;
            };
            let tile = part.tile(anchor, Pt::default(), self.dimensions, s.size, 1);
            let mut image = tile.render(track, pose, s);
            let n = tile.side as u16;
            self.conn.configure_window(
                window,
                &ConfigureWindowAux::new()
                    .x(tile.left)
                    .y(tile.top)
                    .width(u32::from(n))
                    .height(u32::from(n))
                    .stack_mode(StackMode::ABOVE),
            )?;
            if !self.mapped[i] {
                self.conn.map_window(window)?.check()?;
                self.mapped[i] = true;
            }
            let stride = usize::from(n) * 4;
            let rows = 240_000 / stride;
            for (i, chunk) in image.data()?.chunks(rows * stride).enumerate() {
                self.conn.put_image(
                    ImageFormat::Z_PIXMAP,
                    window,
                    self.gc,
                    n,
                    (chunk.len() / stride) as u16,
                    0,
                    (i * rows) as i16,
                    0,
                    32,
                    chunk,
                )?;
            }
        }
        self.set_hidden(s.replace)?;
        self.conn.flush()?;
        Ok(())
    }
    fn hide(&mut self) -> Result<()> {
        self.set_hidden(false)?;
        for i in 0..self.windows.len() {
            self.unmap(i)?;
        }
        self.conn.flush()?;
        Ok(())
    }
}
impl Drop for X11 {
    fn drop(&mut self) {
        let _ = self.hide();
    }
}
