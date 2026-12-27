use crate::motion::Settings;
use anyhow::Result;
use std::{fs, path::PathBuf};

fn path() -> PathBuf {
    gtk::glib::user_config_dir().join("kotya/settings.json")
}
impl Settings {
    pub fn load() -> Self {
        fs::read(path()).map_or_else(|_| Self::default(), |data| Self::decode(&data))
    }
    fn decode(data: &[u8]) -> Self {
        // An obsolete preset or a mistyped slider must not reset other
        // preferences, especially Pause and Replace pointer.
        let mut s: Self = serde_json::from_slice(data).unwrap_or_else(|_| {
            let Ok(serde_json::Value::Object(mut fields)) = serde_json::from_slice(data) else {
                return Self::default();
            };
            fields.retain(|key, value| {
                serde_json::from_value::<Self>(serde_json::json!({(key): value})).is_ok()
            });
            serde_json::from_value(serde_json::Value::Object(fields)).unwrap_or_default()
        });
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

#[test]
fn recover_valid_preferences_individually_and_clamp_sizes() {
    let s = Settings::decode(
        br#"{
        "face": "Unknown", "gap": false, "enabled": false, "replace": false,
        "size": 68, "cursor_size": 300, "future_option": true
    }"#,
    );
    assert_eq!(
        s,
        Settings {
            enabled: false,
            replace: false,
            size: 68.,
            cursor_size: 200.,
            ..Default::default()
        }
    );
    assert_eq!(Settings::decode(br#"{"cursor_size": 0}"#).cursor_size, 50.);
    assert_eq!(Settings::decode(b"{broken"), Settings::default());
}
