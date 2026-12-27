use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;
use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pt(pub f64, pub f64);
impl Add for Pt {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self(self.0 + rhs.0, self.1 + rhs.1)
    }
}
impl Sub for Pt {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self(self.0 - rhs.0, self.1 - rhs.1)
    }
}
impl Mul<f64> for Pt {
    type Output = Self;
    fn mul(self, s: f64) -> Self {
        Self(self.0 * s, self.1 * s)
    }
}
impl Pt {
    pub fn norm(self) -> f64 {
        self.0.hypot(self.1)
    }
    pub fn mix(self, other: Self, t: f64) -> Self {
        self + (other - self) * t
    }
    pub fn limit(self, length: f64) -> Self {
        self * (length / self.norm().max(length))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Idle,
    Walk,
    Run,
    Sit,
    Loading,
    Lie,
    Nap,
    Wake,
    Left,
    Right,
    Both,
    Tumble,
    Purr,
    Stretch,
    Meow,
    Roll,
    Yarn,
    Pounce,
}
impl Action {
    pub fn is_tap(self) -> bool {
        matches!(self, Self::Left | Self::Right | Self::Both)
    }
    fn tap_for_buttons(buttons: i32) -> Self {
        match buttons {
            1 => Self::Left,
            2 => Self::Right,
            _ => Self::Both, // Middle button or a chord.
        }
    }
    pub const ALL: [Self; 18] = {
        use Action::*;
        [
            Idle, Walk, Run, Sit, Loading, Lie, Nap, Wake, Left, Right, Both, Tumble, Purr,
            Stretch, Meow, Roll, Yarn, Pounce,
        ]
    };
    pub fn name(self) -> &'static str {
        [
            "Idle",
            "Walk",
            "Run",
            "Sit",
            "Loading",
            "Lie down",
            "Sleep",
            "Wake up",
            "Left paw",
            "Right paw",
            "Both paws",
            "Spin & fall",
            "Purr & turn",
            "Stretch",
            "Meow",
            "Roll",
            "Drag yarn",
            "Pounce",
        ][self as usize]
    }
    pub fn duration(self) -> f64 {
        [
            3.2, 0.82, 0.48, 1.8, 1.2, 0.95, 3.2, 0.84, 0.36, 0.36, 0.36, 1.52, 2.1, 1.6, 1.1,
            0.54, 0.72, 0.38,
        ][self as usize]
    }
    pub fn frames(self) -> usize {
        (self.duration() * 24.).round() as usize
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub action: Action,
    pub phase: f64,
    pub yaw: f64,
    pub reverse: bool,
    // A tap has its own clock, independent of the standing or sitting rig.
    planted: Option<(Action, f64)>,
}
impl Pose {
    pub fn new(action: Action, phase: f64, yaw: f64) -> Self {
        Self {
            action,
            phase: phase.clamp(0., 1.),
            yaw,
            reverse: false,
            planted: action.is_tap().then_some((Action::Idle, 0.)),
        }
    }
    pub fn body(self) -> (Action, f64) {
        self.planted.unwrap_or((self.action, self.phase))
    }
    fn tap(mut self, action: Action, phase: f64) -> Self {
        self.planted = Some((self.action, self.phase));
        self.action = action;
        self.phase = phase;
        self
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Sample {
    pub point: Pt,
    pub buttons: i32, // left, right, middle as bits 0, 1, 2
    pub wheel: i32,
    pub busy: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Coat {
    #[default]
    Midnight,
    Ginger,
    Snow,
    Smoke,
    Calico,
    Mocha,
}
impl Coat {
    pub const ALL: [Self; 6] = [
        Self::Midnight,
        Self::Ginger,
        Self::Snow,
        Self::Smoke,
        Self::Calico,
        Self::Mocha,
    ];
    pub fn name(self) -> &'static str {
        ["Midnight", "Ginger", "Snow", "Smoke", "Calico", "Mocha"][self as usize]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Face {
    #[default]
    Classic,
    Button,
    Happy,
    Sleepy,
    Cheeky,
    Starry,
    Simple,
}
impl Face {
    pub const ALL: [Self; 7] = [
        Self::Classic,
        Self::Button,
        Self::Happy,
        Self::Sleepy,
        Self::Cheeky,
        Self::Starry,
        Self::Simple,
    ];
    pub fn name(self) -> &'static str {
        [
            "Classic", "Button", "Happy", "Sleepy", "Cheeky", "Starry", "Simple",
        ][self as usize]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    pub coat: Coat,
    pub face: Face,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CursorStyle {
    #[default]
    Dot,
    Arrow,
    Ring,
    Crosshair,
    Paw,
    Heart,
}
impl CursorStyle {
    pub const ALL: [Self; 6] = [
        Self::Dot,
        Self::Arrow,
        Self::Ring,
        Self::Crosshair,
        Self::Paw,
        Self::Heart,
    ];
    pub fn name(self) -> &'static str {
        ["Dot", "Arrow", "Ring", "Crosshair", "Paw", "Heart"][self as usize]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Movement {
    #[default]
    Pull,
    Chase,
}
impl Movement {
    pub fn name(self) -> &'static str {
        match self {
            Self::Pull => "Pull",
            Self::Chase => "Chase",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub coat: Coat,
    pub face: Face,
    pub movement: Movement,
    /// Steering response in percent, saved independently for each mode.
    pub pull_turn_speed: f64,
    pub chase_turn_speed: f64,
    /// Percentage of the usual distance-dependent running speed.
    pub chase_speed: f64,
    /// Clear space beyond the paws, as a percentage of the cat's size.
    pub gap: f64,
    pub size: f64,
    pub replace: bool,
    pub cursor_style: CursorStyle,
    /// Scale all custom cursor styles around their hot spot, in percent.
    pub cursor_size: f64,
    pub sound: bool,
    pub volume: f64,
    pub sleep_after: f64,
    pub enabled: bool,
}
impl Settings {
    pub const MIN_GAP: f64 = 4.;
    pub const MAX_GAP: f64 = 40.;
    pub const MIN_TURN_SPEED: f64 = 10.;
    pub const MAX_TURN_SPEED: f64 = 100.;
    pub const MIN_CHASE_SPEED: f64 = 25.;
    pub const MAX_CHASE_SPEED: f64 = 200.;
    pub const MIN_CURSOR_SIZE: f64 = 50.;
    pub const MAX_CURSOR_SIZE: f64 = 200.;

    fn turn_speed(&self) -> f64 {
        match self.movement {
            Movement::Pull => self.pull_turn_speed,
            Movement::Chase => self.chase_turn_speed,
        }
    }
    fn turn_fraction(&self, dt: f64) -> f64 {
        let speed = self.turn_speed();
        if speed >= Self::MAX_TURN_SPEED {
            return 1.;
        }
        // At 50% the remaining angle halves in ln(2)/30 seconds, matching
        // the original Pull response. Use elapsed time at any refresh rate.
        let rate = -30. * (1. - speed / 100.).log2();
        1. - (-dt * rate).exp()
    }

    pub fn reach_ratio(&self) -> f64 {
        // Resting toes end 36 units in front of an 80-unit cat.
        36. / 80. + self.gap / 100.
    }

    pub fn cursor_scale(&self) -> f64 {
        self.cursor_size / 100.
    }

    pub fn marker_radius(&self) -> f64 {
        if !self.replace {
            return DOT_RADIUS;
        }
        let radius = match self.cursor_style {
            CursorStyle::Dot => DOT_RADIUS,
            CursorStyle::Arrow => 22.,
            CursorStyle::Ring => 7.5,
            CursorStyle::Crosshair => 10.,
            CursorStyle::Paw | CursorStyle::Heart => 9.,
        };
        radius * self.cursor_scale()
    }

    pub fn cursor_distance(&self, size: f64, forward: Pt) -> f64 {
        let padding = if self.replace && self.cursor_style == CursorStyle::Arrow {
            // Only the part of the arrow pointing back towards the cat
            // needs clearance. Project its outer corners onto the approach.
            let Pt(x, y) = forward;
            ARROW_POINTS
                .iter()
                .map(|Pt(px, py)| -px * x - py * y + ARROW_OUTLINE)
                .fold(DOT_RADIUS, f64::max)
                * self.cursor_scale()
        } else {
            self.marker_radius()
        };
        size * self.reach_ratio() + padding
    }

    pub fn look(&self) -> Look {
        Look {
            coat: self.coat,
            face: self.face,
        }
    }
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            coat: Coat::Midnight,
            face: Face::Classic,
            movement: Movement::default(),
            pull_turn_speed: 50.,
            chase_turn_speed: 100.,
            chase_speed: 100.,
            gap: Self::MIN_GAP,
            size: 56.,
            replace: true,
            cursor_style: CursorStyle::default(),
            cursor_size: 100.,
            sound: false,
            volume: 0.45,
            sleep_after: 15.,
            enabled: true,
        }
    }
}

pub fn smooth(t: f64) -> f64 {
    let x = t.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

// The renderer and movement tracker share the first and last contact frames.
pub const PAW_CONTACT: f64 = 0.31;
pub const PAW_HOLD: f64 = 0.56;

// The horizontal leap and the animated joints use the same flight clock.
pub const TAKEOFF: f64 = 0.14;
pub const TOUCHDOWN: f64 = 0.74;

pub const DOT_RADIUS: f64 = 4.35;
pub const ARROW_OUTLINE: f64 = 2.2;
pub const ARROW_POINTS: [Pt; 6] = [
    Pt(12., 10.),
    Pt(6.9, 10.),
    Pt(10., 16.5),
    Pt(7., 18.),
    Pt(3.9, 11.4),
    Pt(0., 14.7),
];
// Measure from the last place Kotya settled, not from the last mouse event.
const REST_RADIUS: f64 = 10.;
const NAP_RADIUS: f64 = 24.;
const FOLLOW_GRACE: f64 = 0.09;

#[derive(Clone, Copy, Default)]
enum Pursuit {
    #[default]
    Running,
    Closing,
    Leaping {
        from: Pt,
        goal: Pt,
        start: f64,
    },
}

fn sprint_step(distance: f64, size: f64, dt: f64) -> f64 {
    // Keep the original pace for nearby movements. Sample the speed midway
    // through the frame so low refresh rates don't get a faster chase.
    let speed = |d: f64| 610. + 3. * size + 2. * (d - 160.).clamp(0., 1100.);
    speed(distance - speed(distance) * dt * 0.5) * dt
}

fn long_chase(distance: f64, size: f64) -> bool {
    distance >= (4.5 * size).clamp(240., 360.)
}

/// Detect direction reversals over a short series of substantial strokes.
/// A long straight sweep must never be interpreted as a shake.
#[derive(Default)]
struct Shake {
    start: Pt,
    leg: Pt,
    turns: usize,
    last_turn: f64,
    distance: f64,
    cooldown: f64,
}
impl Shake {
    fn moved(&mut self, point: Pt, now: f64) -> Option<Action> {
        if now < self.cooldown || now - self.last_turn > 0.26 {
            self.start = point;
            self.leg = Pt::default();
            self.turns = 0;
            self.last_turn = now;
            self.distance = 0.;
            return None;
        }
        let d = point - self.start;
        if d.norm() < 12. {
            return None;
        }
        self.start = point;
        if d.0 * self.leg.0 + d.1 * self.leg.1 < -0.55 * d.norm() * self.leg.norm() {
            self.turns += 1;
            self.last_turn = now;
        }
        self.leg = d;
        self.distance += d.norm();
        if self.turns >= 4 {
            let hard = self.distance > 400.;
            self.cooldown = now + 1.8;
            return Some(if hard { Action::Tumble } else { Action::Purr });
        }
        None
    }
}

#[derive(Clone, Copy)]
struct Stance {
    time: f64,
    center: Pt,
    lead: Pt,
    yaw: f64,
}

#[derive(Default)]
pub struct Track {
    pub input: Sample,
    // The lead point reaches the target. The cat stops one paw reach behind it.
    pub position: Pt,
    approach: Pt,
    // The real pointer is always live. This destination only follows a
    // deliberate movement, so incidental motion can't drag a resting cat.
    target: Pt,
    follow_until: f64,
    // The desktop and playground each remember the side of the last rendered frame.
    pub left_of_pointer: std::cell::Cell<bool>,
    stance: std::cell::Cell<Option<Stance>>,
    pub ready: bool,
    last_frame: f64,
    last_action: f64,
    still_since: f64,
    speed: f64,
    stride: f64,
    yaw: f64,
    down: Pt,
    dragging: bool,
    shake: Shake,
    pursuit: Pursuit,
    reaction: Option<(Action, f64)>,
    // A scroll or meow can temporarily occupy the animation slot while
    // Kotya is running. Keep the requested tap until its first contact.
    pending_tap: Option<Action>,
    reverse: bool,
    pub sound: Option<Action>,
}
impl Track {
    /// Apply the turn limit after screen edges and pointer clearance have
    /// been resolved. Keep the last rendered stance in desktop coordinates
    /// so moving an overlay window cannot change the apparent turn rate.
    pub fn settle(&self, mut center: Pt, size: f64, settings: &Settings, pose: &mut Pose) -> Pt {
        use Action::*;
        let previous = self.stance.get();
        let body = pose.body().0;
        let dt = previous.map_or(0., |prev| (self.last_frame - prev.time).clamp(0., 1. / 30.));
        if let Some(prev) = previous {
            // Avoid a sideways jump when the pointer passes through the
            // middle of the cat. Never slow down a sprint or a leap.
            let travel = (self.position - prev.lead).norm();
            let step = travel.max(size * 9. * dt);
            let delta = center - prev.center;
            if step == 0. {
                center = prev.center;
            } else if delta.norm() > step {
                center = prev.center + delta.limit(step);
            }
        }
        let aim = self.foot_target() - center;
        if matches!(body, Idle | Sit) {
            pose.yaw = aim.0.atan2(aim.1);
        } else if body == Pounce {
            // Aim both paws during descent, before limiting the final turn.
            let flight = (pose.phase - TAKEOFF) / (TOUCHDOWN - TAKEOFF);
            let turn = aim.0.atan2(aim.1) - pose.yaw;
            pose.yaw += turn.sin().atan2(turn.cos()) * smooth((flight - 0.34) / 0.66);
        }
        if let Some(prev) = previous
            && matches!(body, Idle | Sit | Walk | Run | Yarn | Pounce)
        {
            let angle = pose.yaw - prev.yaw;
            let turn = angle.sin().atan2(angle.cos());
            // Leave enough time for the paws to line up before touchdown.
            let rate = 3. + 0.12 * settings.turn_speed();
            let limit = dt * if body == Pounce { rate.max(12.) } else { rate };
            pose.yaw = prev.yaw + turn.clamp(-limit, limit);
        }
        self.stance.set(Some(Stance {
            time: self.last_frame,
            center,
            lead: self.position,
            yaw: pose.yaw,
        }));
        center
    }

    /// Follow the path actually travelled, even when the pointer dodges a
    /// leap. Leave the offset alone while resting or tapping.
    pub fn approach(&self) -> Pt {
        self.approach
    }

    fn follow_approach(&mut self, step: Pt, reach: f64, response: f64) {
        let travel = step.norm();
        if travel < 1e-6 {
            return;
        }
        let forward = step * (1. / travel);
        let change = (forward - self.approach).norm() * reach;
        let available = travel + (self.destination() - self.position).norm();
        if change <= available + 1e-6 {
            // Shift the offset along a straight line while running. This
            // keeps the body from circling around the pointer on reversals.
            let transition = (change * 1.5).min(available).max(travel);
            self.approach = self.approach.mix(forward, travel / transition);
        } else {
            // A short correction has too little room to swap sides. Step
            // around the marker instead of flipping through it.
            let yaw = self.approach.0.atan2(self.approach.1);
            let turn = forward.0.atan2(forward.1) - yaw;
            let limit = travel / reach;
            let next = yaw + (turn.sin().atan2(turn.cos()) * response).clamp(-limit, limit);
            self.approach = Pt(next.sin(), next.cos());
        }
    }

    pub fn destination(&self) -> Pt {
        match self.pursuit {
            Pursuit::Leaping { goal, .. } => goal,
            _ => self.foot_target(),
        }
    }

    /// Keep the body planted while waking and on its own path during a leap.
    /// The marker and click effects always use the live pointer.
    pub fn foot_target(&self) -> Pt {
        if matches!(self.pursuit, Pursuit::Leaping { .. })
            || matches!(self.reaction, Some((Action::Wake, _)))
        {
            self.position
        } else {
            self.target
        }
    }

    fn chase(&mut self, now: f64, dt: f64, settings: &Settings) -> Option<Pose> {
        let size = settings.size;
        let delta = self.target - self.position;
        let distance = delta.norm();
        let can_pounce = !self.dragging
            && !self.input.busy
            && (self.reaction.is_none() || self.pending_tap.is_some());
        if !can_pounce {
            self.pursuit = Pursuit::Running;
        } else if matches!(self.pursuit, Pursuit::Running) && long_chase(distance, size) {
            self.pursuit = Pursuit::Closing;
        }

        // Only the running portion speeds up. The leap and pending tap
        // continue to use real time, including the frame that starts the leap.
        let step = sprint_step(distance, size, dt * (settings.chase_speed / 100.));
        let range = (3.5 * size).clamp(168., 270.);
        if matches!(self.pursuit, Pursuit::Closing) && distance - step <= range {
            if distance < range * 0.5 {
                // The mouse came back to us before takeoff.
                self.pursuit = Pursuit::Running;
            } else {
                let approach = (distance - range).max(0.);
                self.pursuit = Pursuit::Leaping {
                    from: self.position + delta * (approach / distance),
                    goal: self.target,
                    start: now - dt + dt * approach / step.max(f64::EPSILON),
                };
            }
        }
        if let Pursuit::Leaping { from, goal, start } = self.pursuit {
            let t = (now - start) / Action::Pounce.duration();
            let direction = goal - from;
            if t < TOUCHDOWN {
                // Compress on the last stride, then carry momentum through the arc.
                let progress = if t < TAKEOFF {
                    0.1 * t / TAKEOFF
                } else {
                    0.1 + 0.9 * (t - TAKEOFF) / (TOUCHDOWN - TAKEOFF)
                };
                self.position = from.mix(goal, progress);
            } else {
                self.position = goal;
                if (goal - self.input.point).norm() > REST_RADIUS {
                    self.target = self.input.point;
                    self.pursuit = Pursuit::Running;
                    return None;
                }
                self.target = goal;
                if t >= 1. {
                    self.pursuit = Pursuit::Running;
                    return None;
                }
            }
            return Some(Pose::new(Action::Pounce, t, direction.0.atan2(direction.1)));
        }
        self.position = if distance <= step {
            self.target
        } else {
            self.position + delta.limit(step)
        };
        None
    }

    pub fn play(&mut self, action: Action, now: f64) {
        self.reaction = Some((action, now));
        self.last_action = now;
        if action.is_tap() {
            self.pending_tap = Some(action);
        } else {
            self.still_since = now;
        }
        self.reverse = false;
        if matches!(action, Action::Meow | Action::Purr) {
            self.sound = Some(action);
        }
    }
    fn moved(&mut self, input: Sample, now: f64, sleep_after: f64) {
        let idle = now - self.last_action;
        let radius = if idle >= sleep_after - Action::Lie.duration() {
            NAP_RADIUS
        } else {
            REST_RADIUS
        };
        let dragging = self.input.buttons & input.buttons & 1 != 0
            && (self.dragging || (self.down - input.point).norm() > 7.);
        if !dragging && now >= self.follow_until && (input.point - self.target).norm() <= radius {
            return;
        }
        // Once moving, accept the whole stroke, including slow one-pixel steps.
        self.target = input.point;
        self.follow_until = now + FOLLOW_GRACE;
        self.still_since = now;
        if idle >= sleep_after && self.input.buttons == 0 && input.buttons == 0 {
            self.play(Action::Wake, now);
        }
        if input.buttons == 0
            && let Some(action) = self.shake.moved(input.point, now)
        {
            self.play(action, now);
        }
        self.last_action = now;
    }
    pub fn feed(&mut self, input: Sample, now: f64, sleep_after: f64) {
        let pressed = input.buttons & !self.input.buttons;
        if !self.ready {
            self.position = input.point;
            self.approach = Pt(0., 1.);
            self.target = input.point;
            self.last_frame = now;
            self.last_action = now;
            self.still_since = now;
            self.ready = true;
            self.shake = Shake {
                start: input.point,
                last_turn: now,
                ..Default::default()
            };
        } else if input.point != self.input.point {
            self.moved(input, now, sleep_after);
        }
        if input.buttons != self.input.buttons || input.busy {
            self.last_action = now;
        }
        if self.input.buttons != 0
            && input.buttons == 0
            && let Some((a, start)) = &mut self.reaction
            && a.is_tap()
        {
            *start = start.max(now - PAW_HOLD * a.duration());
        }
        if input.buttons != 0 && input.buttons != self.input.buttons {
            let action = Action::tap_for_buttons(input.buttons);
            if pressed != 0 {
                self.down = input.point;
                self.play(action, now);
            } else if self.pending_tap.is_none()
                && action != Action::Both
                && matches!(self.reaction, Some((Action::Both, _)))
            {
                // Rest the remaining paw without playing another click.
                self.reaction = Some((action, now - PAW_HOLD * action.duration()));
            }
        }
        if input.buttons & 1 == 0 {
            self.dragging = false;
        } else if (self.down - input.point).norm() > 7. {
            self.dragging = true;
            self.pending_tap = None;
            if matches!(self.reaction, Some((Action::Left, _))) {
                self.reaction = None;
            }
        }
        if input.wheel != 0 {
            if !matches!(self.reaction, Some((Action::Roll, t)) if now - t < Action::Roll.duration() * 0.82)
            {
                self.play(Action::Roll, now);
                self.reverse = input.wheel < 0;
            }
            self.last_action = now;
        }
        self.input = input;
    }
    pub fn advance(&mut self, now: f64, settings: &Settings) -> Pose {
        use Action::*;
        let dt = (now - self.last_frame).clamp(0., 0.1);
        // A click counts as activity for sleep, but must not restart the
        // idle cycle, turn the cat or make a seated cat stand up.
        if self.reaction.is_some_and(|(a, _)| a.is_tap()) && !self.dragging {
            self.still_since = now - (self.last_frame - self.still_since).max(0.);
        }
        self.last_frame = now;
        let delta = self.target - self.position;
        let chasing = settings.movement == Movement::Chase;
        if let Some((Wake, start)) = self.reaction {
            let phase = (now - start) / Wake.duration();
            if phase < 1. && !(chasing && long_chase(delta.norm(), settings.size)) {
                return Pose::new(Wake, phase, -0.9);
            }
            self.reaction = None;
            self.still_since = now;
        }
        let previous = self.position;
        let mut leap = None;
        match settings.movement {
            Movement::Pull => {
                self.pursuit = Pursuit::Running;
                // The cursor pulls a short, elastic tether.
                let (rate, length) = if settings.replace {
                    (25., 0.75)
                } else {
                    (13., 1.65)
                };
                let lag = (delta * (-dt * rate).exp()).limit(settings.size * length);
                self.position = if lag.norm() < 0.01 {
                    self.target
                } else {
                    self.target - lag
                };
            }
            Movement::Chase => {
                leap = self.chase(now, dt, settings);
                if leap.is_some() || self.position != self.target {
                    self.still_since = now;
                    self.last_action = now;
                }
            }
        }
        let step = self.position - previous;
        let reach = settings.cursor_distance(settings.size, self.approach);
        let response = settings.turn_fraction(dt);
        self.follow_approach(step, reach, response);
        let velocity = (step.norm() / dt.max(0.001)).min(2400.);
        self.speed += (velocity - self.speed) * (1. - (-dt * 18.).exp());
        let run = self.speed > 480.;
        if delta.norm() > if chasing { 0.01 } else { 1. } {
            let angle = delta.0.atan2(delta.1) - self.yaw;
            self.yaw += angle.sin().atan2(angle.cos()) * response;
        }
        let max_stride = if chasing { 5.4 } else { 3.6 };
        self.stride = (self.stride + dt * (0.9 + self.speed / 350.).min(max_stride)).fract();
        if let Some(pose) = leap {
            // A click made during the chase gets its own tap after landing.
            if let Some((action, start)) = &mut self.reaction
                && action.is_tap()
            {
                *start = now;
            }
            return pose;
        }
        let idle = now - self.last_action;
        let still = now - self.still_since;
        let front = self.yaw.sin().atan2(self.yaw.cos()) * (1. - smooth((still - 0.38) / 0.55));
        let rest = if still >= 2.8 {
            Pose::new(Sit, ((still - 2.8) / Sit.duration()).fract(), -0.25)
        } else {
            Pose::new(Idle, (still / Idle.duration()).fract(), front)
        };
        // The last running frame must face the same way as the resting
        // stance, even when the mouse reversed by just a few pixels.
        let align = 1. - smooth((self.target - self.position).norm() / reach);
        let angle = self.approach.0.atan2(self.approach.1) - self.yaw;
        let facing = self.yaw + angle.sin().atan2(angle.cos()) * align;
        if self.dragging {
            return Pose::new(Yarn, self.stride, facing);
        }
        if let Some(tap) = self.pending_tap
            && (!chasing || self.position == self.target)
        {
            // A released chord still gets both paws. If one button is
            // still held at arrival, put only its matching paw down.
            let action = if tap == Both && self.input.buttons != 0 {
                Action::tap_for_buttons(self.input.buttons)
            } else {
                tap
            };
            let start = match self.reaction {
                Some((a, t)) if a.is_tap() => t,
                _ => now,
            };
            self.reaction = Some((action, start));
        }
        if let Some((action, t)) = self.reaction {
            if chasing && action.is_tap() && self.position != self.target {
                // Carry pending clicks to the destination, but never replay
                // a tap that already landed before the pointer moved.
                if self.pending_tap.is_some() {
                    self.reaction = Some((action, now));
                } else if self.input.buttons == 0 {
                    self.reaction = None;
                }
                return Pose::new(Run, self.stride, facing);
            }
            let mut phase = (now - t) / action.duration();
            if self.input.buttons != 0 && action.is_tap() {
                phase = phase.min(PAW_HOLD);
            }
            if action.is_tap() && phase >= PAW_CONTACT {
                self.pending_tap = None;
            }
            if phase < 1. {
                if action.is_tap() {
                    return rest.tap(action, phase);
                }
                let mut pose = Pose::new(
                    action,
                    phase,
                    match action {
                        Meow => 0.,
                        Wake | Stretch => -0.9,
                        _ => front,
                    },
                );
                pose.reverse = self.reverse;
                return pose;
            }
            self.reaction = None;
        }
        if self.input.busy {
            return Pose::new(Loading, (now / Loading.duration()).fract(), -0.35);
        }
        if chasing && delta.norm() > 0.01 {
            return Pose::new(Run, self.stride, facing);
        }
        if !chasing && (self.speed > 22. || delta.norm() > 1.5) {
            return Pose::new(if run { Run } else { Walk }, self.stride, facing);
        }
        if self.input.buttons != 0 {
            return rest.tap(Action::tap_for_buttons(self.input.buttons), PAW_HOLD);
        }
        let bed = settings.sleep_after;
        if idle >= bed {
            return Pose::new(Nap, ((idle - bed) / Nap.duration()).fract(), -0.8);
        }
        if idle >= bed - Lie.duration() {
            return Pose::new(Lie, (idle - bed + Lie.duration()) / Lie.duration(), -0.8);
        }
        if (5.0..5. + Stretch.duration()).contains(&idle) && bed > 8. {
            return Pose::new(Stretch, (idle - 5.) / Stretch.duration(), -1.1);
        }
        rest
    }
    pub fn resting(&self, now: f64) -> bool {
        self.reaction.is_none() && now - self.last_action > 1. && !self.input.busy
    }
}
pub fn direction(i: usize) -> f64 {
    -TAU * i as f64 / 8.
}

#[cfg(test)]
mod tests {
    use super::*;
    const CLICKS: [(i32, Action); 3] = [(1, Action::Left), (2, Action::Right), (4, Action::Both)];
    fn stationary() -> Track {
        let mut tr = Track::default();
        tr.feed(Sample::default(), 0., 15.);
        tr
    }
    fn sample(x: f64, buttons: i32) -> Sample {
        Sample {
            point: Pt(x, 0.),
            buttons,
            ..Sample::default()
        }
    }
    #[test]
    fn short_click_between_frames_keeps_correct_paw() {
        for (buttons, expected) in [
            (1, Action::Left),
            (2, Action::Right),
            (4, Action::Both),
            (3, Action::Both),
        ] {
            let mut tr = stationary();
            tr.feed(sample(0., buttons), 0.1, 15.);
            tr.feed(sample(0., 0), 0.101, 15.);
            assert_eq!(tr.advance(0.17, &Settings::default()).action, expected);
            assert_eq!(tr.advance(1., &Settings::default()).action, Action::Idle);
        }
    }
    #[test]
    fn hold_keeps_the_paw_down_and_release_finishes_the_tap() {
        let settings = Settings::default();
        for (button, action) in CLICKS {
            let mut tr = stationary();
            tr.feed(sample(0., button), 0.1, 15.);
            for time in [0.32, 0.45, 0.6, 5.] {
                let pose = tr.advance(time, &settings);
                assert_eq!((pose.action, pose.phase), (action, PAW_HOLD));
            }
            tr.feed(sample(0., 0), 5.1, 15.);
            let release = tr.advance(5.16, &settings);
            assert_eq!(release.action, action);
            assert!(release.phase > PAW_HOLD && release.phase < 1.);
            assert_eq!(tr.advance(5.4, &settings).action, Action::Idle);
        }
    }
    #[test]
    fn tapping_preserves_the_stance_and_facing_through_release() {
        let settings = Settings::default();
        for (start, stance) in [(0.61, Action::Idle), (3.12, Action::Sit)] {
            for (button, action) in CLICKS {
                let mut tr = stationary();
                tr.yaw = 1.1;
                let before = tr.advance(start, &settings);
                assert_eq!(before.action, stance);
                assert_ne!(before.yaw, 0.);
                tr.feed(sample(0., button), start + 0.01, 15.);
                for dt in [0.06, 0.16, 1., 1.08, 1.25] {
                    if dt == 1.08 {
                        tr.feed(sample(0., 0), start + 1.02, 15.);
                    }
                    let pose = tr.advance(start + dt, &settings);
                    assert_eq!(pose.action, if dt < 1.25 { action } else { stance });
                    assert_eq!(pose.body().0, stance);
                    assert!((pose.body().1 - before.phase).abs() < 1e-9);
                    assert!((pose.yaw - before.yaw).abs() < 1e-9);
                }
            }
        }
    }
    #[test]
    fn finishing_a_short_drag_does_not_replay_the_tap() {
        let mut tr = stationary();
        tr.feed(sample(0., 1), 0.1, 15.);
        tr.feed(sample(12., 1), 0.12, 15.);
        assert_eq!(tr.advance(0.13, &Settings::default()).action, Action::Yarn);
        tr.feed(sample(12., 0), 0.14, 15.);
        assert_ne!(tr.advance(0.15, &Settings::default()).action, Action::Left);
    }
    #[test]
    fn drag_requires_displacement_and_left_button() {
        let mut tr = stationary();
        for (i, (x, b, want)) in [
            (1., 1, false),
            (6., 1, false),
            (15., 1, true),
            (15., 0, false),
            (30., 2, false),
            (90., 2, false),
        ]
        .into_iter()
        .enumerate()
        {
            tr.feed(sample(x, b), i as f64 / 10., 15.);
            assert_eq!(tr.dragging, want);
        }
    }
    #[test]
    fn scroll_respects_direction_and_repeated_events_dont_freeze_a_roll() {
        for wheel in [-1, 1] {
            let mut tr = stationary();
            for i in 1..=5 {
                tr.feed(
                    Sample {
                        wheel,
                        ..Sample::default()
                    },
                    i as f64 * 0.05,
                    15.,
                );
            }
            let pose = tr.advance(0.29, &Settings::default());
            assert_eq!(pose.action, Action::Roll);
            assert_eq!(pose.reverse, wheel < 0);
            assert!(pose.phase > 0.4);
        }
    }
    #[test]
    fn directional_reversals_distinguish_shakes_from_a_sweep() {
        for (amplitude, expected) in [(24., Action::Purr), (100., Action::Tumble)] {
            let mut tr = stationary();
            for i in 1..=5 {
                tr.feed(sample((i % 2) as f64 * amplitude, 0), 0.055 * i as f64, 15.);
            }
            assert_eq!(tr.advance(0.3, &Settings::default()).action, expected);
        }
        let mut tr = stationary();
        for i in 1..=12 {
            tr.feed(sample(i as f64 * 155., 0), i as f64 * 0.03, 15.);
        }
        assert!(tr.reaction.is_none());
    }
    #[test]
    fn cat_rests_then_wakes_on_deliberate_motion() {
        let mut tr = stationary();
        let s = Settings::default();
        for (t, expected) in [
            (0.1, Action::Idle),
            (3., Action::Sit),
            (5.2, Action::Stretch),
            (14.5, Action::Lie),
            (15.1, Action::Nap),
        ] {
            assert_eq!(tr.advance(t, &s).action, expected);
        }
        tr.feed(sample(45., 0), 15.7, 15.);
        assert_eq!(tr.advance(15.71, &s).action, Action::Wake);
    }

    #[test]
    fn small_nudges_do_not_reset_rest_and_slow_displacement_wakes_in_place() {
        for movement in [Movement::Pull, Movement::Chase] {
            for replace in [true, false] {
                let s = Settings {
                    movement,
                    replace,
                    ..Settings::default()
                };
                let mut tr = stationary();
                for (time, x, action) in [
                    (0.3, 5., Action::Idle),
                    (3.1, -5., Action::Sit),
                    (14.5, 5., Action::Lie),
                    (15.1, -5., Action::Nap),
                    (16., 0., Action::Nap),
                ] {
                    tr.feed(sample(x, 0), time, s.sleep_after);
                    assert_eq!(tr.advance(time, &s).action, action);
                    assert_eq!(tr.input.point, Pt(x, 0.));
                    assert_eq!(tr.position, Pt::default());
                }
                for i in 1..=25 {
                    let time = 16. + i as f64 / 100.;
                    tr.feed(sample(i as f64, 0), time, s.sleep_after);
                    let pose = tr.advance(time, &s);
                    assert_eq!(
                        pose.action,
                        if i == 25 { Action::Wake } else { Action::Nap }
                    );
                }
                assert_eq!(tr.advance(16.9, &s).action, Action::Wake);
                assert_eq!(tr.position, Pt::default());
                assert_eq!(tr.foot_target(), tr.position);
                for i in 1..=120 {
                    tr.advance(17. + i as f64 / 60., &s);
                }
                assert_eq!(tr.position, Pt(25., 0.));
            }
        }
    }

    #[test]
    fn a_nearby_click_keeps_the_stance_and_dragging_still_follows() {
        for movement in [Movement::Pull, Movement::Chase] {
            let s = Settings {
                movement,
                ..Default::default()
            };
            for (button, action) in CLICKS {
                let mut tr = stationary();
                let before = tr.advance(3.1, &s);
                tr.feed(sample(5., 0), 3.11, s.sleep_after);
                tr.feed(sample(5., button), 3.12, s.sleep_after);
                let click = tr.advance(3.26, &s);
                assert_eq!(click.action, action);
                assert_eq!(click.body().0, before.action);
                assert_eq!(tr.position, Pt::default());
                assert_eq!(tr.foot_target(), Pt::default());
                if button == 1 {
                    tr.feed(sample(-3., button), 3.3, s.sleep_after);
                    assert_eq!(tr.advance(3.32, &s).action, Action::Yarn);
                    assert_eq!(tr.foot_target(), Pt(-3., 0.));
                }
            }
        }
    }
    #[test]
    fn loading_and_volume_reactions_have_priority() {
        let mut tr = stationary();
        tr.feed(
            Sample {
                busy: true,
                ..Sample::default()
            },
            2.,
            15.,
        );
        assert_eq!(
            tr.advance(2.1, &Settings::default()).action,
            Action::Loading
        );
        tr.play(Action::Meow, 2.2);
        assert_eq!(tr.advance(2.3, &Settings::default()).action, Action::Meow);
        assert_eq!(tr.sound.take(), Some(Action::Meow));
        assert_eq!(tr.sound, None);
    }
    #[test]
    fn speed_changes_gait_and_cursor_lag_is_bounded() {
        for (dx, want) in [(2., Action::Walk), (18., Action::Run)] {
            let mut tr = stationary();
            let s = Settings::default();
            for i in 1..24 {
                let t = i as f64 / 60.;
                tr.feed(sample(i as f64 * dx, 0), t, 15.);
                tr.advance(t, &s);
                assert!((tr.position - tr.input.point).norm() <= s.size * 0.75 + 1e-6);
            }
            assert_eq!(tr.advance(0.4, &s).action, want);
        }
    }

    #[test]
    fn each_mode_turns_on_the_short_arc_independent_of_frame_rate() {
        // From 135° to -90°, the short turn is +135° across the ±π boundary.
        let arc = 3. * TAU / 8.;
        for movement in [Movement::Pull, Movement::Chase] {
            let turn = |speed, hz| {
                let mut s = Settings {
                    movement,
                    ..Settings::default()
                };
                match movement {
                    Movement::Pull => s.pull_turn_speed = speed,
                    Movement::Chase => s.chase_turn_speed = speed,
                }
                let mut tr = stationary();
                tr.yaw = arc;
                tr.feed(sample(-120., 0), 0., s.sleep_after);
                for frame in 1..=hz / 30 {
                    tr.advance(f64::from(frame) / f64::from(hz), &s);
                }
                (tr.yaw - arc).rem_euclid(TAU)
            };
            let slow = turn(10., 30);
            let original_pull = arc * (1. - (-30.0_f64 / 30.).exp());
            assert!(slow > 0. && slow < original_pull);
            for hz in [30, 60, 120] {
                assert!((turn(10., hz) - slow).abs() < 1e-9);
                assert!((turn(50., hz) - original_pull).abs() < 1e-9);
                assert!((turn(100., hz) - arc).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn short_reversals_finish_facing_the_marker_without_flipping() {
        for (size, gap, distance) in [(56., 4., 12.), (112., 40., 150.)] {
            let s = Settings {
                size,
                gap,
                movement: Movement::Chase,
                ..Settings::default()
            };
            let mut tr = stationary();
            tr.feed(
                Sample {
                    point: Pt(0., -distance),
                    ..Sample::default()
                },
                0.,
                s.sleep_after,
            );
            for frame in 1..=30 {
                let pose = tr.advance(f64::from(frame) / 60., &s);
                if tr.position == tr.input.point {
                    let facing = Pt(pose.yaw.sin(), pose.yaw.cos());
                    assert!((facing - tr.approach()).norm() < 1e-6);
                    break;
                }
            }
            assert_eq!(tr.position, tr.input.point);
        }
    }

    #[test]
    fn chase_speed_scales_short_runs_without_changing_pull() {
        let travel = |movement, chase_speed| {
            let s = Settings {
                movement,
                chase_speed,
                ..Settings::default()
            };
            let mut tr = stationary();
            tr.feed(sample(120., 0), 0., s.sleep_after);
            tr.advance(0.05, &s);
            tr.position.0
        };
        for speed in [25., 100., 200.] {
            assert!((travel(Movement::Chase, speed) - 38.9 * speed / 100.).abs() < 1e-6);
            assert_eq!(travel(Movement::Pull, speed), travel(Movement::Pull, 100.));
        }
    }

    #[test]
    fn a_long_chase_sprints_pounces_once_and_settles_on_target() {
        let s = Settings {
            movement: Movement::Chase,
            ..Settings::default()
        };
        for hz in [30, 60, 120, 144] {
            let mut track = stationary();
            track.feed(sample(1200., 0), 0., 15.);
            let mut actions = Vec::new();
            let mut arrival = None;
            for frame in 1..=2 * hz {
                let now = f64::from(frame) / f64::from(hz);
                let prev = track.position.0;
                let pose = track.advance(now, &s);
                if actions.last() != Some(&pose.action) {
                    actions.push(pose.action);
                }
                assert!((prev..=1200.).contains(&track.position.0));
                if frame == hz / 2 {
                    assert!(track.position.0 > 800.);
                }
                if pose.action == Action::Pounce {
                    assert!(!track.resting(now));
                    if pose.phase >= TOUCHDOWN {
                        arrival.get_or_insert(now);
                        assert_eq!(track.position, track.input.point);
                    }
                }
            }
            assert_eq!(actions, [Action::Run, Action::Pounce, Action::Idle]);
            assert!((0.86..0.93).contains(&arrival.unwrap()));
            assert!(track.resting(2.1));
        }
    }

    #[test]
    fn small_moves_keep_the_normal_chase_pace_and_never_pounce() {
        let s = Settings {
            movement: Movement::Chase,
            ..Settings::default()
        };
        let mut tr = stationary();
        tr.feed(sample(120., 0), 0., 15.);
        assert_eq!(tr.advance(0.1, &s).action, Action::Run);
        assert!((tr.position.0 - 77.8).abs() < 1e-6);
        assert_eq!(tr.advance(0.2, &s).action, Action::Run);
        assert_eq!(tr.position, tr.input.point);
        assert_eq!(tr.advance(0.21, &s).action, Action::Idle);
        assert!(sprint_step(1200., s.size, 0.01) > sprint_step(400., s.size, 0.01));
    }

    #[test]
    fn dodging_the_leap_keeps_the_original_trajectory_then_restarts_the_chase() {
        let s = Settings {
            movement: Movement::Chase,
            ..Settings::default()
        };
        let mut tr = stationary();
        tr.feed(sample(600., 0), 0., 15.);
        for frame in 1..=45 {
            tr.advance(frame as f64 * 0.01, &s);
        }
        let aimed = tr.advance(0.46, &s);
        assert_eq!(aimed.action, Action::Pounce);
        let mut x = tr.position.0;
        tr.feed(sample(-500., 0), 0.465, 15.);
        for frame in 47..=61 {
            let pose = tr.advance(frame as f64 * 0.01, &s);
            assert_eq!(pose.action, Action::Pounce);
            assert_eq!(pose.yaw, aimed.yaw);
            assert!(tr.position.0 > x && tr.position.0 <= 600.);
            assert_eq!(tr.foot_target(), tr.position);
            x = tr.position.0;
        }
        assert_eq!(tr.advance(0.63, &s).action, Action::Run);
        assert_eq!(tr.position.0, 600.);
        assert_eq!(tr.foot_target(), tr.input.point);
        for n in 64..=180 {
            tr.advance(n as f64 * 0.01, &s);
        }
        assert_eq!(tr.position, Pt(-500., 0.));
    }

    #[test]
    fn a_distant_move_after_a_nap_starts_a_chase_even_with_the_normal_arrow() {
        let s = Settings {
            movement: Movement::Chase,
            replace: false,
            ..Settings::default()
        };
        let mut tr = stationary();
        assert_eq!(tr.advance(16., &s).action, Action::Nap);
        tr.feed(sample(600., 0), 16.01, s.sleep_after);
        assert_eq!(tr.advance(16.02, &s).action, Action::Run);
        for frame in 3..=46 {
            tr.advance(16. + frame as f64 / 100., &s);
        }
        assert_eq!(tr.advance(16.47, &s).action, Action::Pounce);
        tr.feed(sample(600., 2), 16.48, s.sleep_after);
        tr.feed(sample(600., 0), 16.49, s.sleep_after);
        assert_eq!(tr.advance(16.5, &s).action, Action::Pounce);
        assert_eq!(tr.advance(16.63, &s).action, Action::Pounce);
        assert_eq!(tr.advance(16.74, &s).action, Action::Right);
    }

    #[test]
    fn pull_and_drag_interrupt_a_pounce() {
        let mut s = Settings {
            movement: Movement::Chase,
            ..Settings::default()
        };
        for drag in [true, false] {
            let mut tr = stationary();
            tr.feed(sample(600., 0), 0., 15.);
            for n in 1..=4 {
                tr.advance(n as f64 * 0.1, &s);
            }
            assert_eq!(tr.advance(0.46, &s).action, Action::Pounce);
            if drag {
                tr.feed(sample(600., 1), 0.47, 15.);
                tr.feed(sample(615., 1), 0.48, 15.);
                assert_eq!(tr.advance(0.49, &s).action, Action::Yarn);
            } else {
                s.movement = Movement::Pull;
                assert_ne!(tr.advance(0.49, &s).action, Action::Pounce);
            }
            assert!(matches!(tr.pursuit, Pursuit::Running));
            assert_eq!(tr.foot_target(), tr.input.point);
        }
    }

    #[test]
    fn a_quick_click_while_chasing_waits_for_arrival() {
        let s = Settings {
            movement: Movement::Chase,
            ..Settings::default()
        };
        for (button, action) in CLICKS {
            let mut track = stationary();
            track.feed(sample(400., button), 0., 15.);
            track.feed(sample(400., 0), 0.001, 15.);
            let mut sequence = Vec::new();
            for n in 1..=120 {
                let pose = track.advance(n as f64 * 0.01, &s);
                if sequence.last() != Some(&pose.action) {
                    sequence.push(pose.action);
                    if pose.action == action {
                        assert_eq!(track.position, track.input.point);
                        assert!(pose.phase < PAW_CONTACT);
                    }
                }
            }
            assert_eq!(
                sequence,
                [Action::Run, Action::Pounce, action, Action::Idle]
            );
        }
    }

    #[test]
    fn chase_speed_changes_time_to_takeoff_but_keeps_leap_and_tap_timing() {
        let mut previous_run = usize::MAX;
        for chase_speed in [25., 100., 200.] {
            let s = Settings {
                movement: Movement::Chase,
                chase_speed,
                ..Settings::default()
            };
            let mut tr = stationary();
            tr.feed(sample(400., 4), 0., s.sleep_after);
            tr.feed(sample(400., 0), 0.001, s.sleep_after);
            let frames: Vec<_> = (1..=200)
                .map(|n| tr.advance(f64::from(n) / 100., &s).action)
                .collect();
            let count = |a| frames.iter().filter(|&&action| action == a).count();
            let run = count(Action::Run);
            assert!(run > 0 && run < previous_run);
            previous_run = run;
            for action in [Action::Pounce, Action::Both] {
                assert!((count(action) as f64 - action.duration() * 100.).abs() <= 1.);
            }
            assert_eq!(tr.position, tr.input.point);
        }
    }

    #[test]
    fn a_chase_tap_survives_a_scroll_or_volume_event_before_contact() {
        let s = Settings {
            movement: Movement::Chase,
            ..Default::default()
        };
        for (button, tap) in CLICKS {
            for event in [Action::Roll, Action::Meow] {
                for interrupt in [5, 46] {
                    // During the run and during flight.
                    let mut tr = stationary();
                    tr.feed(sample(600., button), 0., s.sleep_after);
                    tr.feed(sample(600., 0), 0.001, s.sleep_after);
                    let mut actions = vec![];
                    for i in 1..=160 {
                        let now = i as f64 / 100.;
                        if i == interrupt {
                            if event == Action::Roll {
                                tr.feed(
                                    Sample {
                                        wheel: 1,
                                        ..sample(600., 0)
                                    },
                                    now,
                                    s.sleep_after,
                                );
                            } else {
                                tr.play(event, now);
                            }
                        }
                        let pose = tr.advance(now, &s);
                        if pose.action.is_tap() {
                            assert_eq!(tr.position, tr.input.point);
                        }
                        if actions.last() != Some(&pose.action) {
                            actions.push(pose.action);
                        }
                    }
                    let tail = [Action::Pounce, tap, Action::Idle];
                    assert!(
                        actions.ends_with(&tail),
                        "{event:?} at {interrupt}, got {actions:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn releasing_a_chord_before_arrival_does_not_cancel_contact() {
        let s = Settings {
            movement: Movement::Chase,
            ..Default::default()
        };
        for (remaining, expected) in [(0, Action::Both), (1, Action::Left), (2, Action::Right)] {
            let mut tr = stationary();
            for (i, buttons) in [1, 3, remaining.max(1), remaining].into_iter().enumerate() {
                tr.feed(sample(600., buttons), i as f64 / 100., s.sleep_after);
            }
            let mut saw_contact = false;
            for i in 4..=140 {
                let pose = tr.advance(i as f64 / 100., &s);
                if pose.action.is_tap() && pose.phase >= PAW_CONTACT {
                    assert_eq!(pose.action, expected);
                    assert_eq!(tr.position, tr.input.point);
                    saw_contact = true;
                }
            }
            assert!(saw_contact);
        }
    }

    #[test]
    fn dragging_cancels_a_left_tap_interrupted_by_a_meow() {
        let s = Settings {
            movement: Movement::Chase,
            ..Default::default()
        };
        let mut tr = stationary();
        tr.feed(sample(300., 1), 0.01, s.sleep_after);
        tr.play(Action::Meow, 0.02);
        tr.feed(sample(330., 1), 0.03, s.sleep_after);
        assert_eq!(tr.advance(0.04, &s).action, Action::Yarn);
        tr.feed(sample(330., 0), 0.05, s.sleep_after);
        for i in 6..=160 {
            assert!(!tr.advance(i as f64 / 100., &s).action.is_tap());
        }
    }

    #[test]
    fn moving_after_contact_does_not_trigger_another_chase_tap() {
        let s = Settings {
            movement: Movement::Chase,
            ..Settings::default()
        };
        for (button, _) in CLICKS {
            let mut tr = stationary();
            tr.feed(sample(0., button), 0.01, 15.);
            tr.feed(sample(0., 0), 0.03, 15.);
            assert!(tr.advance(0.16, &s).action.is_tap());
            tr.feed(sample(150., 0), 0.17, 15.);
            assert_eq!(tr.advance(0.18, &s).action, Action::Run);
            tr.advance(0.28, &s);
            tr.advance(0.38, &s);
            assert_eq!(tr.advance(0.4, &s).action, Action::Idle);
        }
    }
    #[test]
    fn chase_resumes_a_held_paw_and_queues_the_next_click() {
        let s = Settings {
            movement: Movement::Chase,
            ..Settings::default()
        };
        let mut tr = stationary();
        tr.feed(sample(0., 2), 0.01, 15.);
        assert_eq!(tr.advance(0.3, &s).phase, PAW_HOLD);
        tr.feed(sample(80., 2), 0.31, 15.);
        assert_eq!(tr.advance(0.32, &s).action, Action::Run);
        let hold = tr.advance(0.42, &s);
        assert_eq!((hold.action, hold.phase), (Action::Right, PAW_HOLD));
        tr.feed(sample(80., 0), 0.43, 15.);
        assert!(tr.advance(0.46, &s).phase > PAW_HOLD);
        tr.feed(sample(160., 1), 0.47, 15.);
        tr.feed(sample(160., 0), 0.48, 15.);
        assert_eq!(tr.advance(0.49, &s).action, Action::Run);
        let next = tr.advance(0.58, &s);
        assert_eq!(next.action, Action::Left);
        assert!(next.phase < PAW_CONTACT);
    }

    #[test]
    fn releasing_one_button_restores_the_remaining_paw() {
        let s = Settings::default();
        for (button, action) in [(1, Action::Left), (2, Action::Right)] {
            let mut tr = stationary();
            tr.feed(sample(0., 3), 0.1, 15.);
            assert_eq!(tr.advance(0.45, &s).action, Action::Both);
            tr.feed(sample(0., button), 0.5, 15.);
            let hold = tr.advance(0.9, &s);
            assert_eq!((hold.action, hold.phase), (action, PAW_HOLD));
            tr.feed(sample(0., 0), 1., 15.);
            assert_eq!(tr.advance(1.05, &s).action, action);
        }
    }
    #[test]
    fn moving_during_or_releasing_a_long_press_does_not_trigger_wake() {
        let s = Settings::default();
        for (button, action) in CLICKS {
            for remaining in [button, 0] {
                let mut tr = stationary();
                tr.feed(sample(0., button), 0.1, 15.);
                assert_eq!(tr.advance(16., &s).action, action);
                tr.feed(sample(1., remaining), 16.01, 15.);
                let pose = tr.advance(16.02, &s);
                assert_eq!(pose.action, action);
                assert_eq!(pose.phase > PAW_HOLD, remaining == 0);
            }
        }
    }

    #[test]
    fn old_preferences_keep_their_coat_and_new_options_round_trip() {
        let mut s: Settings = serde_json::from_str(r#"{"coat":"Snow","replace":false}"#).unwrap();
        assert_eq!(s.coat, Coat::Snow);
        assert_eq!(s.face, Face::Classic);
        assert_eq!(s.cursor_style, CursorStyle::Dot);
        assert_eq!(s.cursor_size, 100.);
        assert!(!s.replace);
        assert_eq!(s.movement, Movement::Pull);
        assert_eq!(s.gap, Settings::default().gap);
        assert_eq!(s.pull_turn_speed, 50.);
        assert_eq!(s.chase_turn_speed, 100.);
        assert_eq!(s.chase_speed, 100.);
        s.movement = Movement::Chase;
        s.face = Face::Cheeky;
        s.cursor_style = CursorStyle::Paw;
        s.cursor_size = 155.;
        s.gap = 31.;
        s.pull_turn_speed = 80.;
        s.chase_turn_speed = 40.;
        s.chase_speed = 175.;
        let saved = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Settings>(&saved).unwrap(), s);
    }
}
