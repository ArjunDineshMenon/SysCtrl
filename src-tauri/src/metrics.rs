// metrics.rs — Prometheus /metrics HTTP exporter for SysCtrl.
//
// Binds a tiny_http server to 127.0.0.1:9184 (localhost only, never 0.0.0.0).
// The port follows the node_exporter convention of using the 9100s range for
// system-metrics exporters.  It is hardcoded for now; a future improvement
// could make it configurable via a CLI flag or config file.
//
// This module deliberately does NOT read sensors itself — it only reads the
// `latest_snapshot` field written by the existing 1 Hz polling loop.  That
// ensures the /metrics endpoint is pure read-only reporting with zero extra
// sensor I/O cost.

use crate::ipc::AppState;
use crate::sensors::SystemSnapshot;
use tauri::Manager;

/// The address the metrics server binds to.  Localhost-only by design.
const METRICS_ADDR: &str = "127.0.0.1:9184";

/// Run the Prometheus metrics HTTP server on the calling thread (blocking).
///
/// Call this from a dedicated `std::thread` — **not** inside the tokio runtime,
/// because `tiny_http` is synchronous/blocking by design.
///
/// On bind failure (e.g. port already in use) the function logs the error and
/// returns immediately so the GUI and existing functionality keep working.
pub fn run_metrics_server(handle: tauri::AppHandle) {
    let server = match tiny_http::Server::http(METRICS_ADDR) {
        Ok(s) => {
            eprintln!(
                "[SysCtrl] Prometheus metrics server listening on http://{METRICS_ADDR}/metrics"
            );
            s
        }
        Err(e) => {
            eprintln!(
                "[SysCtrl] WARNING: could not bind metrics server on {METRICS_ADDR}: {e}\n\
                 The GUI will keep working, but /metrics will not be available."
            );
            return;
        }
    };

    for request in server.incoming_requests() {
        let path = request.url().to_owned();

        if path == "/metrics" {
            // Read the cached snapshot.  None means the first poll hasn't run yet.
            let body = {
                let state = handle.state::<AppState>();
                let guard = state
                    .latest_snapshot
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                match guard.as_ref() {
                    Some(snapshot) => format_metrics(snapshot),
                    None => String::new(), // Valid empty Prometheus response.
                }
            };

            let header = tiny_http::Header::from_bytes("Content-Type", "text/plain; version=0.0.4")
                .expect("static header is valid");

            let response = tiny_http::Response::from_string(body)
                .with_status_code(200)
                .with_header(header);

            if let Err(e) = request.respond(response) {
                eprintln!("[SysCtrl] metrics: failed to send response: {e}");
            }
        } else {
            // Any other path → 404.
            let response = tiny_http::Response::from_string("Not found\n").with_status_code(404);
            if let Err(e) = request.respond(response) {
                eprintln!("[SysCtrl] metrics: failed to send 404: {e}");
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Prometheus text exposition formatter
// ---------------------------------------------------------------------------

/// Serialise a `SystemSnapshot` into Prometheus text exposition format.
///
/// Rules applied:
/// - Every metric has a `# HELP` line and a `# TYPE gauge` line.
/// - `Option` fields that are `None` are silently omitted (no fake 0-values).
/// - Multi-instance metrics (GPUs, disks, fans) use labels per Prometheus convention.
/// - All metric names use the `sysctrl_` prefix and snake_case with unit suffixes.
fn format_metrics(s: &SystemSnapshot) -> String {
    let mut out = String::with_capacity(2048);

    // ── CPU ──────────────────────────────────────────────────────────────────

    push_gauge(
        &mut out,
        "sysctrl_cpu_usage_percent",
        "Current CPU usage percentage",
        s.cpu.usage_percent as f64,
    );

    if let Some(temp) = s.cpu.temp_celsius {
        push_gauge(
            &mut out,
            "sysctrl_cpu_temperature_celsius",
            "Current CPU temperature in degrees Celsius",
            temp as f64,
        );
    }

    if let Some(freq) = s.cpu.freq_mhz {
        push_gauge(
            &mut out,
            "sysctrl_cpu_frequency_mhz",
            "Current CPU frequency in MHz",
            freq as f64,
        );
    }

    // ── GPU (labelled, multi-instance) ───────────────────────────────────────

    for (i, gpu) in s.gpus.iter().enumerate() {
        let idx = i.to_string();
        // Escape the GPU name for use in a label value.
        let name = escape_label_value(&gpu.name);
        let gpu_labels = format!("gpu=\"{idx}\",name=\"{name}\"");

        if let Some(usage) = gpu.usage_percent {
            push_gauge_labelled(
                &mut out,
                "sysctrl_gpu_usage_percent",
                "Current GPU utilisation percentage",
                &gpu_labels,
                usage as f64,
            );
        }

        if let Some(temp) = gpu.temp_celsius {
            push_gauge_labelled(
                &mut out,
                "sysctrl_gpu_temperature_celsius",
                "Current GPU temperature in degrees Celsius",
                &gpu_labels,
                temp as f64,
            );
        }

        if let Some(vram_used) = gpu.vram_used_mb {
            push_gauge_labelled(
                &mut out,
                "sysctrl_gpu_vram_used_mb",
                "GPU VRAM currently in use (MiB)",
                &gpu_labels,
                vram_used as f64,
            );
        }

        if let Some(vram_total) = gpu.vram_total_mb {
            push_gauge_labelled(
                &mut out,
                "sysctrl_gpu_vram_total_mb",
                "Total GPU VRAM capacity (MiB)",
                &gpu_labels,
                vram_total as f64,
            );
        }
    }

    // ── RAM ──────────────────────────────────────────────────────────────────

    push_gauge(
        &mut out,
        "sysctrl_ram_used_mb",
        "RAM currently in use (MiB)",
        s.ram.used_mb as f64,
    );

    push_gauge(
        &mut out,
        "sysctrl_ram_total_mb",
        "Total installed RAM (MiB)",
        s.ram.total_mb as f64,
    );

    push_gauge(
        &mut out,
        "sysctrl_ram_percent",
        "Current RAM usage as a percentage",
        s.ram.percent as f64,
    );

    // ── Disks (labelled, multi-instance) ─────────────────────────────────────

    for disk in &s.disks {
        let device = escape_label_value(&disk.device);
        let mount = disk
            .mount
            .as_deref()
            .map(escape_label_value)
            .unwrap_or_default();
        let disk_labels = format!("device=\"{device}\",mount=\"{mount}\"");

        push_gauge_labelled(
            &mut out,
            "sysctrl_disk_used_bytes",
            "Disk space currently in use (bytes)",
            &disk_labels,
            disk.used_bytes as f64,
        );

        push_gauge_labelled(
            &mut out,
            "sysctrl_disk_total_bytes",
            "Total disk capacity (bytes)",
            &disk_labels,
            disk.total_bytes as f64,
        );
    }

    // ── Fans (labelled, only when RPM data is present) ───────────────────────

    for fan in &s.fans {
        if let Some(rpm) = fan.rpm {
            let label = escape_label_value(&fan.label);
            let fan_labels = format!("label=\"{label}\"");
            push_gauge_labelled(
                &mut out,
                "sysctrl_fan_rpm",
                "Fan speed in revolutions per minute",
                &fan_labels,
                rpm as f64,
            );
        }
        // Fans with no RPM data are intentionally omitted.  Emitting 0 would
        // be misleading (a fan that is physically at 0 RPM vs. one with no
        // sensor data looks identical in Prometheus if both emit 0).
    }

    out
}

// ---------------------------------------------------------------------------
// Prometheus text helpers
// ---------------------------------------------------------------------------

/// Emit `# HELP`, `# TYPE gauge`, and value line for a scalar (non-labelled) metric.
fn push_gauge(out: &mut String, name: &str, help: &str, value: f64) {
    out.push_str(&format!(
        "# HELP {name} {help}\n\
         # TYPE {name} gauge\n\
         {name} {value}\n"
    ));
}

/// Emit `# HELP`, `# TYPE gauge`, and value line for a labelled metric.
///
/// `labels` is a pre-formatted label string, e.g. `gpu="0",name="RTX 4090"`.
/// HELP/TYPE headers are deduplicated so they only appear once even when the
/// same metric name appears multiple times (multiple GPUs, disks, fans).
fn push_gauge_labelled(out: &mut String, name: &str, help: &str, labels: &str, value: f64) {
    // Only emit HELP/TYPE if this metric name hasn't appeared yet in the output.
    let type_marker = format!("# TYPE {name} gauge\n");
    if !out.contains(&type_marker) {
        out.push_str(&format!("# HELP {name} {help}\n"));
        out.push_str(&type_marker);
    }
    out.push_str(&format!("{name}{{{labels}}} {value}\n"));
}

/// Escape a string for safe use inside a Prometheus label value.
///
/// Prometheus text format requires that `\`, `"`, and `\n` are backslash-escaped
/// inside label values.  Any other bytes are passed through unchanged.
fn escape_label_value(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}
