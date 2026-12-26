use crate::motion::Action;
use libpulse_binding as pulse;
use libpulse_simple_binding::Simple;
use pulse::{
    callbacks::ListResult,
    context::{Context, FlagSet, State, subscribe::InterestMaskSet},
    mainloop::standard::{IterateResult, Mainloop},
    sample::{Format, Spec},
    stream::Direction,
};
use std::{
    cell::Cell,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

/// Observe changes to the default output level. No recording stream is opened.
pub fn watch_volume() -> Arc<AtomicBool> {
    let changed = Arc::new(AtomicBool::new(false));
    let flag = changed.clone();
    thread::spawn(move || {
        let Some(mut ml) = Mainloop::new() else {
            return;
        };
        let Some(mut ctx) = Context::new(&ml, "Kotya") else {
            return;
        };
        if ctx.connect(None, FlagSet::NOAUTOSPAWN, None).is_err() {
            return;
        }
        let dirty = Rc::new(Cell::new(true));
        let last = Rc::new(Cell::new(None));
        let trigger = dirty.clone();
        let mut listening = false;
        ctx.set_subscribe_callback(Some(Box::new(move |_, _, _| trigger.set(true))));
        while let IterateResult::Success(_) = ml.iterate(true) {
            match ctx.get_state() {
                State::Failed | State::Terminated => break,
                State::Ready => {}
                _ => continue,
            }
            if !listening {
                ctx.subscribe(InterestMaskSet::SINK | InterestMaskSet::SERVER, |_| {});
                listening = true;
            }
            if dirty.replace(false) {
                let (last, flag) = (last.clone(), flag.clone());
                ctx.introspect()
                    .get_sink_info_by_name("@DEFAULT_SINK@", move |result| {
                        if let ListResult::Item(info) = result {
                            let level = (info.volume.avg().0, info.mute);
                            if last.replace(Some(level)).is_some_and(|old| old != level) {
                                flag.store(true, Ordering::Relaxed);
                            }
                        }
                    });
            }
        }
    });
    changed
}

pub fn play(action: Action, gain: f64) {
    let wav: &'static [u8] = match action {
        Action::Meow => include_bytes!("../assets/meow.wav"),
        Action::Purr => include_bytes!("../assets/purr.wav"),
        _ => return,
    };
    thread::spawn(move || {
        let Some(start) = wav.windows(4).position(|p| p == b"data").map(|i| i + 8) else {
            return;
        };
        let pcm: Vec<u8> = wav[start..]
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|b| {
                let v = i16::from_le_bytes([b[0], b[1]]);
                ((f64::from(v) * gain) as i16).to_le_bytes()
            })
            .collect();
        let spec = Spec {
            format: Format::S16le,
            channels: 1,
            rate: 24000,
        };
        if let Ok(stream) = Simple::new(
            None,
            "Kotya",
            Direction::Playback,
            None,
            "Cat sounds",
            &spec,
            None,
            None,
        ) {
            let _ = stream.write(&pcm).and_then(|_| stream.drain());
        }
    });
}
