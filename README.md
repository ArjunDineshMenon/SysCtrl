# SysCtrl

[![CI](https://github.com/ArjunDineshMenon/SysCtrl/actions/workflows/ci.yml/badge.svg)](https://github.com/ArjunDineshMenon/SysCtrl/actions/workflows/ci.yml)

A hardware monitor desktop app for Linux. Built with **Tauri 2 + Rust**.
Monitors CPU, GPU, memory, disk, and fan speeds with live graphs,
and lets you control fan PWM via a privileged helper binary (`sysctl-helper`).

---

## Architecture

| Component | Description |
|---|---|
| `src-tauri/` | Main Tauri 2 app (Rust backend + WebView frontend) |
| `sysctl-helper/` | Small privileged helper binary — writes to hwmon sysfs via polkit |
| `dist/` | Frontend HTML/CSS/JS assets |
| `packaging/` | Polkit policy, udev rules, and AppImage build script |

---

## Building locally

**Prerequisites:** Rust stable, Node.js ≥18, and the system libraries below.

```bash
# Install Tauri system dependencies (Ubuntu/Debian)
sudo apt-get install -y \
  build-essential libglib2.0-dev libgtk-3-dev \
  libwebkit2gtk-4.1-dev libayatana-appindicator3-dev \
  librsvg2-dev patchelf

# Install npm deps (provides @tauri-apps/cli)
npm install

# Dev mode
npm run dev

# Production bundles (.deb + .AppImage)
npm run build
```

### Building the helper binary

```bash
cd sysctl-helper
cargo build --release
```

### Manual AppImage build (optional)

```bash
cd packaging
bash build-appimage.sh
```

---

## Installing (from a release)

1. Download `sysctrl_<version>_amd64.deb` (or the `.AppImage`) from the [Releases](../../releases) page.
2. Also download `sysctl-helper`, `com.sysctl.helper.policy`, and `99-sysctl.rules`.

```bash
# Install the deb (installs sysctrl binary)
sudo dpkg -i sysctrl_*.deb

# Install the privileged helper
sudo install -m 755 sysctl-helper /usr/local/bin/sysctl-helper

# Install polkit policy
sudo install -m 644 com.sysctl.helper.policy \
  /usr/share/polkit-1/actions/

# Install udev rules and reload
sudo install -m 644 99-sysctl.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules && sudo udevadm trigger

# Verify fan control works
pkexec com.sysctl.helper.set-fan /sys/class/hwmon/hwmon3/pwm1 128
```

---

## CI/CD

### What CI checks (runs on every push and pull request to `main`)

| Step | What it does |
|---|---|
| **rustfmt** | `cargo fmt --check` on both crates — fails if code isn't formatted |
| **clippy** | `cargo clippy --all-targets` on both crates — warnings visible but don't block |
| **cargo check** | Full type-check on both crates |
| **cargo test** | Runs the test suite on both crates (currently 0 tests — will pass) |

Both `src-tauri/` and `sysctl-helper/` are checked independently, with
separate build caches so a change to one doesn't invalidate the other's cache.

### Cutting a new release

1. Update the version in `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`.
2. Commit and push.
3. Push a semver tag:

```bash
git tag v0.2.0
git push origin v0.2.0
```

The release workflow (`.github/workflows/release.yml`) will automatically:
- Build the `sysctl-helper` binary in release mode
- Build the Tauri `.deb` and `.AppImage` bundles
- Create a GitHub Release for the tag with auto-generated release notes
- Attach all artifacts: `.deb`, `.AppImage`, `sysctl-helper`, polkit policy, and udev rules
