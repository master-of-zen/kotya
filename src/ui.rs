use crate::{art, motion::*, sound};
use gtk::{
    Align,
    Orientation::{Horizontal, Vertical},
    gdk, glib,
    prelude::*,
};
use std::{
    cell::RefCell,
    f64::consts::{PI, TAU},
    rc::Rc,
    time::Instant,
};

pub type Shared = Rc<RefCell<Model>>;
pub struct Model {
    pub settings: Settings,
    pub started: Instant,
    pub trigger: Option<Action>,
    pub in_stage: bool,
    track: Track,
    pub stage_pose: Pose,
    stage_pos: Option<Pt>,
    yarn_pos: Option<Pt>,
    action: Action,
    phase: f64,
    running: bool,
    speed: f64,
    direction: usize,
    bones: bool,
    last: f64,
    pub backend: String,
    pub can_replace: bool,
    pub fault: Option<String>,
    pub retry: bool,
    pub current: Action,
}
impl Model {
    pub fn new(settings: Settings, preview: bool) -> Shared {
        Rc::new(RefCell::new(Self {
            settings,
            started: Instant::now(),
            trigger: None,
            in_stage: false,
            track: Track::default(),
            stage_pose: Pose::new(Action::Idle, 0., -0.59),
            stage_pos: None,
            yarn_pos: None,
            action: Action::Walk,
            phase: 0.,
            running: true,
            speed: 1.,
            direction: 1,
            bones: false,
            last: 0.,
            backend: String::from(if preview { "Preview" } else { "Desktop" }),
            can_replace: true,
            fault: None,
            retry: false,
            current: Action::Idle,
        }))
    }
    pub fn take_sound(&mut self) -> Option<Action> {
        self.track.sound.take()
    }
    pub fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }
    fn preview(&mut self, a: Action) {
        self.track.play(a, self.now());
        self.stage_pos = None;
        self.trigger = Some(a);
    }
    fn select(&mut self, a: Action) {
        self.action = a;
        self.phase = 0.;
        self.running = true;
    }
    fn stage_input(&mut self, point: Pt, mask: i32, wheel: i32) {
        self.in_stage = true;
        let buttons = if mask < 0 {
            self.track.input.buttons
        } else {
            mask
        };
        if buttons & 1 == 0
            && self.track.input.buttons & 1 != 0
            && self.stage_pose.action == Action::Yarn
        {
            self.yarn_pos = Some(point);
        }
        self.track.feed(
            Sample {
                point,
                buttons,
                wheel,
                busy: false,
            },
            self.now(),
            self.settings.sleep_after,
        );
    }
    pub fn tick(&mut self) {
        let now = self.now();
        let dt = (now - self.last).min(0.08);
        self.last = now;
        if self.running {
            self.phase = (self.phase + dt * self.speed / self.action.duration()).fract();
        }
        if !self.track.ready {
            self.track
                .feed(Sample::default(), now, self.settings.sleep_after);
        }
        let style = match self.settings.movement {
            Movement::Pull => Settings {
                size: 130.,
                replace: false,
                ..self.settings
            },
            Movement::Chase => self.settings,
        };
        self.stage_pose = self.track.advance(now, &style);
        if self.in_stage {
            self.stage_pos = Some(self.track.position);
        } else {
            self.stage_pos = None;
            if matches!(
                self.stage_pose.body().0,
                Action::Idle | Action::Walk | Action::Run | Action::Yarn
            ) {
                self.stage_pose.yaw = -0.63;
            }
        }
    }
}

fn row(spacing: i32) -> gtk::Box {
    gtk::Box::new(Horizontal, spacing)
}
fn pair() -> gtk::Box {
    let pair = row(15);
    pair.set_homogeneous(true);
    pair
}
fn column(spacing: i32) -> gtk::Box {
    gtk::Box::new(Vertical, spacing)
}
fn label(text: &str, class: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.add_css_class(class);
    l.set_xalign(0.);
    l
}
fn button(text: &str, class: &str) -> gtk::Button {
    let b = gtk::Button::with_label(text);
    b.add_css_class(class);
    b.set_cursor_from_name(Some("pointer"));
    b
}
fn drawing(w: i32, h: i32) -> gtk::DrawingArea {
    gtk::DrawingArea::builder()
        .content_width(w)
        .content_height(h)
        .build()
}
fn spread(w: &impl IsA<gtk::Widget>) {
    w.set_hexpand(true);
    w.set_halign(Align::Fill);
}
fn inset(w: &impl IsA<gtk::Widget>, v: i32) {
    w.set_margin_top(v);
    w.set_margin_bottom(v);
    w.set_margin_start(v);
    w.set_margin_end(v);
}
fn field(name: &str, widget: &impl IsA<gtk::Widget>) -> gtk::Box {
    let line = row(8);
    let l = label(name, "field");
    spread(&l);
    widget.set_valign(Align::Center);
    line.append(&l);
    line.append(widget);
    line
}
fn tool(icon: &str, tip: &str) -> gtk::Button {
    let b = gtk::Button::from_icon_name(icon);
    b.add_css_class("soft");
    b.set_tooltip_text(Some(tip));
    b
}

// GTK caches each DrawingArea separately, including children of hidden pages.
fn redraw_thumbnails(widget: &gtk::Widget) {
    if widget.is::<gtk::DrawingArea>() {
        widget.queue_draw();
    }
    let mut child = widget.first_child();
    while let Some(c) = child {
        redraw_thumbnails(&c);
        child = c.next_sibling();
    }
}

pub struct View {
    pub window: gtk::ApplicationWindow,
    pub pause: gtk::ToggleButton,
    retry: gtk::Button,
    pub sound: gtk::Switch,
    pause_label: gtk::Label,
    pause_icon: gtk::Image,
    status: gtk::Label,
    message: gtk::Label,
    stage: gtk::DrawingArea,
    lab: gtk::DrawingArea,
    frame: gtk::Label,
    play: gtk::Button,
    stack: gtk::Stack,
}

impl View {
    pub fn refresh(&self, m: &Shared) {
        let m = m.borrow();
        let enabled = m.settings.enabled;
        let failed = m.fault.is_some();
        let paused = if enabled { "Pause" } else { "Resume" };
        if self.pause_label.text() != paused {
            self.pause_label.set_text(paused);
            self.pause_icon.set_icon_name(Some(if enabled {
                "media-playback-pause-symbolic"
            } else {
                "media-playback-start-symbolic"
            }));
        }
        let preview = m.backend == "Preview";
        self.pause.set_visible(!preview);
        self.retry.set_visible(failed && enabled);
        let state = if preview {
            "Preview"
        } else if !enabled {
            "Paused"
        } else if failed {
            "Desktop offline"
        } else {
            m.backend.as_str()
        };
        let dot = if cfg!(windows) { "•" } else { "●" };
        let status = format!("{dot}  {state}");
        if self.status.text() != status {
            self.status.set_text(&status);
            self.status
                .set_css_classes(&[if (!enabled && !preview) || failed {
                    "warn"
                } else {
                    "status"
                }]);
        }
        let message = m.fault.as_deref().unwrap_or(if preview {
            "The desktop pointer stays unchanged."
        } else if enabled && m.settings.replace && !m.can_replace {
            "Using the system pointer. Custom styles work in the playground."
        } else if enabled && m.settings.replace {
            match m.settings.cursor_style {
                CursorStyle::Dot => "The gold dot marks your click.",
                CursorStyle::Arrow => "Click with the tip of the arrow.",
                CursorStyle::Ring => "Click in the center of the ring.",
                CursorStyle::Crosshair => "Aim with the center dot.",
                CursorStyle::Paw => "Click with the center of the paw.",
                CursorStyle::Heart => "Click with the center of the heart.",
            }
        } else if !enabled {
            "The desktop cat is resting."
        } else {
            "Move, click or scroll to play."
        });
        if self.message.text() != message {
            self.message.set_text(message);
            self.message.set_tooltip_text(Some(message));
        }
        if self.window.is_visible() {
            match self.stack.visible_child_name().as_deref() {
                Some("play") => self.stage.queue_draw(),
                Some("lab") => {
                    self.lab.queue_draw();
                    let f = format!(
                        "{} / {}",
                        (m.phase * m.action.frames() as f64 + 1e-7) as usize + 1,
                        m.action.frames()
                    );
                    if self.frame.text() != f {
                        self.frame.set_text(&f);
                    }
                    let icon = if m.running {
                        "media-playback-pause-symbolic"
                    } else {
                        "media-playback-start-symbolic"
                    };
                    if self.play.icon_name().as_deref() != Some(icon) {
                        self.play.set_icon_name(icon);
                    }
                }
                _ => {}
            }
        }
    }
    pub fn build(app: &gtk::Application, m: &Shared) -> Self {
        let provider = gtk::CssProvider::new();
        provider.load_from_data(include_str!("style.css"));
        gtk::style_context_add_provider_for_display(
            &gdk::Display::default().unwrap(),
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
        );
        let window = gtk::ApplicationWindow::builder()
            .application(app)
            .title("Kotya")
            .default_width(818)
            .default_height(608)
            .build();
        window.add_css_class("kotya");
        window.set_icon_name(Some("org.kotya.Cursor"));
        let header = gtk::HeaderBar::new();
        let logo = drawing(35, 36);
        logo.set_draw_func(|_, c, _, _| art::portrait(c, Pt(17.5, 18.), 36., Look::default()));
        let brand = row(5);
        brand.append(&logo);
        brand.append(&label("Kotya", "brand"));
        header.pack_start(&brand);
        let stack = gtk::Stack::new();
        stack.set_transition_type(gtk::StackTransitionType::Crossfade);
        stack.set_transition_duration(130);
        let nav = row(2);
        nav.add_css_class("tabs");
        nav.set_valign(Align::Center);
        let mut tabs: Vec<gtk::ToggleButton> = vec![];
        for (page, text) in [
            ("play", "Playground"),
            ("sheet", "Sprite sheet"),
            ("lab", "Mechanism"),
        ] {
            let tab = gtk::ToggleButton::with_label(text);
            tab.set_group(tabs.first());
            nav.append(&tab);
            let stack = stack.clone();
            let m = m.clone();
            tab.connect_toggled(move |b| {
                if b.is_active() {
                    m.borrow_mut().in_stage = false;
                    stack.set_visible_child_name(page);
                    stack.queue_draw();
                }
            });
            tabs.push(tab);
        }
        header.set_title_widget(Some(&nav));
        let pause = gtk::ToggleButton::new();
        pause.add_css_class("primary");
        pause.set_valign(Align::Center);
        let pause_label = gtk::Label::new(Some("Pause"));
        let pause_icon = gtk::Image::from_icon_name("media-playback-pause-symbolic");
        let inner = row(6);
        inner.append(&pause_icon);
        inner.append(&pause_label);
        pause.set_child(Some(&inner));
        pause.set_active(!m.borrow().settings.enabled);
        {
            let m = m.clone();
            pause.connect_toggled(move |b| {
                let mut m = m.borrow_mut();
                m.settings.enabled = !b.is_active();
                m.retry = m.settings.enabled;
            });
        }
        header.pack_end(&pause);
        window.set_titlebar(Some(&header));
        let root = column(14);
        root.add_css_class("root");
        inset(&root, 20);
        root.set_margin_bottom(12);
        stack.set_vexpand(true);
        root.append(&stack);
        let play_page = row(18);
        let left = column(10);
        spread(&left);
        let stage = make_stage(m, false);
        left.append(&stage);
        left.append(&gestures(m));
        play_page.append(&left);
        let (controls, sound) = settings(m, &stack);
        play_page.append(&controls);
        stack.add_named(&play_page, Some("play"));
        let (lab_page, lab, play, frame, choices) = mechanism(m);
        stack.add_named(&lab_page, Some("lab"));
        let gallery = sheet(m, &tabs[2], &choices);
        stack.add_named(&gallery, Some("sheet"));
        tabs[0].set_active(true);
        let footer = row(18);
        footer.add_css_class("footer");
        let status = label("", "status");
        let message = label("", "minor");
        spread(&message);
        message.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let retry = button("Retry", "primary");
        {
            let m = m.clone();
            retry.connect_clicked(move |_| m.borrow_mut().retry = true);
        }
        let quit = button("Quit Kotya", "quiet");
        let a = app.clone();
        quit.connect_clicked(move |_| a.quit());
        footer.append(&status);
        footer.append(&message);
        footer.append(&retry);
        footer.append(&quit);
        root.append(&footer);
        window.set_child(Some(&root));
        Self {
            window,
            pause,
            retry,
            sound,
            pause_label,
            pause_icon,
            status,
            message,
            stage,
            lab,
            frame,
            play,
            stack,
        }
    }
}

fn slider(
    name: &str,
    min: f64,
    max: f64,
    value: f64,
    unit: &'static str,
    set: impl Fn(f64) + 'static,
) -> gtk::Box {
    let v = column(4);
    let text = label(&format!("{value:.0}{unit}"), "value");
    v.append(&field(name, &text));
    let scale = gtk::Scale::with_range(Horizontal, min, max, 1.);
    scale.update_property(&[gtk::accessible::Property::Label(name)]);
    scale.set_round_digits(0);
    scale.set_value(value);
    scale.set_draw_value(false);
    scale.connect_value_changed(move |s| {
        text.set_text(&format!("{:.0}{unit}", s.value()));
        set(s.value());
    });
    v.append(&scale);
    v
}

fn preset_grid<T: Copy + PartialEq + 'static, const N: usize>(
    m: &Shared,
    stack: &gtk::Stack,
    choices: [T; N],
    current: T,
    name: fn(T) -> &'static str,
    select: fn(&mut Settings, T),
    draw: fn(&cairo::Context, Pt, &Settings),
) -> gtk::Box {
    // Each row fills the panel, even when the second has one fewer choice.
    let grid = column(7);
    let rows = [row(7), row(7)];
    for line in &rows {
        line.set_homogeneous(true);
        grid.append(line);
    }
    let columns = N.div_ceil(rows.len());
    let mut group = None;
    for (i, value) in choices.into_iter().enumerate() {
        let b = gtk::ToggleButton::new();
        b.add_css_class("preset");
        b.set_group(group.as_ref());
        b.set_active(current == value);
        b.set_cursor_from_name(Some("pointer"));
        b.set_tooltip_text(Some(name(value)));
        let content = column(1);
        let pic = drawing(43, 38);
        let model = m.clone();
        pic.set_draw_func(move |_, c, w, h| {
            // Show each choice paired with the other currently selected trait.
            let mut preview = model.borrow().settings;
            select(&mut preview, value);
            draw(c, Pt(w as f64 / 2., h as f64 / 2.), &preview)
        });
        content.append(&pic);
        content.append(&gtk::Label::new(Some(name(value))));
        b.set_child(Some(&content));
        rows[i / columns].append(&b);
        let model = m.clone();
        let stack = stack.downgrade();
        b.connect_toggled(move |b| {
            if b.is_active() {
                let mut m = model.borrow_mut();
                select(&mut m.settings, value);
                // Wake the playground preview without sending a desktop action.
                if !m.in_stage {
                    m.track = Track::default();
                }
                if let Some(stack) = stack.upgrade() {
                    redraw_thumbnails(stack.upcast_ref());
                }
            }
        });
        group.get_or_insert(b);
    }
    grid
}

fn settings(m: &Shared, stack: &gtk::Stack) -> (gtk::Box, gtk::Switch) {
    let panel = column(8);
    panel.add_css_class("panel");
    panel.set_width_request(227);
    let config = m.borrow().settings;
    let presets = gtk::Stack::new();
    let portrait =
        |c: &cairo::Context, center: Pt, s: &Settings| art::portrait(c, center, 39., s.look());
    let coats = preset_grid(
        m,
        stack,
        Coat::ALL,
        config.coat,
        Coat::name,
        |s, coat| s.coat = coat,
        portrait,
    );
    let faces = preset_grid(
        m,
        stack,
        Face::ALL,
        config.face,
        Face::name,
        |s, face| s.face = face,
        portrait,
    );
    let cursors = preset_grid(
        m,
        stack,
        CursorStyle::ALL,
        config.cursor_style,
        CursorStyle::name,
        |s, style| s.cursor_style = style,
        |c, center, s| art::cursor::preview(c, center, s.cursor_style),
    );
    presets.add_titled(&coats, Some("coat"), "Coat");
    presets.add_titled(&faces, Some("face"), "Face");
    presets.add_titled(&cursors, Some("cursor"), "Cursor");
    let picker = gtk::StackSwitcher::new();
    picker.set_stack(Some(&presets));
    picker.remove_css_class("linked");
    picker.add_css_class("tabs");
    picker.set_cursor_from_name(Some("pointer"));
    panel.append(&picker);
    panel.append(&presets);
    let turn = gtk::Stack::new();
    turn.set_tooltip_text(Some(
        "How quickly Kotya faces a new direction. Each mode remembers its own speed. 100% turns instantly.",
    ));
    let model = m.clone();
    let chase = slider(
        "Chase speed",
        Settings::MIN_CHASE_SPEED,
        Settings::MAX_CHASE_SPEED,
        config.chase_speed,
        "%",
        move |v| model.borrow_mut().settings.chase_speed = v,
    );
    chase.set_tooltip_text(Some(
        "How fast Kotya runs in Chase mode. 100% is the usual pace.",
    ));
    let modes = row(0);
    modes.add_css_class("tabs");
    modes.set_homogeneous(true);
    let mut first = None;
    for (mode, speed, tip) in [
        (
            Movement::Pull,
            config.pull_turn_speed,
            "Stay close as the cursor pulls Kotya along",
        ),
        (
            Movement::Chase,
            config.chase_turn_speed,
            "Run after the cursor and pounce at the end of a long chase",
        ),
    ] {
        let model = m.clone();
        let steering = slider(
            "Turn speed",
            Settings::MIN_TURN_SPEED,
            Settings::MAX_TURN_SPEED,
            speed,
            "%",
            move |v| {
                let mut m = model.borrow_mut();
                match mode {
                    Movement::Pull => m.settings.pull_turn_speed = v,
                    Movement::Chase => m.settings.chase_turn_speed = v,
                }
            },
        );
        turn.add_named(&steering, Some(mode.name()));
        let choice = gtk::ToggleButton::with_label(mode.name());
        choice.set_group(first.as_ref());
        choice.set_active(mode == config.movement);
        choice.set_tooltip_text(Some(tip));
        choice.set_cursor_from_name(Some("pointer"));
        let model = m.clone();
        let turn = turn.clone();
        let chase = chase.clone();
        choice.connect_toggled(move |b| {
            if b.is_active() {
                model.borrow_mut().settings.movement = mode;
                turn.set_visible_child_name(mode.name());
                chase.set_sensitive(mode == Movement::Chase);
            }
        });
        modes.append(&choice);
        first.get_or_insert(choice);
    }
    panel.append(&field("Movement", &modes));
    turn.set_visible_child_name(config.movement.name());
    chase.set_sensitive(config.movement == Movement::Chase);
    let speeds = pair();
    speeds.append(&turn);
    speeds.append(&chase);
    panel.append(&speeds);
    let dimensions = pair();
    let model = m.clone();
    dimensions.append(&slider(
        "Cat size",
        28.,
        112.,
        config.size,
        " px",
        move |v| model.borrow_mut().settings.size = v,
    ));
    let model = m.clone();
    let cursor_size = slider(
        "Cursor size",
        Settings::MIN_CURSOR_SIZE,
        Settings::MAX_CURSOR_SIZE,
        config.cursor_size,
        "%",
        move |v| model.borrow_mut().settings.cursor_size = v,
    );
    cursor_size.set_sensitive(config.replace);
    cursor_size.set_tooltip_text(Some(
        "Resize the custom pointer. 100% is its original size.",
    ));
    dimensions.append(&cursor_size);
    panel.append(&dimensions);
    let spacing = pair();
    let model = m.clone();
    spacing.append(&slider(
        "Nap after",
        6.,
        60.,
        config.sleep_after,
        " s",
        move |v| model.borrow_mut().settings.sleep_after = v,
    ));
    let model = m.clone();
    let gap = slider(
        "Cursor gap",
        Settings::MIN_GAP,
        Settings::MAX_GAP,
        config.gap,
        "%",
        move |v| model.borrow_mut().settings.gap = v,
    );
    gap.set_tooltip_text(Some(
        "Leave a small gap for a toe tap. Wider gaps keep the same short paw stroke.",
    ));
    spacing.append(&gap);
    panel.append(&spacing);
    panel.append(&gtk::Separator::new(Horizontal));
    let replace = gtk::Switch::new();
    replace.set_tooltip_text(Some(
        "Use the style selected under Cursor. Turn off to keep the system pointer.",
    ));
    replace.set_active(config.replace);
    let model = m.clone();
    replace.connect_active_notify(move |sw| {
        model.borrow_mut().settings.replace = sw.is_active();
        cursor_size.set_sensitive(sw.is_active());
    });
    let other = row(18);
    let switches = column(8);
    switches.append(&field("Replace pointer", &replace));
    let sound = gtk::Switch::new();
    sound.set_active(config.sound);
    switches.append(&field("Cat sounds", &sound));
    other.append(&switches);
    let model = m.clone();
    let volume = slider("Volume", 0., 100., config.volume * 100., "%", move |v| {
        model.borrow_mut().settings.volume = v / 100.
    });
    spread(&volume);
    volume.set_valign(Align::Center);
    volume.set_sensitive(config.sound);
    other.append(&volume);
    panel.append(&other);
    let model = m.clone();
    sound.connect_active_notify(move |s| {
        let mut m = model.borrow_mut();
        m.settings.sound = s.is_active();
        volume.set_sensitive(s.is_active());
        if s.is_active() {
            sound::play(Action::Meow, m.settings.volume);
        }
    });
    (panel, sound)
}

fn gestures(m: &Shared) -> gtk::Grid {
    use Action::*;
    let grid = gtk::Grid::builder()
        .column_homogeneous(true)
        .row_spacing(0)
        .column_spacing(3)
        .build();
    for (i, (a, text, tip)) in [
        (Left, "Left click", "Tap the pointer with the left paw"),
        (Right, "Right click", "Tap the pointer with the right paw"),
        (
            Both,
            "Middle click",
            "Tap the pointer with both paws together",
        ),
        (Yarn, "Drag", "Hold left and move"),
        (Roll, "Scroll", "Roll with the wheel"),
        (Purr, "Purr", "Shake gently"),
        (Tumble, "Tumble", "Shake quickly"),
        (Meow, "Meow", "Change the output volume"),
        (Stretch, "Stretch", "Wait a few seconds"),
        (Nap, "Sleep", "Leave the pointer still"),
    ]
    .into_iter()
    .enumerate()
    {
        let b = gtk::Button::new();
        b.add_css_class("demo");
        b.set_tooltip_text(Some(tip));
        let content = column(0);
        let pic = drawing(62, 58);
        let model = m.clone();
        pic.set_draw_func(move |_, c, w, h| {
            let yaw = if a.is_tap() || a == Meow {
                0.
            } else if a == Purr {
                2.6
            } else {
                -0.95
            };
            let phase = if a == Roll { 0.31 } else { 0.48 };
            let y = if a.is_tap() {
                -5.
            } else if a == Meow {
                7.
            } else if a == Purr {
                4.
            } else {
                0.
            };
            art::draw_cat(
                c,
                Pt(w as f64 / 2., h as f64 / 2. + y + 2.),
                if a.is_tap() || a == Meow { 36. } else { 42. },
                model.borrow().settings.look(),
                Pose::new(a, phase, yaw),
                false,
                None,
            );
        });
        content.append(&pic);
        content.append(&gtk::Label::new(Some(text)));
        b.set_child(Some(&content));
        let model = m.clone();
        b.connect_clicked(move |_| model.borrow_mut().preview(a));
        grid.attach(&b, i as i32 % 5, i as i32 / 5, 1, 1);
    }
    grid
}

fn stage_background(c: &cairo::Context, w: f64, h: f64, lab: bool) {
    let r = 19.;
    for (i, (x, y)) in [(w - r, r), (w - r, h - r), (r, h - r), (r, r)]
        .into_iter()
        .enumerate()
    {
        let a = (i as f64 - 1.) * PI / 2.;
        c.arc(x, y, r, a, a + PI / 2.);
    }
    c.close_path();
    c.clip();
    art::color(c, if lab { 0xe8e9ee } else { 0xe9e6f8 }, 1.);
    c.paint().unwrap();
    for y in (12..h as usize).step_by(24) {
        for x in (12..w as usize).step_by(24) {
            c.new_sub_path();
            c.arc(x as f64, y as f64, 0.85, 0., TAU);
        }
    }
    art::color(c, 0x665483, 0.16);
    c.fill().unwrap();
    c.save().unwrap();
    c.translate(w * 0.5, h * 0.696);
    c.scale(1., 0.25);
    c.arc(0., 0., (w * 0.32).min(h * 0.49), 0., TAU);
    art::color(c, if lab { 0xd5d6dd } else { 0xd9d4ec }, 1.);
    c.fill().unwrap();
    c.restore().unwrap();
}
fn make_stage(m: &Shared, lab: bool) -> gtk::DrawingArea {
    let stage = drawing(382, 262);
    stage.set_vexpand(true);
    spread(&stage);
    let model = m.clone();
    stage.set_draw_func(move |_, c, w, h| {
        let (w, h) = (w as f64, h as f64);
        c.save().unwrap();
        stage_background(c, w, h, lab);
        let m = model.borrow();
        let mut pose = if lab {
            Pose::new(m.action, m.phase, direction(m.direction))
        } else {
            m.stage_pose
        };
        let zoom = if lab {
            1.
        } else {
            (m.settings.size / 56.).sqrt().min(1.12)
        };
        let mut size = (h * 0.61).min(w * 0.52)
            * zoom
            * (if pose.action == Action::Meow {
                0.76
            } else {
                1.
            });
        let mut p = Pt(w * 0.5, h * 0.52);
        if lab {
            if pose.action.is_tap() {
                size = size.min(h * 0.55);
            }
        } else if m.stage_pos.is_some() {
            size = size.min(art::max_cursor_size(Pt(w, h), &m.settings));
        } else {
            size = size.min(art::max_demo_size((h - p.1).min(w * 0.5), &m.settings));
        }
        let mut cursor = None;
        if !lab {
            if let Some(pt) = m.stage_pos {
                let (at, target) =
                    art::tracked_cat(&m.track, pt, Pt(w, h), size, &m.settings, &mut pose);
                p = at;
                cursor = Some(target);
            } else if pose.action.is_tap() {
                // The demonstration buttons use the same spacing as a live click.
                let point = art::demo_point(p, pose.yaw, size, &m.settings);
                cursor = Some(art::Cursor { point, aim: point });
            }
            if pose.action != Action::Yarn {
                let drop = m.yarn_pos.unwrap_or(Pt(w * 0.79, h * 0.73));
                let margin = size * 0.14;
                art::yarn(
                    c,
                    Pt(
                        drop.0.clamp(margin, w - margin),
                        drop.1.clamp(margin, h - margin),
                    ),
                    size * 0.105,
                    -0.28,
                );
            }
        }
        art::draw_cat(c, p, size, m.settings.look(), pose, lab && m.bones, cursor);
        c.select_font_face("Sans", cairo::FontSlant::Normal, cairo::FontWeight::Bold);
        c.set_font_size(12.3);
        art::color(c, 0x585267, 1.);
        c.move_to(18., 25.);
        c.show_text(pose.action.name()).unwrap();
        if !lab && !m.in_stage && !pose.action.is_tap() {
            c.select_font_face("Sans", cairo::FontSlant::Normal, cairo::FontWeight::Normal);
            c.set_font_size(12.5);
            let tip = "Move, click or drag here";
            c.move_to((w - c.text_extents(tip).unwrap().width()) / 2., h - 18.);
            c.show_text(tip).unwrap();
        }
        // The stage's rounded corners must not hide the replacement cursor.
        c.restore().unwrap();
        if let Some(cursor) = cursor
            && (m.stage_pos.is_none() || m.settings.replace)
        {
            art::cursor::draw(c, cursor.point, pose, &m.settings);
        }
    });
    if !lab {
        stage.set_cursor_from_name(Some("default"));
        let model = m.clone();
        stage.connect_unmap(move |_| {
            let mut m = model.borrow_mut();
            m.in_stage = false;
            m.track = Track::default();
        });
        let motion = gtk::EventControllerMotion::new();
        let model = m.clone();
        let follow = move |controller: &gtk::EventControllerMotion, x: f64, y: f64| {
            let Some(stage) = controller.widget() else {
                return;
            };
            let mut m = model.borrow_mut();
            // GTK keeps delivering motion to the grabbed widget during a
            // drag, even after the pointer has left the playground.
            let inside = stage.contains(x, y);
            if m.in_stage != inside {
                stage.set_cursor_from_name(Some(if inside && m.settings.replace {
                    "none"
                } else {
                    "default"
                }));
                m.track = Track::default();
                m.in_stage = inside;
            }
            if inside {
                let state = controller.current_event_state();
                let held = |mask| i32::from(state.contains(mask));
                let buttons = held(gdk::ModifierType::BUTTON1_MASK)
                    | held(gdk::ModifierType::BUTTON3_MASK) << 1
                    | held(gdk::ModifierType::BUTTON2_MASK) << 2;
                m.stage_input(Pt(x, y), buttons, 0);
            }
        };
        motion.connect_enter(follow.clone());
        motion.connect_motion(follow);
        let model = m.clone();
        motion.connect_leave(move |_| {
            let mut m = model.borrow_mut();
            m.in_stage = false;
            m.track = Track::default();
        });
        stage.add_controller(motion);
        // GestureClick stops tracking the first button when a second is
        // pressed. Track each press and release so a chord cannot stick.
        let buttons = gtk::EventControllerLegacy::new();
        let model = m.clone();
        buttons.connect_event(move |_, event| {
            if let Some(button) = event.downcast_ref::<gdk::ButtonEvent>() {
                let bit = match button.button() {
                    1 => 1,
                    2 => 4,
                    3 => 2,
                    _ => return glib::Propagation::Proceed,
                };
                let mut m = model.borrow_mut();
                if m.in_stage {
                    let input = m.track.input;
                    let held = if event.event_type() == gdk::EventType::ButtonPress {
                        input.buttons | bit
                    } else {
                        input.buttons & !bit
                    };
                    m.stage_input(input.point, held, 0);
                }
            }
            glib::Propagation::Proceed
        });
        stage.add_controller(buttons);
        let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::BOTH_AXES);
        let model = m.clone();
        wheel.connect_scroll(move |_, dx, dy| {
            let mut m = model.borrow_mut();
            if !m.in_stage {
                return glib::Propagation::Proceed;
            }
            let point = m.track.input.point;
            m.stage_input(point, -1, if dx + dy > 0. { 1 } else { -1 });
            glib::Propagation::Stop
        });
        stage.add_controller(wheel);
    }
    stage
}

type Lab = (
    gtk::Box,
    gtk::DrawingArea,
    gtk::Button,
    gtk::Label,
    Vec<gtk::ToggleButton>,
);
fn mechanism(m: &Shared) -> Lab {
    let page = row(18);
    let left = column(16);
    spread(&left);
    let lab = make_stage(m, true);
    left.append(&lab);
    let controls = row(18);
    let pad = gtk::Grid::builder()
        .row_spacing(3)
        .column_spacing(3)
        .build();
    let mut first = None;
    for (i, (text, x, y)) in [
        ("↓", 1, 2),
        ("↙", 0, 2),
        ("←", 0, 1),
        ("↖", 0, 0),
        ("↑", 1, 0),
        ("↗", 2, 0),
        ("→", 2, 1),
        ("↘", 2, 2),
    ]
    .iter()
    .enumerate()
    {
        let b = gtk::ToggleButton::with_label(text);
        b.add_css_class("arrow");
        b.set_group(first.as_ref());
        b.set_active(i == 1);
        let model = m.clone();
        b.connect_toggled(move |btn| {
            if btn.is_active() {
                model.borrow_mut().direction = i;
            }
        });
        pad.attach(&b, *x, *y, 1, 1);
        if i == 0 {
            first = Some(b);
        }
    }
    controls.append(&pad);
    let playback = column(12);
    spread(&playback);
    playback.set_valign(Align::Center);
    let transport = row(6);
    let play = tool("media-playback-pause-symbolic", "Play or pause");
    let model = m.clone();
    play.connect_clicked(move |_| {
        let mut m = model.borrow_mut();
        m.running = !m.running;
    });
    for (step, icon, tip) in [
        (-1, "go-previous-symbolic", "Previous frame"),
        (1, "go-next-symbolic", "Next frame"),
    ] {
        let b = tool(icon, tip);
        let model = m.clone();
        b.connect_clicked(move |_| {
            let mut m = model.borrow_mut();
            m.running = false;
            let frames = m.action.frames() as f64;
            m.phase =
                ((m.phase * frames + 1e-7).floor() + f64::from(step)).rem_euclid(frames) / frames;
        });
        transport.append(&b);
        if step < 0 {
            transport.append(&play);
        }
    }
    let frame = label("", "minor");
    frame.set_width_chars(7);
    frame.set_xalign(0.5);
    spread(&frame);
    transport.append(&frame);
    let speed = gtk::DropDown::from_strings(&["0.25×", "0.5×", "1×", "2×"]);
    speed.set_selected(2);
    let model = m.clone();
    speed.connect_selected_notify(move |s| {
        model.borrow_mut().speed = [0.25, 0.5, 1., 2.][s.selected() as usize]
    });
    transport.append(&speed);
    playback.append(&transport);
    let bones = gtk::Switch::new();
    let model = m.clone();
    bones.connect_active_notify(move |b| model.borrow_mut().bones = b.is_active());
    playback.append(&field("Show bones", &bones));
    controls.append(&playback);
    left.append(&controls);
    let panel = column(14);
    panel.add_css_class("panel");
    panel.set_width_request(227);
    panel.append(&label("Animations", "heading"));
    let grid = gtk::Grid::builder()
        .row_spacing(7)
        .column_spacing(7)
        .column_homogeneous(true)
        .build();
    let mut choices = Vec::new();
    for (i, a) in Action::ALL.iter().copied().enumerate() {
        let b = gtk::ToggleButton::with_label(a.name());
        b.add_css_class("chip");
        b.set_group(choices.first());
        b.set_hexpand(true);
        b.set_active(a == Action::Walk);
        let model = m.clone();
        b.connect_toggled(move |b| {
            if b.is_active() {
                model.borrow_mut().select(a);
            }
        });
        grid.attach(&b, i as i32 % 2, i as i32 / 2, 1, 1);
        choices.push(b);
    }
    panel.append(&grid);
    page.append(&left);
    page.append(&panel);
    (page, lab, play, frame, choices)
}
fn sheet(
    m: &Shared,
    lab_tab: &gtk::ToggleButton,
    choices: &[gtk::ToggleButton],
) -> gtk::ScrolledWindow {
    let grid = gtk::Grid::builder()
        .column_homogeneous(true)
        .row_spacing(8)
        .column_spacing(8)
        .build();
    grid.set_margin_end(10);
    for (i, a) in Action::ALL.iter().copied().enumerate() {
        let b = gtk::Button::new();
        b.add_css_class("cell");
        b.set_tooltip_text(Some("Inspect this animation"));
        let v = column(0);
        v.append(&label(a.name(), "field"));
        let pic = drawing(280, 76);
        spread(&pic);
        let model = m.clone();
        pic.set_draw_func(move |_, c, w, h| {
            for j in 0..5 {
                let t = (j as f64 + 0.25) / 5.;
                let p = Pt((j as f64 + 0.5) * w as f64 / 5., h as f64 * 0.55);
                let yaw = if a.is_tap() { 0. } else { -0.85 };
                art::draw_cat(
                    c,
                    p,
                    if a == Action::Pounce {
                        36.
                    } else if a == Action::Meow || a.is_tap() {
                        41.
                    } else {
                        53.
                    },
                    model.borrow().settings.look(),
                    Pose::new(a, t, yaw),
                    false,
                    None,
                );
            }
        });
        v.append(&pic);
        b.set_child(Some(&v));
        spread(&b);
        let tab = lab_tab.clone();
        let choice = choices[i].clone();
        let model = m.clone();
        b.connect_clicked(move |_| {
            choice.set_active(true);
            model.borrow_mut().select(a);
            tab.set_active(true);
        });
        grid.attach(&b, i as i32 % 2, i as i32 / 2, 1, 1);
    }
    gtk::ScrolledWindow::builder()
        .child(&grid)
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .build()
}
