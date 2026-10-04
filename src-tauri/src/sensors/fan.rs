//! Read-only hwmon discovery. Manual control is deliberately gated pending safety certification.
use super::{FanController, FanReading};
use std::{collections::HashSet, fs, path::Path};
pub struct SysfsFanController;
impl SysfsFanController {
    pub fn probe() -> Self {
        Self
    }
}
impl FanController for SysfsFanController {
    fn read_all(&self) -> anyhow::Result<Vec<FanReading>> {
        let mut fans = vec![];
        let mut seen = HashSet::new();
        for entry in fs::read_dir("/sys/class/hwmon")?.flatten() {
            let path = entry.path();
            let name = fs::read_to_string(path.join("name")).unwrap_or_else(|_| "Hardware".into());
            let Ok(inputs) = fs::read_dir(&path) else {
                continue;
            };
            for input in inputs.flatten() {
                let filename = input.file_name().to_string_lossy().into_owned();
                let Some(index) = filename
                    .strip_prefix("fan")
                    .and_then(|s| s.strip_suffix("_input"))
                    .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
                else {
                    continue;
                };
                let Ok(canonical) = input.path().canonicalize() else {
                    continue;
                };
                if !seen.insert(canonical.clone()) {
                    continue;
                }
                let label = fs::read_to_string(path.join(format!("fan{index}_label")))
                    .ok()
                    .map(|s| s.trim().to_owned())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| format!("{} · Fan {index}", name.trim()));
                fans.push(FanReading {
                    id: format!("fan:{}", canonical.display()),
                    label,
                    rpm: read_u32(&input.path()),
                    percent: read_u32(&path.join(format!("pwm{index}")))
                        .map(|n| (n.min(255) as f32 / 255. * 100.).round() as u8),
                    writable: false,
                });
            }
        }
        fans.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(fans)
    }
    fn set_percent(&self, _: &str, _: u8) -> anyhow::Result<()> {
        anyhow::bail!("Manual fan control is disabled pending hardware validation")
    }
}
fn read_u32(path: &Path) -> Option<u32> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}
