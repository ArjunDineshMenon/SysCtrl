//! One fixed worker per collector. A stuck vendor read never blocks the UI or other devices.
use crate::sensors::*;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

#[derive(Clone)]
struct Sample<T> {
    value: Option<T>,
    at: Option<u64>,
    error: Option<String>,
}
impl<T> Default for Sample<T> {
    fn default() -> Self {
        Self {
            value: None,
            at: None,
            error: None,
        }
    }
}
type Cache<T> = Arc<Mutex<Sample<T>>>;
fn worker<T: Clone + Send + 'static>(
    stop: Arc<AtomicBool>,
    name: String,
    mut read: impl FnMut() -> anyhow::Result<T> + Send + 'static,
) -> Cache<T> {
    let cache = Arc::new(Mutex::new(Sample::default()));
    let output = cache.clone();
    let failed = cache.clone();
    if let Err(error) = std::thread::Builder::new().name(name).spawn(move || {
        let mut failures: u32 = 0;
        while !stop.load(Ordering::Relaxed) {
            let result = read();
            let delay = if result.is_ok() {
                failures = 0;
                1
            } else {
                failures = failures.saturating_add(1);
                (1u64 << failures.min(4)).min(16)
            };
            let mut guard = output.lock().unwrap_or_else(|e| e.into_inner());
            match result {
                Ok(value) => {
                    guard.value = Some(value);
                    guard.at = Some(now_ms());
                    guard.error = None;
                }
                Err(e) => {
                    log::warn!("Collector failed: {e:#}");
                    guard.error =
                        Some("Sensor read failed. Check hardware support and permissions.".into());
                }
            }
            drop(guard);
            for _ in 0..delay * 10 {
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }) {
        failed.lock().unwrap_or_else(|e| e.into_inner()).error = Some(error.to_string());
    }
    cache
}
fn sample<T: Clone>(
    cache: &Cache<T>,
    id: &str,
    timestamp: u64,
    statuses: &mut Vec<CollectorStatus>,
) -> Option<T> {
    let guard = cache.lock().unwrap_or_else(|e| e.into_inner());
    let fresh = guard.error.is_none()
        && guard
            .at
            .is_some_and(|at| timestamp.saturating_sub(at) <= 3_000);
    statuses.push(CollectorStatus {
        id: id.into(),
        sampled_at_ms: guard.at,
        status: if fresh {
            "available"
        } else if guard.at.is_some() {
            "stale"
        } else if guard.error.is_some() {
            "unavailable"
        } else {
            "initializing"
        }
        .into(),
        message: guard
            .error
            .clone()
            .or_else(|| (!fresh).then_some("Waiting for a current sensor reading".into())),
    });
    fresh.then(|| guard.value.clone()).flatten()
}
struct GpuEntry {
    id: String,
    name: String,
    cache: Cache<GpuReading>,
    active: bool,
    replacement: std::sync::mpsc::SyncSender<Box<dyn GpuSensor>>,
}
struct GpuCollectors {
    entries: Arc<Mutex<Vec<GpuEntry>>>,
}
impl GpuCollectors {
    fn start(initial: Vec<Box<dyn GpuSensor>>, stop: Arc<AtomicBool>, demo: bool) -> Self {
        let entries = Arc::new(Mutex::new(Vec::new()));
        Self::reconcile(&entries, initial, &stop);
        if !demo {
            let registry = entries.clone();
            if let Err(e) = std::thread::Builder::new()
                .name("gpu-discovery".into())
                .spawn(move || {
                    while !stop.load(Ordering::Relaxed) {
                        // A vendor initialization failure can affect discovery, but never core telemetry.
                        let discovered = crate::sensors::probe_gpus();
                        Self::reconcile(&registry, discovered, &stop);
                        for _ in 0..300 {
                            if stop.load(Ordering::Relaxed) {
                                return;
                            }
                            std::thread::sleep(Duration::from_millis(100));
                        }
                    }
                })
            {
                log::warn!("GPU discovery unavailable: {e}");
            }
        }
        Self { entries }
    }
    fn reconcile(
        registry: &Arc<Mutex<Vec<GpuEntry>>>,
        discovered: Vec<Box<dyn GpuSensor>>,
        stop: &Arc<AtomicBool>,
    ) {
        let mut entries = registry.lock().unwrap_or_else(|e| e.into_inner());
        for entry in entries.iter_mut() {
            entry.active = false;
        }
        for gpu in discovered {
            let id = gpu.id();
            if let Some(entry) = entries.iter_mut().find(|entry| entry.id == id) {
                entry.active = true;
                entry.name = gpu.name().to_owned();
                // Replace a driver handle after reconnection without adding a second worker.
                let _ = entry.replacement.try_send(gpu);
                continue;
            }
            // Fixed upper bound prevents worker growth during repeated device changes.
            if entries.len() >= 32 {
                log::warn!("GPU collector limit reached; restart to clear disconnected devices");
                continue;
            }
            let name = gpu.name().to_owned();
            let (replacement, receiver) = std::sync::mpsc::sync_channel(1);
            let mut sensor = gpu;
            let cache = worker(stop.clone(), id.clone(), move || {
                if let Ok(latest) = receiver.try_recv() {
                    sensor = latest;
                }
                sensor.read()
            });
            entries.push(GpuEntry {
                id,
                name,
                cache,
                active: true,
                replacement,
            });
        }
    }
    fn read(&self, now: u64, statuses: &mut Vec<CollectorStatus>) -> Vec<GpuReading> {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .filter(|entry| entry.active)
            .map(|entry| {
                sample(&entry.cache, &entry.id, now, statuses).unwrap_or_else(|| GpuReading {
                    id: entry.id.clone(),
                    name: entry.name.clone(),
                    usage_percent: None,
                    temp_celsius: None,
                    clock_mhz: None,
                    is_integrated: None,
                    vram_used_mb: None,
                    vram_total_mb: None,
                    vram_type: None,
                })
            })
            .collect()
    }
}
pub struct Collectors {
    cpu: Cache<CpuReading>,
    gpus: GpuCollectors,
    fans: Cache<Vec<FanReading>>,
    disks: Cache<Vec<DiskReading>>,
    telemetry: Cache<(RamReading, Vec<NetworkReading>, Vec<BatteryReading>)>,
    demo: bool,
}
impl Collectors {
    pub fn start(backends: DetectedBackends, stop: Arc<AtomicBool>, demo: bool) -> Self {
        let cpu = worker(stop.clone(), "cpu".into(), move || backends.cpu.read());
        let gpus = GpuCollectors::start(backends.gpus, stop.clone(), demo);
        let fans = worker(stop.clone(), "fans".into(), move || backends.fan.read_all());
        let disks = worker(stop.clone(), "disks".into(), move || {
            backends.disks.read_all()
        });
        let mut common = common::CommonTelemetry::new();
        let telemetry = worker(stop, "telemetry".into(), move || common.read());
        Self {
            cpu,
            gpus,
            fans,
            disks,
            telemetry,
            demo,
        }
    }
    pub fn snapshot(&self) -> SystemSnapshot {
        let now = now_ms();
        let mut statuses = vec![];
        let cpu = sample(&self.cpu, "cpu", now, &mut statuses).unwrap_or_default();
        let gpus = self.gpus.read(now, &mut statuses);
        let fans = sample(&self.fans, "fans", now, &mut statuses).unwrap_or_default();
        let disks = sample(&self.disks, "disks", now, &mut statuses).unwrap_or_default();
        let (ram, networks, batteries) =
            sample(&self.telemetry, "telemetry", now, &mut statuses).unwrap_or_default();
        SystemSnapshot {
            timestamp_ms: now,
            demo: self.demo,
            cpu,
            gpus,
            fans,
            disks,
            ram,
            networks,
            batteries,
            collectors: statuses,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    struct TestGpu(String);
    impl GpuSensor for TestGpu {
        fn id(&self) -> String {
            self.0.clone()
        }
        fn name(&self) -> &str {
            "Test GPU"
        }
        fn read(&self) -> anyhow::Result<GpuReading> {
            anyhow::bail!("Disconnected")
        }
    }
    fn gpu(id: &str) -> Box<dyn GpuSensor> {
        Box::new(TestGpu(id.into()))
    }
    #[test]
    fn gpu_reconnection_reuses_workers_and_device_churn_is_bounded() {
        let entries = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(true));
        GpuCollectors::reconcile(&entries, vec![gpu("a"), gpu("b")], &stop);
        let cache = entries.lock().unwrap()[0].cache.clone();
        GpuCollectors::reconcile(&entries, vec![gpu("b")], &stop);
        assert!(!entries.lock().unwrap()[0].active);
        GpuCollectors::reconcile(&entries, vec![gpu("a")], &stop);
        assert!(Arc::ptr_eq(&cache, &entries.lock().unwrap()[0].cache));
        assert_eq!(entries.lock().unwrap().len(), 2);
        GpuCollectors::reconcile(
            &entries,
            (0..100).map(|n| gpu(&format!("device:{n}"))).collect(),
            &stop,
        );
        assert_eq!(entries.lock().unwrap().len(), 32);
    }
    #[test]
    fn stale_and_failed_values_are_not_returned_as_fresh() {
        let c = Arc::new(Mutex::new(Sample {
            value: Some(42),
            at: Some(10),
            error: None,
        }));
        let mut statuses = vec![];
        assert_eq!(sample(&c, "test", 11, &mut statuses), Some(42));
        assert_eq!(sample(&c, "test", 4010, &mut statuses), None);
        c.lock().unwrap().error = Some("denied".into());
        assert_eq!(sample(&c, "test", 12, &mut statuses), None);
    }
}
