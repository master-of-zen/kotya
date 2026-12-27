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
#[cfg(target_os = "linux")]
use ksni::blocking::TrayMethods;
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

struct Runtime {
    view: ui::View,
    model: ui::Shared,
    overlay: Option<Box<dyn desktop::Desktop>>,
    track: Track,
    tray: Option<tray::Handle>,
    rx: mpsc::Receiver<Command>,
    volume: Arc<AtomicBool>,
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
        let model = ui::Model::new(settings);

        let overlay = if preview {
            None
        } else {
            match desktop::open() {
                Ok(driver) => {
                    model.borrow_mut().backend = driver.name().into();
                    model.borrow_mut().can_replace = driver.supports_replacement();
                    Some(driver)
                }
                Err(e) => {
                    eprintln!("Kotya: {e:#}");
                    model.borrow_mut().fault = Some(e.to_string());
                    None
                }
            }
        };
        let view = ui::View::build(app, &model);
        let (tx, rx) = mpsc::channel();
        #[cfg(target_os = "linux")]
        let tray = overlay
            .as_ref()
            .and_then(|_| (tray::Menu { settings, tx }).spawn().ok());
        #[cfg(target_os = "linux")]
        let has_tray = tray.is_some();
        #[cfg(windows)]
        let tray = (tray::Menu { settings, tx }).spawn(preview).ok();
        #[cfg(windows)]
        let has_tray = tray.as_ref().is_some_and(|t| t.has_icon);
        view.window.set_hide_on_close(overlay.is_some() && has_tray);
        let volume = if overlay.is_some() {
            sound::watch_volume()
        } else {
            Arc::default()
        };
        view.refresh(&model);
        Self {
            view,
            model,
            overlay,
            track: Track::default(),
            tray,
            rx,
            volume,
            preview,
            last_config: settings,
            save_at: None,
            last_sound: -3.,
            last_paint: -1.,
            last_ui: -1.,
        }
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
                Command::Show => self.view.window.present(),
                Command::Toggle => self.view.pause.set_active(!self.view.pause.is_active()),
                #[cfg(windows)]
                Command::Pause => self.view.pause.set_active(true),
                #[cfg(windows)]
                Command::Resume => self.view.pause.set_active(false),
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
                tray.update(|t| t.settings = cfg);
            }
            self.last_config = cfg;
        }
        if self.save_at.is_some_and(|at| now >= at) {
            self.save();
        }
        // Give the playground a single local pet while the pointer is inside it.
        if inside {
            cfg.enabled = false;
        }
        cfg.replace &= self.model.borrow().can_replace;
        let change = self.volume.swap(false, Ordering::Relaxed);
        let reaction = trigger.or_else(|| {
            (change && cfg.enabled && now - self.last_sound > 0.7).then_some(Action::Meow)
        });
        if let Err(e) = self.overlay_frame(now, &cfg, reaction) {
            self.overlay = None;
            self.model.borrow_mut().fault = Some(e.to_string());
            eprintln!("Kotya: {e:#}");
            self.view.window.present();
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
        if let Some(fault) = &m.fault {
            return format!("Preview only. {fault}\n");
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
        if data.borrow().is_none() {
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
