use crate::{ipc::AppState, sensors::SystemSnapshot};
use std::{sync::atomic::Ordering, time::Duration};
use tauri::Manager;

pub fn run_metrics_server(handle: tauri::AppHandle) {
    let mut server: Option<(u16, tiny_http::Server)> = None;
    let mut failed_port = None;
    loop {
        let state = handle.state::<AppState>();
        if state.stop.load(Ordering::Relaxed) {
            return;
        }
        let settings = state
            .settings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if !settings.metrics_enabled {
            server = None;
            failed_port = None;
            *state
                .metrics_status
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = "disabled".into();
        } else if server
            .as_ref()
            .is_none_or(|(port, _)| *port != settings.metrics_port)
            && failed_port != Some(settings.metrics_port)
        {
            server = None;
            match tiny_http::Server::http(("127.0.0.1", settings.metrics_port)) {
                Ok(s) => {
                    server = Some((settings.metrics_port, s));
                    failed_port = None;
                    *state
                        .metrics_status
                        .lock()
                        .unwrap_or_else(|e| e.into_inner()) =
                        format!("http://127.0.0.1:{}/metrics", settings.metrics_port);
                }
                Err(_) => {
                    failed_port = Some(settings.metrics_port);
                    *state.metrics_status.lock().unwrap_or_else(|e| e.into_inner()) = "Port unavailable. Choose a different port or toggle the exporter off and on.".into();
                }
            }
        }
        if let Some((_, active)) = &server {
            if let Ok(Some(request)) = active.recv_timeout(Duration::from_millis(500)) {
                let (body, code) = if request.method() != &tiny_http::Method::Get {
                    ("Method not allowed\n".into(), 405)
                } else if request.url() != "/metrics" {
                    ("Not found\n".into(), 404)
                } else {
                    let snapshot = state
                        .latest_snapshot
                        .lock()
                        .unwrap_or_else(|e| e.into_inner());
                    match snapshot.as_ref() {
                        Some(s)
                            if crate::sensors::now_ms().saturating_sub(s.timestamp_ms) <= 5_000 =>
                        {
                            (format_metrics(s), 200)
                        }
                        Some(_) => ("Telemetry is stale\n".into(), 503),
                        None => ("Sensors are starting\n".into(), 503),
                    }
                };
                let response = tiny_http::Response::from_string(body)
                    .with_status_code(code)
                    .with_header(
                        tiny_http::Header::from_bytes("Content-Type", "text/plain; version=0.0.4")
                            .expect("valid static header"),
                    );
                let _ = request.respond(response);
            }
        } else {
            std::thread::sleep(Duration::from_millis(500));
        }
    }
}
fn escape(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}
fn metric(out: &mut String, name: &str, labels: &str, value: f64) {
    if value.is_finite() {
        out.push_str(&format!("sysctrl_{name}{labels} {value}\n"));
    }
}
pub fn format_metrics(s: &SystemSnapshot) -> String {
    let mut out = String::new();
    if let Some(v) = s.cpu.usage_percent {
        metric(&mut out, "cpu_usage_percent", "", v as f64);
    }
    if let Some(v) = s.cpu.temp_celsius {
        metric(&mut out, "cpu_temperature_celsius", "", v as f64);
    }
    if let Some(v) = s.cpu.freq_mhz {
        metric(&mut out, "cpu_frequency_mhz", "", v as f64);
    }
    if let Some(v) = s.ram.percent {
        metric(&mut out, "ram_percent", "", v as f64);
        metric(&mut out, "ram_used_mb", "", s.ram.used_mb as f64);
        metric(&mut out, "ram_total_mb", "", s.ram.total_mb as f64);
    }
    for gpu in &s.gpus {
        let labels = format!(
            "{{gpu=\"{}\",name=\"{}\"}}",
            escape(&gpu.id),
            escape(&gpu.name)
        );
        if let Some(v) = gpu.usage_percent {
            metric(&mut out, "gpu_usage_percent", &labels, v as f64);
        }
        if let Some(v) = gpu.temp_celsius {
            metric(&mut out, "gpu_temperature_celsius", &labels, v as f64);
        }
        if let Some(v) = gpu.vram_used_mb {
            metric(&mut out, "gpu_vram_used_mb", &labels, v as f64);
        }
        if let Some(v) = gpu.vram_total_mb {
            metric(&mut out, "gpu_vram_total_mb", &labels, v as f64);
        }
    }
    for disk in &s.disks {
        let labels = format!(
            "{{device=\"{}\",mount=\"{}\"}}",
            escape(&disk.device),
            escape(disk.mount.as_deref().unwrap_or_default())
        );
        metric(
            &mut out,
            "disk_total_bytes",
            &labels,
            disk.total_bytes as f64,
        );
        metric(&mut out, "disk_used_bytes", &labels, disk.used_bytes as f64);
    }
    for fan in &s.fans {
        if let Some(v) = fan.rpm {
            metric(
                &mut out,
                "fan_rpm",
                &format!(
                    "{{id=\"{}\",label=\"{}\"}}",
                    escape(&fan.id),
                    escape(&fan.label)
                ),
                v as f64,
            );
        }
    }
    for network in &s.networks {
        let labels = format!("{{interface=\"{}\"}}", escape(&network.name));
        if let Some(v) = network.received_bytes_per_sec {
            metric(&mut out, "network_receive_bytes_per_second", &labels, v);
        }
        if let Some(v) = network.transmitted_bytes_per_sec {
            metric(&mut out, "network_transmit_bytes_per_second", &labels, v);
        }
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unavailable_is_omitted_and_real_zero_is_preserved() {
        let mut s = SystemSnapshot::default();
        assert!(!format_metrics(&s).contains("cpu_usage"));
        s.cpu.usage_percent = Some(0.);
        assert!(format_metrics(&s).contains("sysctrl_cpu_usage_percent 0\n"));
    }
    #[test]
    fn labels_are_escaped() {
        assert_eq!(escape("a\"b\\c\nd"), "a\\\"b\\\\c\\nd");
    }
}
