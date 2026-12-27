use super::*;
use anyhow::{Context, ensure};
use gtk::{gio, glib, prelude::*};
use sctk::{
    compositor::{CompositorHandler, CompositorState, Region},
    delegate_compositor, delegate_layer, delegate_output, delegate_registry, delegate_shm,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    shell::{
        WaylandSurface,
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
    },
    shm::{Shm, ShmHandler, slot::SlotPool},
};
use std::{
    cell::RefCell,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    rc::Rc,
    time::{Duration, Instant},
};
use wayland_client::{
    Connection, EventQueue, QueueHandle,
    globals::registry_queue_init,
    protocol::{
        wl_output::{Transform, WlOutput},
        wl_shm,
        wl_surface::WlSurface,
    },
};

const SERVICE: &str = "org.kotya.Cursor";
const KWIN: &str = "org.kde.KWin";
const SCRIPT: &str = "org.kde.kwin.Scripting";
const ID: &str = "org.kotya.pointer";
// Keep in sync with PointerBridge::lease in kwin/pointer.cpp.
const LEASE: Duration = Duration::from_millis(1600);
const VERSION: &str = env!("KOTYA_KWIN_VERSION");
const MODULE: &[u8] = include_bytes!(concat!(
    env!("OUT_DIR"),
    "/bridge/kwin/Pointer/libkotyapointer.so"
));
const INTERFACE: &str = r#"<node><interface name="org.kotya.Cursor">
    <method name="Update"><arg type="d"/><arg type="d"/><arg type="i"/>
    <arg type="b"/><arg type="b"/><arg type="i"/><arg type="b"/></method>
    <signal name="Status"><arg type="b"/><arg type="b"/></signal>
</interface></node>"#;

fn call(
    bus: &gio::DBusConnection,
    path: &str,
    interface: &str,
    method: &str,
    params: Option<glib::Variant>,
) -> Result<glib::Variant> {
    Ok(bus.call_sync(
        Some(KWIN),
        path,
        interface,
        method,
        params.as_ref(),
        None,
        gio::DBusCallFlags::NO_AUTO_START,
        2000,
        gio::Cancellable::NONE,
    )?)
}

#[derive(Default)]
struct Inbox {
    events: Vec<Sample>,
    active: bool,
    received: Option<Instant>,
}

impl Inbox {
    fn live(&self, now: Instant) -> bool {
        self.active
            && self
                .received
                .is_some_and(|at| now.duration_since(at) < LEASE)
    }
}

struct Bridge {
    bus: gio::DBusConnection,
    registration: Option<gio::RegistrationId>,
    inbox: Rc<RefCell<Inbox>>,
    last: Option<(bool, bool, Instant)>,
    started: Instant,
}
impl Bridge {
    fn new() -> Result<Self> {
        let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)?;
        let support = call(&bus, "/KWin", KWIN, "supportInformation", None)
            .context("Plasma 6 with KWin is required for desktop tracking on Wayland")?
            .child_get::<String>(0);
        ensure!(
            support
                .lines()
                .any(|v| v.trim() == format!("KWin version: {VERSION}")),
            "KWin version mismatch. Rebuild Kotya against the running version of KWin (built for {VERSION})."
        );
        let owner = bus
            .call_sync(
                Some("org.freedesktop.DBus"),
                "/org/freedesktop/DBus",
                "org.freedesktop.DBus",
                "GetNameOwner",
                Some(&(KWIN,).to_variant()),
                None,
                gio::DBusCallFlags::NONE,
                1000,
                gio::Cancellable::NONE,
            )?
            .child_get::<String>(0);

        // Use a versioned directory in the private XDG runtime directory. Never
        // overwrite a mapped shared library, even during a rebuild.
        let mut hash = DefaultHasher::new();
        MODULE.hash(&mut hash);
        include_str!("../../kwin/main.qml").hash(&mut hash);
        include_str!("../../kwin/qmldir").hash(&mut hash);
        let dir = glib::user_runtime_dir()
            .join("kotya")
            .join(format!("{:x}", hash.finish()));
        let plugin = dir.join("Pointer/libkotyapointer.so");
        fs::create_dir_all(dir.join("Pointer"))?;
        if fs::read(&plugin).ok().as_deref() != Some(MODULE) {
            let tmp = plugin.with_extension("tmp");
            fs::write(&tmp, MODULE)?;
            fs::rename(tmp, plugin)?;
        }
        fs::write(
            dir.join("Pointer/qmldir"),
            include_str!("../../kwin/qmldir"),
        )?;
        let file = dir.join("main.qml");
        fs::write(&file, include_str!("../../kwin/main.qml"))?;
        let inbox = Rc::new(RefCell::new(Inbox::default()));
        let sink = inbox.clone();
        let node = gio::DBusNodeInfo::for_xml(INTERFACE)?;
        let registration = bus
            .register_object("/Pointer", &node.lookup_interface(SERVICE).unwrap())
            .method_call(move |_, sender, _, _, _, args, reply| {
                if sender == Some(owner.as_str())
                    && let Some((x, y, buttons, active, _hidden, wheel, busy)) =
                        args.get::<(f64, f64, i32, bool, bool, i32, bool)>()
                {
                    let mut data = sink.borrow_mut();
                    data.received = Some(Instant::now());
                    data.active = active;
                    if active && data.events.len() < 256 {
                        data.events.push(Sample {
                            point: Pt(x, y),
                            buttons,
                            wheel,
                            busy,
                        });
                    }
                }
                reply.return_value(None);
            })
            .build()?;
        let bridge = Self {
            bus,
            registration: Some(registration),
            inbox,
            last: None,
            started: Instant::now(),
        };
        bridge.unload();
        let id = call(
            &bridge.bus,
            "/Scripting",
            SCRIPT,
            "loadDeclarativeScript",
            Some((file.to_str().context("Invalid runtime path")?, ID).to_variant()),
        )?
        .child_get::<i32>(0);
        ensure!(id >= 0, "KWin could not load the pointer extension");
        call(
            &bridge.bus,
            &format!("/Scripting/Script{id}"),
            "org.kde.kwin.Script",
            "run",
            None,
        )?;

        Ok(bridge)
    }
    fn status(&mut self, running: bool, hide: bool) -> Result<()> {
        let now = Instant::now();
        // After a long event-loop stall KWin has already returned the system
        // pointer. Give the new heartbeat time to arrive before judging the
        // connection, and never hide the pointer over a stale marker.
        if running
            && self.last.is_none_or(|(was_running, _, sent)| {
                !was_running || now.duration_since(sent) >= LEASE
            })
        {
            self.started = now;
            let mut data = self.inbox.borrow_mut();
            data.active = false;
            data.events.clear();
            data.received = None;
        }
        // Outbound heartbeats may still work when replies have stopped.
        // Stop renewing cursor hiding before waiting out the full timeout.
        let hide = hide && self.inbox.borrow().live(now);
        if let Some((r, h, t)) = self.last
            && (r, h) == (running, hide)
            && (!running || now.duration_since(t) < Duration::from_millis(420))
        {
            return Ok(());
        }
        self.bus.emit_signal(
            Some(KWIN),
            "/Pointer",
            SERVICE,
            "Status",
            Some(&(running, hide).to_variant()),
        )?;
        self.last = Some((running, hide, now));
        Ok(())
    }
    fn unload(&self) {
        let _ = call(
            &self.bus,
            "/Scripting",
            SCRIPT,
            "unloadScript",
            Some((ID,).to_variant()),
        );
    }
}
impl Drop for Bridge {
    fn drop(&mut self) {
        let _ = self.status(false, false);
        self.unload();
        if let Some(id) = self.registration.take() {
            let _ = self.bus.unregister_object(id);
        }
    }
}

struct Surface {
    output: WlOutput,
    layer: LayerSurface,
    configured: bool,
    painted: bool,
}
struct State {
    registry: RegistryState,
    outputs: OutputState,
    shm: Shm,
    surfaces: [Option<Surface>; 2],
}
impl ProvidesRegistryState for State {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState];
}
impl OutputHandler for State {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, output: WlOutput) {
        for slot in &mut self.surfaces {
            if slot.as_ref().is_some_and(|s| s.output == output) {
                *slot = None;
            }
        }
    }
}
impl ShmHandler for State {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}
impl LayerShellHandler for State {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        for slot in &mut self.surfaces {
            if slot.as_ref().is_some_and(|s| &s.layer == layer) {
                *slot = None;
            }
        }
    }
    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        layer: &LayerSurface,
        _: LayerSurfaceConfigure,
        _: u32,
    ) {
        if let Some(s) = self
            .surfaces
            .iter_mut()
            .flatten()
            .find(|s| &s.layer == layer)
        {
            s.configured = true;
        }
    }
}
impl CompositorHandler for State {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: i32,
    ) {
    }
    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: Transform,
    ) {
    }
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: u32) {}
    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: &WlOutput,
    ) {
    }
    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: &WlOutput,
    ) {
    }
}
delegate_compositor!(State);
delegate_registry!(State);
delegate_output!(State);
delegate_shm!(State);
delegate_layer!(State);

pub struct Plasma {
    bridge: Bridge,
    conn: Connection,
    queue: EventQueue<State>,
    state: State,
    compositor: CompositorState,
    shell: LayerShell,
    pool: SlotPool,
}
impl Plasma {
    pub fn new() -> Result<Self> {
        let conn = Connection::connect_to_env()?;
        let (globals, mut queue) = registry_queue_init(&conn)?;
        let qh = queue.handle();
        let compositor = CompositorState::bind(&globals, &qh)?;
        let shell =
            LayerShell::bind(&globals, &qh).context("Wayland layer-shell is unavailable")?;
        let shm = Shm::bind(&globals, &qh)?;
        let pool = SlotPool::new(512 * 512 * 4, &shm)?;
        let mut state = State {
            registry: RegistryState::new(&globals),
            outputs: OutputState::new(&globals, &qh),
            shm,
            surfaces: [None, None],
        };
        queue.roundtrip(&mut state)?;
        queue.roundtrip(&mut state)?;
        let bridge = Bridge::new()?;
        Ok(Self {
            bridge,
            conn,
            queue,
            state,
            compositor,
            shell,
            pool,
        })
    }
    fn output(&self, part: Part, point: Pt, settings: &Settings) -> Option<(WlOutput, Tile)> {
        for output in self.state.outputs.outputs() {
            let Some(info) = self.state.outputs.info(&output) else {
                continue;
            };
            let (x, y) = info.logical_position.unwrap_or(info.location);
            let Some((w, h)) = info.logical_size else {
                continue;
            };
            let origin = Pt(x.into(), y.into());
            let dims = Pt(w.into(), h.into());
            let p = point - origin;
            if p.0 >= 0. && p.1 >= 0. && p.0 < dims.0 && p.1 < dims.1 {
                return Some((
                    output,
                    part.tile(point, origin, dims, settings, info.scale_factor.clamp(1, 4)),
                ));
            }
        }
        None
    }
}
impl Desktop for Plasma {
    fn name(&self) -> &'static str {
        "Plasma Wayland"
    }
    fn poll(&mut self, track: &mut Track, s: &Settings, now: f64) -> Result<bool> {
        if let Some(guard) = self.queue.prepare_read()
            && let Err(err) = guard.read()
        {
            match err {
                wayland_client::backend::WaylandError::Io(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock => {}
                e => return Err(e.into()),
            }
        }
        self.queue.dispatch_pending(&mut self.state)?;
        let painted = self.state.surfaces[Part::Marker as usize]
            .as_ref()
            .is_some_and(|s| s.painted);
        self.bridge
            .status(s.enabled, painted && s.enabled && s.replace)?;
        let mut data = self.bridge.inbox.borrow_mut();
        if !s.enabled {
            data.events.clear();
            return Ok(false);
        }
        ensure!(
            data.received
                .unwrap_or(self.bridge.started)
                .max(self.bridge.started)
                .elapsed()
                < Duration::from_secs(3),
            "No response from Kotya’s KWin extension. The system pointer has been restored."
        );
        if !data.live(Instant::now()) {
            data.events.clear();
            return Ok(false);
        }
        for event in data.events.drain(..) {
            track.feed(event, now, s.sleep_after);
        }
        Ok(track.ready)
    }
    fn show(&mut self, track: &Track, pose: Pose, s: &Settings) -> Result<()> {
        for (i, part) in Part::ALL.into_iter().enumerate() {
            let Some(point) = part.anchor(track, s) else {
                self.state.surfaces[i] = None;
                continue;
            };
            let Some((output, tile)) = self.output(part, point, s) else {
                // A straight run can cross empty space between offset monitors.
                if part == Part::Cat && point != track.input.point {
                    self.state.surfaces[i] = None;
                    continue;
                }
                anyhow::bail!("KWin did not report a matching display for the pointer");
            };
            let slot = &mut self.state.surfaces[i];
            if slot.as_ref().is_none_or(|s| s.output != output) {
                let qh = self.queue.handle();
                let surface = self.compositor.create_surface(&qh);
                let empty = Region::new(&self.compositor)?;
                surface.set_input_region(Some(empty.wl_region()));
                let layer = self.shell.create_layer_surface(
                    &qh,
                    surface,
                    Layer::Overlay,
                    Some("kotya"),
                    Some(&output),
                );
                layer.set_anchor(Anchor::TOP | Anchor::LEFT);
                layer.set_keyboard_interactivity(KeyboardInteractivity::None);
                layer.set_exclusive_zone(-1);
                layer.set_size(tile.side as u32, tile.side as u32);
                layer.set_margin(tile.top, 0, 0, tile.left);
                layer.commit();
                *slot = Some(Surface {
                    output,
                    layer,
                    configured: false,
                    painted: false,
                });
            }
            let overlay = slot.as_mut().unwrap();
            if !overlay.configured {
                continue;
            }
            let layer = &overlay.layer;
            let n = tile.side * tile.scale;
            let (buffer, canvas) =
                self.pool
                    .create_buffer(n, n, n * 4, wl_shm::Format::Argb8888)?;
            canvas[..(n * n * 4) as usize].copy_from_slice(&tile.render(track, pose, s).data()?);
            layer.set_size(tile.side as u32, tile.side as u32);
            layer.set_margin(tile.top, 0, 0, tile.left);
            let surface = layer.wl_surface();
            surface.set_buffer_scale(tile.scale);
            surface.damage_buffer(0, 0, n, n);
            buffer.attach_to(surface)?;
            layer.commit();
            overlay.painted = true;
        }
        self.conn.flush()?;
        Ok(())
    }
    fn hide(&mut self) -> Result<()> {
        self.state.surfaces = [None, None];
        self.conn.flush()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_fresh_active_replies_allow_cursor_replacement() {
        let now = Instant::now();
        let mut inbox = Inbox {
            active: true,
            ..Default::default()
        };
        assert!(!inbox.live(now));
        inbox.received = Some(now);
        assert!(inbox.live(now));
        assert!(!inbox.live(now + LEASE));
        inbox.active = false;
        assert!(!inbox.live(now));
    }
}
