# Plan: Complete Fan Speed Write Path for SysCtrl

## Part 1: Verify and Fix the Backend Write Path

### fan.rs `set_percent()` — Verification Results

All four requirements are already correctly implemented:

1. **No direct sysfs write from main process** — ✅ `set_percent()` (line 235) invokes `pkexec` to launch the privileged helper; it never writes to `/sys/class/hwmon/.../pwmN` directly.

2. **Correct pkexec invocation with percent→PWM conversion** — ✅ Lines 256-264 use `Command::new("pkexec").args(["/usr/local/bin/sysctl-helper", "set-fan", &pwm_path_str, &pwm_value.to_string()])`. Line 250 converts 0-100% → 0-255 PWM: `((percent as f32 / 100.0) * 255.0).round() as u32`.

3. **Exit status check with proper error** — ✅ Lines 277-284 check `!output.status.success()` and `bail!` with the helper's stderr and exit code.

4. **`writable` flag correctness** — ✅ In `scan_hwmon_dir()` (line 176-181), `pwm_path` is `Some(...)` only when `pwm_file.exists()`. In `read_all()` (line 210-218), `writable` is `true` only when `pwm_path` is `Some`. Fans without a pwmN file correctly report `writable: false`.

**Conclusion: No changes needed in fan.rs.**

### sysctl-helper/src/main.rs — Verification Results

1. **Strict path validation** — ✅ The `validate_pwm_path()` function (lines 83-116) implements three layers:
   - Rejects paths containing `..` (line 85-88) — blocks traversal attacks like `/sys/class/hwmon/hwmon3/../../../etc/passwd`
   - Requires prefix `/sys/class/hwmon/` or `/sys/class/drm/` (lines 91-98) — rejects `/etc/passwd`
   - Requires final filename component to match `pwm[0-9]+` via `is_valid_pwm_filename()` (lines 101-115, 121-129) — rejects non-pwm files

   Mental test against `/etc/passwd`: fails prefix check (line 92). Against `/sys/class/hwmon/hwmon3/../../../etc/passwd`: fails `..` check (line 85). Both correctly rejected with nonzero exit and clear stderr.

2. **Value validation 0-255** — ✅ Lines 53-63 parse the value and reject out-of-range or non-integer values with `process::exit(1)` and a clear stderr message.

3. **Success: write + exit 0 + no output** — ✅ Line 66 writes the value; lines 71-72 confirm no output and exit 0 on success.

**Conclusion: No changes needed in sysctl-helper/src/main.rs.**

### 99-sysctl.rules — Verification

The udev rules (packaging/99-sysctl.rules) set `TAG+="uaccess"` on pwmN files, which allows the polkit-authorized helper to write them. This is correct and complete.

### com.sysctl.helper.policy — Verification

The action id is `com.sysctl.helper.set-fan` (line 5), which matches the `pkexec` invocation in fan.rs (`/usr/local/bin/sysctl-helper set-fan ...`). The policy correctly references `/usr/local/bin/sysctl-helper` as the exec path. No mismatch.

---

## Part 2: Confirm Privileged Helper Installation

**Cannot verify on this system** — the bash tool is restricted in this environment. The following commands must be run to check and fix installation:

### 2a. Check/install sysctl-helper binary
```bash
# Check if binary exists and is executable
ls -la /usr/local/bin/sysctl-helper

# If missing or not executable, build and install:
cargo build --release -p sysctl-helper
sudo cp target/release/sysctl-helper /usr/local/bin/sysctl-helper
sudo chmod 755 /usr/local/bin/sysctl-helper
```

### 2b. Check/install polkit policy
```bash
# Check if policy file exists
ls -la /usr/share/polkit-1/actions/com.sysctl.helper.policy

# If missing, copy it:
sudo cp packaging/com.sysctl.helper.policy /usr/share/polkit-1/actions/com.sysctl.helper.policy
```

### 2c. Verify action id match
The policy file action id must be `com.sysctl.helper.set-fan` (matching fan.rs's pkexec call). The existing packaging file already has this correct.

### 2d. Check polkit agent
```bash
# Check for running polkit authentication agent
ps aux | grep -i polkit | grep -v grep

# If no polkit agent is running, pkexec will fail with a clear error.
# This is expected on minimal systems — not a code bug.
# A polkit agent (e.g. polkit-kde-authentication-agent or polkit-gnome-authentication-agent)
# must be running for pkexec to work.
```

---

## Part 3: Wire Up the Frontend

### Current State
The Overview page's Fans section (dist/index.html, lines 1303-1319) renders fans as plain read-only spec cards using the `spec()` helper function. No interactive controls exist.

### Required Changes to dist/index.html

#### A. CSS additions (neomorphic slider + error state, matching existing style)

Add these rules inside the `<style>` block (after the existing `.bar-fill` rule around line 312):

```css
/* ── Fan slider (neomorphic, matches spec card style) ── */
.fan-control {
  display: flex;
  align-items: center;
  gap: clamp(6px, 1vw, 10px);
  margin-top: clamp(4px, 0.8vw, 8px);
}

.fan-slider {
  flex: 1;
  -webkit-appearance: none;
  appearance: none;
  height: clamp(4px, 0.6vw, 6px);
  background: var(--surface-2);
  border-radius: 3px;
  outline: none;
  box-shadow: var(--shadow-inset-dark), var(--shadow-inset-light);
}

.fan-slider::-webkit-slider-thumb {
  -webkit-appearance: none;
  appearance: none;
  width: clamp(14px, 2vw, 20px);
  height: clamp(14px, 2vw, 20px);
  border-radius: 50%;
  background: var(--accent);
  cursor: pointer;
  box-shadow: var(--shadow-dark), var(--shadow-light);
  border: 2px solid var(--surface-1);
}

.fan-slider::-moz-range-thumb {
  width: clamp(14px, 2vw, 20px);
  height: clamp(14px, 2vw, 20px);
  border-radius: 50%;
  background: var(--accent);
  cursor: pointer;
  box-shadow: var(--shadow-dark), var(--shadow-light);
  border: 2px solid var(--surface-1);
}

.fan-slider:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}

.fan-slider:disabled::-webkit-slider-thumb {
  cursor: not-allowed;
  background: var(--text-muted);
}

.fan-slider:disabled::-moz-range-thumb {
  cursor: not-allowed;
  background: var(--text-muted);
}

.fan-percent {
  font-size: clamp(0.75rem, 1.1vw, 0.9rem);
  font-weight: 700;
  color: var(--accent);
  min-width: clamp(36px, 5vw, 48px);
  text-align: right;
}

.fan-error {
  font-size: clamp(0.65rem, 0.9vw, 0.8rem);
  color: var(--text-danger);
  margin-top: clamp(2px, 0.3vw, 4px);
}
```

#### B. JavaScript changes — fan rendering in `applyOverview()`

Replace the existing fan rendering block (lines 1303-1319) with logic that:

1. For **writable fans** (`f.writable === true`): renders a spec card with a slider (0-100), live percent label, RPM display, progress bar, and an error message element.
2. For **non-writable fans** (`f.writable === false`): renders the existing read-only spec card (unchanged behavior).

The slider must:
- Show the current `f.percent` value on load
- Update the percent label immediately on `input` (no debounce for the label)
- Debounce the `invoke('set_fan_speed', ...)` call by 300ms using `setTimeout`/`clearTimeout`
- Be wrapped in `try/catch` — on failure, revert the slider to the last known good value and show a brief inline error message
- Not block the UI while the pkexec call is in flight

#### C. Debounce state management

Add a module-level `fanDebounceTimers` object and `fanLastKnownPercent` object to track per-fan debounce timers and last-known-good values:

```javascript
var fanDebounceTimers = {};
var fanLastKnownPercent = {};
```

On slider `input` event:
1. Update the percent label immediately
2. Clear any existing timer for that fan
3. Set a new 300ms timer that calls `invoke('set_fan_speed', ...)`
4. In the timer callback, wrap in try/catch; on failure, revert slider to `fanLastKnownPercent[f.label]` and show error

On successful invoke:
1. Update `fanLastKnownPercent[f.label]` to the new value
2. Clear any error message for that fan

#### D. Error state display

Add a `<div>` element with class `fan-error` inside each writable fan's spec card. On failure, set its text to something like "Failed to set speed" and revert the slider thumb to the last known good value. On success, clear the error text.

---

## What Preserved Exactly

- **Specifications page** — untouched (no CSS or JS changes for specs view)
- **Graphs page** — untouched (no changes to metric cards or graph rendering)
- **Non-writable fans** — continue to display as read-only spec cards (no slider)
- **Fan reading/display** — unchanged for all fans; only adds interactive controls for writable fans
- **get_snapshot, polling loop, get_system_specs, get_host_info** — untouched
- **sysctl-helper path/value validation** — not touched
- **set_fan_speed Tauri command signature** — unchanged

---

## Testing Plan

1. **Compile check**: Run `cargo check` in the project root and `cargo check -p sysctl-helper` in the sysctl-helper directory. Fix any errors.

2. **Install helper** (Part 2): Build and install sysctl-helper, install polkit policy, verify polkit agent status.

3. **Frontend manual test**: Run the app, navigate to Overview, and:
   - Confirm writable fans show sliders with current percent
   - Confirm non-writable fans show read-only cards (unchanged)
   - Drag a slider and verify the percent label updates immediately
   - Verify the RPM value changes in subsequent snapshots (if hardware supports writable fans)
   - Verify error handling works (e.g., if pkexec fails, slider reverts and error message appears)

4. **If no writable fans on this hardware** (likely for this ThinkBook): Confirm all fans display as read-only cards with no sliders, matching the current behavior. Report this as the reason the write path cannot be live-tested on this specific hardware.

---

## State Summary (to be filled after execution)

| Part | Status | Notes |
|------|--------|-------|
| 1a. fan.rs set_percent() | No changes needed | All 4 requirements verified correct |
| 1b. sysctl-helper validation | No changes needed | Path, value, and success handling all correct |
| 2a. Binary installed | TBD | Requires bash access to verify |
| 2b. Policy installed | TBD | Requires bash access to verify |
| 2c. Action ID match | Verified correct | `com.sysctl.helper.set-fan` matches |
| 2d. Polkit agent running | TBD | Requires bash access to verify |
| 3. Frontend wired up | Planned | Slider + debounce + error handling |

---

## Open Questions

1. **Polkit agent availability**: If no polkit authentication agent is running on this system, `pkexec` will fail and the sliders won't work. This is expected on minimal systems and not a code bug. The user should install and run a polkit agent (e.g., `polkit-kde-authentication-agent` or `polkit-gnome-authentication-agent`).

2. **Hardware writable fans**: This ThinkBook may have all fans reporting `writable: false` (no pwmN sysfs files alongside fanN_input). If so, the sliders won't appear and the write path can't be live-tested. This is a hardware limitation, not a code issue.
