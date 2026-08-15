# SysCtrl

A real-time system monitor and hardware inspector for Linux, built with Tauri 2 and Rust.

SysCtrl reports live CPU, GPU, RAM, disk, and fan telemetry from your actual hardware — no mock data, no placeholders — across a clean three-page interface, with configurable desktop alerts and a Prometheus-compatible metrics endpoint for anyone who wants to plug it into a real monitoring stack.

![CI](https://github.com/ArjunDineshMenon/SysCtrl/actions/workflows/ci.yml/badge.svg)

---

## Features

### Specifications (landing page)
A static hardware profile of the machine — the kind of information you'd normally dig for across `neofetch`, `lscpu`, and `dmidecode` output:
- Hostname, OS, kernel, architecture
- Motherboard vendor/model, BIOS version and date
- CPU model, physical/logical core count, base and max clock speed, L3 cache
- GPU model, VRAM, driver version, max clock — integrated vs. discrete clearly labeled
- RAM total capacity (type/speed when available — see [Known Limitations](#known-limitations))
- Per-disk model, mount point, and capacity

Fetched once on boot — this data doesn't change while the app runs, so it isn't re-polled every second like the live pages are.

### Overview
Live, continuously updating readings:
- CPU and RAM usage/temperature as circular gauges
- Per-GPU usage, temperature, clock, and VRAM
- Fan RPM, with **working speed control** on hardware that exposes a writable PWM interface — writes are routed through a separate privileged helper binary (see [Fan Control](#fan-control)), never by running the GUI as root
- Live disk usage per mount point

### Graphs
One card per metric — CPU/GPU usage and temperature, CPU/GPU clock speed, RAM usage, per-disk usage — each with a labeled Y-axis, a labeled time axis, and the current value shown as a large number. Switchable time range (1 minute / 5 minutes / 1 hour) applies to every card at once.

### Alerts
Configurable temperature and disk-usage thresholds that fire real desktop notifications (via Tauri's native notification API) when crossed. Debounced so a value sitting above threshold doesn't spam a notification every second — it fires once on the crossing, then resets once the value drops back below.

### Prometheus metrics endpoint
A lightweight HTTP server exposes the same sensor data your GUI displays, in standard Prometheus text exposition format, for scraping by a real monitoring stack.

```
GET http://127.0.0.1:9184/metrics
```

Bound to `127.0.0.1` only — not reachable from the network. See [Monitoring with Prometheus](#monitoring-with-prometheus) below for a full setup walkthrough.

---

## Hardware support

| Component | Vendors supported | Notes |
|---|---|---|
| CPU | Intel, AMD | Temperature via `coretemp`/`k10temp` hwmon drivers |
| GPU | AMD, Intel (integrated & discrete), NVIDIA, Apple Silicon (Asahi Linux) | Usage/temp availability varies by driver — see limitations below |
| RAM | Any | Total capacity always available; type/speed require optional privileged access |
| Storage | Any block device exposed via `/proc`/`sysfs` | NVMe, SATA SSD, HDD, auto-labeled by type |
| Fans | Motherboard headers (via `it87`/`nct6775` hwmon) and GPU fan headers | Read-only unless a writable `pwm*` sysfs file is present |

---

## Architecture

- **Backend:** Rust, Tauri 2. One sensor module per hardware category (`sensors/cpu.rs`, `sensors/gpu_amd.rs`, `sensors/gpu_intel.rs`, `sensors/gpu_nvidia.rs`, `sensors/gpu_apple.rs`, `sensors/disk.rs`, `sensors/fan.rs`), each reading directly from Linux sysfs/procfs — no vendor SDKs beyond NVML for NVIDIA. A 1-second polling loop pushes live data to the frontend via Tauri events; static specs are fetched once on boot via a separate command.
- **Frontend:** Vanilla HTML/CSS/JS, no framework, no build step. Talks to the backend exclusively through Tauri's `invoke`/`event` bridge.
- **Privileged helper:** A separate, minimal binary (`sysctl-helper`) handles the one operation that needs root — writing fan PWM values — invoked via `pkexec` with strict path/value validation. The main GUI process never runs as root.

```
sysctl-helper/     — standalone privileged CLI, fan PWM writes only
src-tauri/          — main Tauri app (Rust backend)
  src/sensors/       — one module per hardware category
  src/ipc.rs          — Tauri commands + polling loop
  src/specs.rs        — static hardware profile logic
dist/index.html     — entire frontend, single file
packaging/           — polkit policy, udev rules, AppImage build script
.github/workflows/   — CI (lint/check on every push) and release (build + publish on tag)
```

---

## Building and running

Requires Rust (via [rustup](https://rustup.rs)) and Tauri's Linux system dependencies:

```bash
sudo apt install -y libglib2.0-dev libgtk-3-dev libwebkit2gtk-4.1-dev \
  libayatana-appindicator3-dev librsvg2-dev patchelf build-essential
```

```bash
cd src-tauri
cargo run
```

For UI/layout work without needing real sensor hardware, run with synthetic data:

```bash
cargo run -- --mock
```

### Producing a release build

```bash
cd src-tauri
cargo build --release
```

Or push a tag matching `v*.*.*` to trigger the release workflow, which builds `.deb` and `.AppImage` bundles automatically and attaches them to a GitHub Release — see [CI/CD](#cicd).

---

## Fan control

Reading fan speed works out of the box. Writing (setting a target speed) requires a one-time install of the privileged helper:

```bash
cd sysctl-helper
cargo build --release
sudo cp target/release/sysctl-helper /usr/local/bin/sysctl-helper
sudo chmod 755 /usr/local/bin/sysctl-helper
sudo cp ../packaging/com.sysctl.helper.policy /usr/share/polkit-1/actions/
```

The main app invokes this helper via `pkexec` whenever a fan slider is adjusted:

```
pkexec com.sysctl.helper.set-fan /sys/class/hwmon/hwmon3/pwm1 128
```

`allow_active: yes` in the polkit policy means the active local session isn't re-prompted for a password on every change — fan sliders are debounced (300ms) specifically because each `pkexec` call carries real overhead even without a visible prompt.

Optionally, install the udev rule for direct (no-`pkexec`) write access on supported hardware:

```bash
sudo cp packaging/99-sysctl.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules && sudo udevadm trigger
```

---

## Monitoring with Prometheus

SysCtrl's `/metrics` endpoint follows the same convention as `node_exporter` — point any Prometheus instance at it:

```yaml
# /etc/prometheus/prometheus.yml
scrape_configs:
  - job_name: 'sysctrl'
    scrape_interval: 5s
    static_configs:
      - targets: ['127.0.0.1:9184']
```

```bash
sudo systemctl restart prometheus
```

Verify at `http://localhost:9090/classic/targets` — the `sysctrl` job should show **State: UP**. From there, query any exposed metric (`sysctrl_cpu_usage_percent`, `sysctrl_gpu_temperature_celsius{gpu="0"}`, `sysctrl_ram_percent`, `sysctrl_disk_used_bytes{device="..."}`, `sysctrl_fan_rpm{label="..."}`) directly in Prometheus, or connect Grafana on top for dashboards.

Metrics for a sensor that returns no data (e.g. an unsupported GPU usage reading) are **omitted entirely**, never reported as a false `0` — a missing reading and a genuine zero are different things, and this endpoint doesn't conflate them.

---

## CI/CD

Every push and pull request runs:
- `cargo fmt --check` — formatting
- `cargo clippy` — lint
- `cargo check` — compiles cleanly
- `cargo test` — (test coverage is a future improvement; currently a no-op)

...against both the main app and the `sysctl-helper` crate, on a clean Ubuntu runner.

To cut a release, push a version tag:

```bash
git tag v0.2.0
git push origin v0.2.0
```

This triggers a build of both crates, produces `.deb` and `.AppImage` bundles, and publishes them as a GitHub Release with the fan-control packaging files attached.

---

## Known limitations

- **RAM type/speed/slot info** requires `dmidecode`, which needs root. SysCtrl tries running it directly; if that's not possible (the normal case for an unprivileged desktop app), those fields report as unavailable rather than blocking startup or prompting for a password just to load a specs page.
- **Intel integrated GPU usage** depends on `intel_gpu_top`, which itself needs root or `CAP_PERFMON` on many kernels. Without it, Intel GPU usage reports as unavailable while temperature (read from sysfs directly) still works.
- **Apple Silicon (Asahi) GPU support** is best-effort — usage/clock reporting on this platform is still maturing upstream.
- Developed and CI-tested on Linux; a Windows machine can compile and run the Tauri shell for frontend iteration, but hardware sensor backends are Linux-only by design (they read directly from `/sys` and `/proc`).

---

## License

MIT — see [LICENSE](LICENSE) for details.