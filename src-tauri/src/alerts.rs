//! Pure alert state machine keyed by hardware identity.
use crate::{sensors::SystemSnapshot, settings::AlertThresholds};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Serialize)]
pub struct AlertEvent {
    pub timestamp_ms: u64,
    pub device_id: String,
    pub title: String,
    pub message: String,
}
#[derive(Default)]
struct Alarm {
    since: Option<u64>,
    active: bool,
    last_fired: Option<u64>,
    last_observed: Option<u64>,
}
#[derive(Default)]
pub struct AlertEngine {
    states: HashMap<String, Alarm>,
}
impl AlertEngine {
    pub fn reset(&mut self) {
        self.states.clear();
    }
    pub fn check(
        &mut self,
        snapshot: &SystemSnapshot,
        thresholds: &AlertThresholds,
    ) -> Vec<AlertEvent> {
        if !thresholds.enabled || snapshot.demo {
            self.reset();
            return vec![];
        }
        let mut readings = vec![(
            "cpu".into(),
            "CPU temperature".into(),
            snapshot.cpu.temp_celsius,
            thresholds.cpu_temp_celsius,
            3.,
            "°C",
        )];
        for gpu in &snapshot.gpus {
            readings.push((
                gpu.id.clone(),
                format!("{} temperature", gpu.name),
                gpu.temp_celsius,
                thresholds.gpu_temp_celsius,
                3.,
                "°C",
            ));
        }
        for disk in &snapshot.disks {
            let value = (disk.total_bytes > 0)
                .then(|| disk.used_bytes as f32 / disk.total_bytes as f32 * 100.0);
            readings.push((
                disk.id.clone(),
                format!("{} storage", disk.mount.as_deref().unwrap_or(&disk.device)),
                value,
                thresholds.disk_percent_full,
                2.,
                "%",
            ));
        }
        let mut seen = HashSet::new();
        let mut events = vec![];
        for (id, title, value, threshold, hysteresis, unit) in readings {
            seen.insert(id.clone());
            let state = self.states.entry(id.clone()).or_default();
            if state
                .last_observed
                .is_some_and(|t| snapshot.timestamp_ms.saturating_sub(t) > 3_500)
            {
                // Sleep/resume and missed collection intervals cannot count as sustained readings.
                state.since = None;
            }
            state.last_observed = Some(snapshot.timestamp_ms);
            let Some(value) = value.filter(|v| v.is_finite()) else {
                state.since = None;
                continue;
            };
            if value <= threshold - hysteresis {
                state.active = false;
                state.since = None;
            } else if value > threshold && !state.active {
                let since = *state.since.get_or_insert(snapshot.timestamp_ms);
                if snapshot.timestamp_ms.saturating_sub(since) >= 5_000
                    && state
                        .last_fired
                        .is_none_or(|t| snapshot.timestamp_ms.saturating_sub(t) >= 300_000)
                {
                    state.active = true;
                    state.last_fired = Some(snapshot.timestamp_ms);
                    events.push(AlertEvent {
                        timestamp_ms: snapshot.timestamp_ms,
                        device_id: id,
                        title,
                        message: format!(
                            "Reading is {value:.0}{unit}; your threshold is {threshold:.0}{unit}."
                        ),
                    });
                }
            } else if !state.active {
                state.since = None;
            }
        }
        self.states.retain(|id, _| seen.contains(id));
        events
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::sensors::DiskReading;
    fn disk(id: &str, used: u64) -> DiskReading {
        DiskReading {
            id: id.into(),
            device: id.into(),
            model: None,
            mount: None,
            total_bytes: 100,
            used_bytes: used,
            read_rate_mbps: None,
            write_rate_mbps: None,
        }
    }
    #[test]
    fn sustained_crossing_hysteresis_and_cooldown() {
        let mut e = AlertEngine::default();
        let t = AlertThresholds::default();
        let mut s = SystemSnapshot::default();
        s.cpu.temp_celsius = Some(86.);
        assert!(e.check(&s, &t).is_empty());
        for time in [1_000, 2_000, 3_000, 4_000] {
            s.timestamp_ms = time;
            assert!(e.check(&s, &t).is_empty());
        }
        s.timestamp_ms = 5_000;
        assert_eq!(e.check(&s, &t).len(), 1);
        s.cpu.temp_celsius = Some(84.);
        s.timestamp_ms = 6_000;
        assert!(e.check(&s, &t).is_empty());
        s.cpu.temp_celsius = Some(81.);
        e.check(&s, &t);
        s.cpu.temp_celsius = Some(90.);
        s.timestamp_ms = 7_000;
        e.check(&s, &t);
        s.timestamp_ms = 12_000;
        assert!(e.check(&s, &t).is_empty());
        for time in (300_000..305_000).step_by(1000) {
            s.timestamp_ms = time;
            assert!(e.check(&s, &t).is_empty());
        }
        s.timestamp_ms = 305_000;
        assert_eq!(e.check(&s, &t).len(), 1);
    }
    #[test]
    fn reordering_does_not_move_alarm_state() {
        let mut e = AlertEngine::default();
        let t = AlertThresholds::default();
        let mut s = SystemSnapshot {
            disks: vec![disk("a", 95), disk("b", 10)],
            ..Default::default()
        };
        e.check(&s, &t);
        s.disks.reverse();
        for time in [1_000, 2_000, 3_000, 4_000] {
            s.timestamp_ms = time;
            assert!(e.check(&s, &t).is_empty());
        }
        s.timestamp_ms = 5_000;
        let events = e.check(&s, &t);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].device_id, "a");
        assert!(e.check(&s, &t).is_empty());
    }
    #[test]
    fn missing_sample_breaks_sustained_crossing() {
        let mut e = AlertEngine::default();
        let t = AlertThresholds::default();
        let mut s = SystemSnapshot::default();
        s.cpu.temp_celsius = Some(90.);
        e.check(&s, &t);
        s.timestamp_ms = 4_000;
        s.cpu.temp_celsius = None;
        e.check(&s, &t);
        s.timestamp_ms = 5_000;
        s.cpu.temp_celsius = Some(90.);
        assert!(e.check(&s, &t).is_empty());
    }
    #[test]
    fn sleep_time_cannot_trigger_a_sustained_alert() {
        let mut e = AlertEngine::default();
        let t = AlertThresholds::default();
        let mut s = SystemSnapshot::default();
        s.cpu.temp_celsius = Some(90.);
        e.check(&s, &t);
        s.timestamp_ms = 60_000;
        assert!(e.check(&s, &t).is_empty());
        for time in [61_000, 62_000, 63_000, 64_000] {
            s.timestamp_ms = time;
            assert!(e.check(&s, &t).is_empty());
        }
        s.timestamp_ms = 65_000;
        assert_eq!(e.check(&s, &t).len(), 1);
    }
}
