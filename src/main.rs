#![cfg_attr(windows, windows_subsystem = "windows")]

mod art;
mod desktop;
mod motion;
mod settings;
#[cfg_attr(windows, path = "sound_windows.rs")]
mod sound;
#[cfg_attr(windows, path = "tray_windows.rs")]
mod tray;
mod ui;

use crate::{motion::*, tray::Command};
use gtk::{gio, glib, prelude::*};
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

#[derive(Default)]
struct Recovery {
    failures: usize,
    next: Option<f64>,
}

impl Recovery {
    fn failed(&mut self, now: f64) {
        // A missing compositor may return. A permanently unsupported desktop
        // must not keep blocking the UI with connection attempts forever.
        const DELAYS: [f64; 6] = [0.5, 1., 2., 4., 8., 15.];
        self.next = DELAYS.get(self.failures).map(|delay| now + delay);
        self.failures += 1;
    }

    fn due(&mut self, now: f64, manual: bool) -> bool {
        if manual {
            *self = Self::default();
            return true;
        }
        self.next.is_some_and(|at| now >= at)
    }
}

struct Runtime {
    view: ui::View,
    model: ui::Shared,
    overlay: Option<Box<dyn desktop::Desktop>>,
    recovery: Recovery,
    track: Track,
    tray: Option<tray::Handle>,
    rx: mpsc::Receiver<Command>,
    volume: Option<Arc<AtomicBool>>,
    preview: bool,
    last_config: Settings,
    save_at: Option<f64>,
    last_sound: f64,
    last_paint: f64,
    last_ui: f64,
}
impl Runtime {
    fn start(app: &gtk::Application, preview: bool) -> Self {
        let settings = Settings::load();
        let model = ui::Model::new(settings, preview);

        let view = ui::View::build(app, &model);
        let (tx, rx) = mpsc::channel();
        #[cfg(target_os = "linux")]
        let tray = (!preview).then(|| (tray::Menu { settings, tx }).start());
        #[cfg(windows)]
        let tray = (tray::Menu { settings, tx }).spawn(preview).ok();
        let mut runtime = Self {
            view,
            model,
            overlay: None,
            recovery: Recovery::default(),
            track: Track::default(),
            tray,
            rx,
            volume: None,
            preview,
            last_config: settings,
            save_at: None,
            last_sound: -3.,
            last_paint: -1.,
            last_ui: -1.,
        };
        if !preview {
            runtime.connect();
        }
        runtime.view.refresh(&runtime.model);
        runtime
    }
    fn connect(&mut self) {
        match desktop::open() {
            Ok(driver) => {
                let mut model = self.model.borrow_mut();
                model.backend = driver.name().into();
                model.can_replace = driver.supports_replacement();
                model.fault = None;
                self.overlay = Some(driver);
                self.volume.get_or_insert_with(sound::watch_volume);
                let has_tray = self.tray.as_ref().is_some_and(|t| t.has_icon);
                self.view.window.set_hide_on_close(has_tray);
            }
            Err(e) => self.disconnected(e),
        }
    }
    fn disconnected(&mut self, error: anyhow::Error) {
        // Drop the old pointer lease and D-Bus registration before reopening.
        self.overlay = None;
        self.track = Track::default();
        self.last_paint = -1.;
        self.view.window.set_hide_on_close(false);
        let mut model = self.model.borrow_mut();
        self.recovery.failed(model.now());
        model.fault = Some(error.to_string());
        eprintln!("Kotya: {error:#}");
    }
    fn save(&mut self) {
        if !self.preview
            && let Err(e) = self.model.borrow().settings.save()
        {
            eprintln!("Could not save settings: {e}");
        }
        self.save_at = None;
    }
    fn overlay_frame(
        &mut self,
        now: f64,
        settings: &Settings,
        trigger: Option<Action>,
    ) -> anyhow::Result<()> {
        let Some(overlay) = &mut self.overlay else {
            return Ok(());
        };
        let old_point = self.track.input.point;
        if !overlay.poll(&mut self.track, settings, now)? {
            self.track = Track::default();
            self.last_paint = -1.;
            return overlay.hide();
        }
        if let Some(action) = trigger {
            self.track.play(action, now);
        }
        let pose = self.track.advance(now, settings);
        self.model.borrow_mut().current = pose.action;
        let marker_moved = settings.replace && self.track.input.point != old_point;
        if marker_moved || now - self.last_paint >= 0.06 || !self.track.resting(now) {
            overlay.show(&self.track, pose, settings)?;
            // Opening KWin's script can succeed even if it never responds.
            // Only a live frame resets the retry budget.
            self.recovery = Recovery::default();
            if !overlay.supports_replacement() && self.model.borrow().can_replace {
                let mut model = self.model.borrow_mut();
                model.can_replace = false;
                model.backend = overlay.name().into();
            }
            self.last_paint = now;
        }
        Ok(())
    }
    fn tick(&mut self, app: &gtk::Application) {
        while let Ok(cmd) = self.rx.try_recv() {
            match cmd {
                #[cfg(target_os = "linux")]
                Command::Registered(ready) => {
                    if let Some(tray) = &mut self.tray {
                        tray.has_icon = ready;
                    }
                    self.view
                        .window
                        .set_hide_on_close(ready && self.overlay.is_some());
                    if !ready {
                        self.tray = None;
                        if !self.view.window.is_visible() {
                            self.view.window.present();
                        }
                    }
                }
                Command::Show => {
                    self.model.borrow_mut().retry = true;
                    self.view.window.present();
                }
                Command::Toggle => self.view.pause.set_active(!self.view.pause.is_active()),
                #[cfg(windows)]
                Command::Pause => self.view.pause.set_active(true),
                #[cfg(windows)]
                Command::Resume => {
                    self.view.pause.set_active(false);
                    self.model.borrow_mut().retry = true;
                }
                #[cfg(windows)]
                Command::Menu => {
                    // The native menu runs its own loop, blocking the marker
                    // animation. Give the pointer back until the menu closes.
                    if let Some(desktop) = &mut self.overlay
                        && desktop.hide().is_err()
                    {
                        continue;
                    }
                    if let Some(tray) = &self.tray {
                        tray.popup();
                    }
                    self.last_paint = -1.;
                }
                Command::Sound => self.view.sound.set_active(!self.view.sound.is_active()),
                Command::Quit => app.quit(),
            }
        }
        let (now, mut cfg, trigger, inside) = {
            let mut m = self.model.borrow_mut();
            m.tick();
            (m.now(), m.settings, m.trigger.take(), m.in_stage)
        };
        if cfg != self.last_config {
            self.save_at = Some(now + 0.25);
            let old = self.last_config;
            if (old.look(), old.sound, old.enabled) != (cfg.look(), cfg.sound, cfg.enabled)
                && let Some(tray) = &self.tray
            {
                #[cfg(target_os = "linux")]
                tray.update(cfg);
                #[cfg(windows)]
                tray.update(|t| t.settings = cfg);
            }
            self.last_config = cfg;
        }
        if self.save_at.is_some_and(|at| now >= at) {
            self.save();
        }
        let manual = std::mem::take(&mut self.model.borrow_mut().retry);
        if !self.preview && self.overlay.is_none() && cfg.enabled && self.recovery.due(now, manual)
        {
            self.connect();
        }
        // Give the playground a single local pet while the pointer is inside it.
        if inside {
            cfg.enabled = false;
        }
        cfg.replace &= self.model.borrow().can_replace;
        let change = self
            .volume
            .as_ref()
            .is_some_and(|v| v.swap(false, Ordering::Relaxed));
        let reaction = trigger.or_else(|| {
            (change && cfg.enabled && now - self.last_sound > 0.7).then_some(Action::Meow)
        });
        if let Err(e) = self.overlay_frame(now, &cfg, reaction) {
            self.disconnected(e);
        }
        let clip = self
            .track
            .sound
            .take()
            .or(self.model.borrow_mut().take_sound());
        if let Some(a) = clip
            && now - self.last_sound > 0.7
        {
            self.last_sound = now;
            if cfg.sound {
                sound::play(a, cfg.volume);
            }
        }
        if self.view.window.is_visible() && (inside || now - self.last_ui >= 1. / 32.) {
            self.view.refresh(&self.model);
            self.last_ui = now;
        }
        #[cfg(windows)]
        if let Some(tray) = &self.tray {
            tray.set_status(&self.status());
        }
    }
    fn status(&self) -> String {
        let m = self.model.borrow();
        if m.settings.enabled
            && let Some(fault) = &m.fault
        {
            return format!("Desktop offline. {fault}\n");
        }
        let mode = if self.preview {
            "Playground"
        } else if !m.settings.enabled {
            "Paused"
        } else if m.in_stage {
            "Playground"
        } else if !self.track.ready {
            "Starting"
        } else if m.settings.replace && m.can_replace {
            "Cat cursor"
        } else {
            "Companion"
        };
        let action = if self.preview || m.in_stage {
            m.stage_pose.action
        } else {
            m.current
        };
        format!(
            "{} · {} · {} · {} · {} · {} · {}\n",
            m.backend,
            mode,
            m.settings.movement.name(),
            m.settings.coat.name(),
            m.settings.face.name(),
            if m.settings.replace && (m.can_replace || m.in_stage) {
                m.settings.cursor_style.name()
            } else {
                "System"
            },
            action.name()
        )
    }
}

fn main() -> glib::ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    #[cfg(windows)]
    if !args.is_empty() {
        tray::attach_console();
    }
    if args.iter().any(|v| v == "-h" || v == "--help") {
        println!(
            "Kotya — animated cat cursor\n\n  kotya                 Start or show settings\n  kotya --tray          Start in the tray if available\n  kotya --preview       Playground only, no desktop integration\n  kotya --pause         Restore the normal cursor\n  kotya --resume        Enable the cat\n  kotya --toggle        Toggle the cat\n  kotya --status        Show current mode and animation\n  kotya --quit          Stop Kotya and restore the pointer"
        );
        return glib::ExitCode::SUCCESS;
    }
    if args.iter().any(|v| {
        !matches!(
            v.as_str(),
            "--preview" | "--tray" | "--pause" | "--resume" | "--toggle" | "--status" | "--quit"
        )
    }) {
        eprintln!("Unknown option. See kotya --help");
        return glib::ExitCode::FAILURE;
    }
    let preview = args.iter().any(|v| v == "--preview");
    #[cfg(windows)]
    match tray::forward(&args) {
        Ok(true) => return glib::ExitCode::SUCCESS,
        Ok(false) => {
            // The canvas uses Cairo already. This also works on remote
            // desktops that cannot present a hardware-accelerated surface.
            let _ = glib::setenv("GSK_RENDERER", "cairo", false);
        }
        Err(e) => {
            eprintln!("Kotya: {e:#}");
            return glib::ExitCode::FAILURE;
        }
    }
    glib::set_application_name("Kotya");
    let app = gtk::Application::builder()
        .application_id(if preview {
            "org.kotya.Preview"
        } else {
            "org.kotya.Cursor"
        })
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    app.set_accels_for_action("app.quit", &["<Control>q"]);
    let quit = gio::SimpleAction::new("quit", None);
    let weak = app.downgrade();
    quit.connect_activate(move |_, _| {
        if let Some(a) = weak.upgrade() {
            a.quit();
        }
    });
    app.add_action(&quit);
    let state: Rc<RefCell<Option<Runtime>>> = Rc::default();
    let data = state.clone();
    app.connect_activate(move |_| {
        if let Some(rt) = data.borrow().as_ref() {
            rt.model.borrow_mut().retry = true;
            rt.view.window.present();
        }
    });
    let data = state.clone();
    app.connect_command_line(move |app, line| {
        let args = line.arguments();
        let has = |flag: &str| args.iter().any(|v| v == flag);
        if has("--quit") {
            app.quit();
            return glib::ExitCode::SUCCESS;
        }
        if has("--status") {
            line.print_literal(
                &data
                    .borrow()
                    .as_ref()
                    .map_or_else(|| "Kotya is stopped.\n".into(), Runtime::status),
            );
            return glib::ExitCode::SUCCESS;
        }
        let running = data.borrow().is_some();
        if !running {
            let runtime = Runtime::start(app, preview);
            *data.borrow_mut() = Some(runtime);
            let weak = Rc::downgrade(&data);
            let a = app.downgrade();
            glib::timeout_add_local(Duration::from_millis(12), move || {
                if let (Some(st), Some(app)) = (weak.upgrade(), a.upgrade())
                    && let Some(runtime) = st.borrow_mut().as_mut()
                {
                    runtime.tick(&app);
                    return glib::ControlFlow::Continue;
                }
                glib::ControlFlow::Break
            });
        }
        let state = data.borrow();
        let rt = state.as_ref().unwrap();
        if running && !has("--pause") {
            rt.model.borrow_mut().retry = true;
        }
        if has("--pause") {
            rt.view.pause.set_active(true);
        } else if has("--resume") {
            rt.view.pause.set_active(false);
        } else if has("--toggle") {
            rt.view.pause.set_active(!rt.view.pause.is_active());
        } else if !has("--tray") {
            rt.view.window.present();
        }
        if !rt.view.window.hides_on_close() && !rt.view.window.is_visible() {
            #[cfg(target_os = "linux")]
            if !running && rt.tray.is_some() && rt.overlay.is_some() {
                // Leave time for tray registration, with a visible fallback
                // if the panel is present but never answers.
                let window = rt.view.window.downgrade();
                glib::timeout_add_local_once(Duration::from_secs(2), move || {
                    if let Some(window) = window.upgrade()
                        && !window.hides_on_close()
                        && !window.is_visible()
                    {
                        window.present();
                    }
                });
                return glib::ExitCode::SUCCESS;
            }
            rt.view.window.present();
        }
        glib::ExitCode::SUCCESS
    });
    let data = state.clone();
    app.connect_shutdown(move |_| {
        if let Some(mut rt) = data.borrow_mut().take() {
            rt.overlay.take();
            if rt.save_at.is_some() || rt.last_config != rt.model.borrow().settings {
                rt.save();
            }
        }
    });
    app.run()
}

#[cfg(test)]
mod tests {
    use super::Recovery;

    #[test]
    fn retries_back_off_and_manual_recovery_stays_available() {
        let mut recovery = Recovery::default();
        let mut now = 0.;
        for delay in [0.5, 1., 2., 4., 8., 15.] {
            recovery.failed(now);
            now += delay;
            assert!(!recovery.due(now - 0.01, false));
            assert!(recovery.due(now, false));
        }
        recovery.failed(now);
        assert!(!recovery.due(now + 3600., false));
        assert!(recovery.due(now, true));
        recovery.failed(now);
        assert!(recovery.due(now + 0.5, false));
        recovery.failed(now + 0.5);
        assert!(recovery.due(now + 0.6, true));
    }
}
