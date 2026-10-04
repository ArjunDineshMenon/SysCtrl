use serde::{Deserialize, Serialize};
use std::{io::Write, path::Path};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AlertThresholds {
    pub cpu_temp_celsius: f32,
    pub gpu_temp_celsius: f32,
    pub disk_percent_full: f32,
    pub enabled: bool,
}
impl Default for AlertThresholds {
    fn default() -> Self {
        Self {
            cpu_temp_celsius: 85.0,
            gpu_temp_celsius: 90.0,
            disk_percent_full: 90.0,
            enabled: true,
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub schema_version: u32,
    pub theme: String,
    pub close_to_tray: bool,
    pub metrics_enabled: bool,
    pub metrics_port: u16,
    pub alerts: AlertThresholds,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: 1,
            theme: "system".into(),
            close_to_tray: false,
            metrics_enabled: false,
            metrics_port: 9184,
            alerts: AlertThresholds::default(),
        }
    }
}
impl Settings {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != 1 {
            return Err("Unsupported settings version".into());
        }
        if !["system", "dark", "light"].contains(&self.theme.as_str()) {
            return Err("Invalid theme".into());
        }
        if self.metrics_port < 1024 {
            return Err("Metrics port must be between 1024 and 65535".into());
        }
        for (label, value, min, max) in [
            ("CPU temperature", self.alerts.cpu_temp_celsius, 30., 120.),
            ("GPU temperature", self.alerts.gpu_temp_celsius, 30., 120.),
            ("Disk usage", self.alerts.disk_percent_full, 1., 100.),
        ] {
            if !value.is_finite() || !(min..=max).contains(&value) {
                return Err(format!("{label} must be between {min} and {max}"));
            }
        }
        Ok(())
    }
    pub fn load(path: &Path) -> Result<Self, String> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let settings: Self =
            serde_json::from_slice(&std::fs::read(path).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        settings.validate()?;
        Ok(settings)
    }
    pub fn save(&self, path: &Path) -> Result<(), String> {
        self.validate()?;
        let dir = path.parent().ok_or("Settings directory unavailable")?;
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let mut file = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
        file.write_all(&serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        file.as_file().sync_all().map_err(|e| e.to_string())?;
        file.persist(path).map_err(|e| e.to_string())?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_thresholds_and_schema() {
        let mut s = Settings::default();
        s.alerts.cpu_temp_celsius = f32::NAN;
        assert!(s.validate().is_err());
        s = Settings::default();
        s.schema_version = 999;
        assert!(s.validate().is_err());
    }
    #[test]
    fn settings_round_trip_and_atomic_replacement() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut s = Settings::default();
        s.save(&path).unwrap();
        s.theme = "light".into();
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path).unwrap().theme, "light");
    }
    #[test]
    fn corrupt_settings_are_reported() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, "bad json").unwrap();
        assert!(Settings::load(&path).is_err());
    }
}
