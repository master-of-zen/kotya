use crate::motion::Settings;
use anyhow::Result;
use std::{fs, path::PathBuf};

fn path() -> PathBuf {
    gtk::glib::user_config_dir().join("kotya/settings.json")
}
impl Settings {
    pub fn load() -> Self {
        let mut s: Self = fs::read(path())
            .ok()
            .and_then(|d| serde_json::from_slice(&d).ok())
            .unwrap_or_default();
        s.size = s.size.clamp(28., 112.);
        s.cursor_size = s
            .cursor_size
            .clamp(Self::MIN_CURSOR_SIZE, Self::MAX_CURSOR_SIZE);
        s.gap = s.gap.clamp(Self::MIN_GAP, Self::MAX_GAP);
        s.pull_turn_speed = s
            .pull_turn_speed
            .clamp(Self::MIN_TURN_SPEED, Self::MAX_TURN_SPEED);
        s.chase_turn_speed = s
            .chase_turn_speed
            .clamp(Self::MIN_TURN_SPEED, Self::MAX_TURN_SPEED);
        s.chase_speed = s
            .chase_speed
            .clamp(Self::MIN_CHASE_SPEED, Self::MAX_CHASE_SPEED);
        s.volume = s.volume.clamp(0., 1.);
        s.sleep_after = s.sleep_after.clamp(6., 60.);
        s
    }
    pub fn save(&self) -> Result<()> {
        let file = path();
        fs::create_dir_all(file.parent().unwrap())?;
        let tmp = file.with_extension("tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(tmp, file)?;
        Ok(())
    }
}
