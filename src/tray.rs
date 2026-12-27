use crate::{
    art,
    motion::{Coat, Pt, Settings},
};
use ksni::{Icon, MenuItem, Tray, menu::StandardItem};
use std::sync::mpsc::Sender;
pub type Handle = ksni::blocking::Handle<Menu>;

#[derive(Debug, Clone, Copy)]
pub enum Command {
    Show,
    Toggle,
    Sound,
    Quit,
}
pub struct Menu {
    pub settings: Settings,
    pub tx: Sender<Command>,
}

impl Tray for Menu {
    fn id(&self) -> String {
        "kotya".into()
    }
    fn title(&self) -> String {
        "Kotya".into()
    }
    fn icon_pixmap(&self) -> Vec<Icon> {
        let mut look = self.settings.look();
        if !self.settings.enabled {
            look.coat = Coat::Smoke;
        }
        let mut image = art::image(64, 64, |c| art::portrait(c, Pt(32., 32.), 62., look));
        let mut data = image.data().unwrap().to_vec();
        #[cfg(target_endian = "little")]
        for pixel in data.as_chunks_mut::<4>().0 {
            pixel.reverse();
        }
        vec![Icon {
            width: 64,
            height: 64,
            data,
        }]
    }
    fn activate(&mut self, _: i32, _: i32) {
        let _ = self.tx.send(Command::Show);
    }
    fn menu(&self) -> Vec<MenuItem<Self>> {
        let item = |text: &str, cmd| {
            StandardItem {
                label: text.into(),
                activate: Box::new(move |m: &mut Self| {
                    let _ = m.tx.send(cmd);
                }),
                ..Default::default()
            }
            .into()
        };
        vec![
            item("Open Kotya", Command::Show),
            item(
                if self.settings.enabled {
                    "Pause"
                } else {
                    "Resume"
                },
                Command::Toggle,
            ),
            item(
                if self.settings.sound {
                    "Mute cat sounds"
                } else {
                    "Enable cat sounds"
                },
                Command::Sound,
            ),
            MenuItem::Separator,
            item("Quit Kotya", Command::Quit),
        ]
    }
}
