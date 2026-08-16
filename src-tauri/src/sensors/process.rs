// sensors/process.rs — Read-only process list sensor for SysCtrl.
//
// Data sources (all under /proc, no external tools required):
//   /proc/[pid]/comm        — process name (trimmed)
//   /proc/[pid]/stat        — utime (field 14) and stime (field 15) CPU ticks,
//                             plus state (field 3). The process name in stat is
//                             wrapped in parentheses and may itself contain
//                             spaces, so we cannot naively split on whitespace.
//                             We parse past the closing ')' first, then index
//                             the remaining space-separated fields.
//   /proc/[pid]/status      — VmRSS (resident memory in kB), Uid (real uid)
//   /etc/passwd             — uid → username mapping (read once per scan)
//
// CPU% convention: "percent of one core" — matches top(1)'s default display.
// A process that pegs one core 100% of the time reports 100%, regardless of
// how many cores the machine has.  This is the most familiar reading for users
// who check top/htop.
//
// ticks_per_second is hardcoded to 100 (the Linux default, valid on all
// standard kernels).  The correct value is sysconf(_SC_CLK_TCK), but adding
// the libc crate as a dependency just for this one constant is not worth it
// given that 100 is correct on every real-world Linux system this app targets.

use crate::sensors::ProcessReading;
use std::collections::HashMap;
use std::fs;
use std::time::Instant;

/// Ticks per second — Linux default, matches sysconf(_SC_CLK_TCK) on virtually
/// all x86/ARM Linux systems. Hardcoded to avoid a libc dependency.
const TICKS_PER_SEC: f64 = 100.0;

// ---------------------------------------------------------------------------
// Public entry point
// ---------------------------------------------------------------------------

/// Scan every PID in /proc and return a list of process readings.
///
/// `cpu_state` is a mutable borrow of the per-PID CPU tracking map stored in
/// `AppState`. It maps `pid → (prev_total_ticks, prev_wall_time)`.
///
/// After the scan, entries for PIDs that no longer exist are pruned so the map
/// does not grow unbounded over a long-running session.
pub fn scan_processes(
    cpu_state: &mut HashMap<u32, (u64, Instant)>,
) -> Vec<ProcessReading> {
    // Read /etc/passwd once and build uid→username map for all PIDs in this scan.
    let uid_map = build_uid_map();

    let now = Instant::now();

    // Collect PIDs from /proc by iterating directory entries that are all-numeric.
    let proc_dir = match fs::read_dir("/proc") {
        Ok(d) => d,
        Err(_) => return Vec::new(),
    };

    let mut results: Vec<ProcessReading> = Vec::new();
    let mut seen_pids: Vec<u32> = Vec::new();

    for entry in proc_dir.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();

        // Only process purely numeric directory names — those are PIDs.
        let pid: u32 = match name_str.parse() {
            Ok(n) => n,
            Err(_) => continue,
        };

        seen_pids.push(pid);

        // Attempt to read all required data; skip this PID on any failure
        // (the process may have exited between listing /proc and opening files).
        if let Some(reading) = read_process(pid, &uid_map, cpu_state, now) {
            results.push(reading);
        }
    }

    // Prune stale entries from the tracking map (processes that have exited).
    // Without this, the map grows unbounded over a long session.
    cpu_state.retain(|pid, _| seen_pids.contains(pid));

    // Default sort: CPU% descending (highest consumers first).
    results.sort_by(|a, b| b.cpu_percent.partial_cmp(&a.cpu_percent).unwrap_or(std::cmp::Ordering::Equal));

    results
}

// ---------------------------------------------------------------------------
// Per-process read
// ---------------------------------------------------------------------------

fn read_process(
    pid: u32,
    uid_map: &HashMap<u32, String>,
    cpu_state: &mut HashMap<u32, (u64, Instant)>,
    now: Instant,
) -> Option<ProcessReading> {
    let base = format!("/proc/{}", pid);

    // ── Process name from /proc/[pid]/comm ──────────────────────────────
    // comm is simpler and more reliable than extracting the name from stat.
    let name = fs::read_to_string(format!("{}/comm", base))
        .ok()?
        .trim()
        .to_string();

    // ── /proc/[pid]/stat ────────────────────────────────────────────────
    // Format: pid (comm) state ppid pgroup session tty_nr ...
    //         fields:  1    2     3    4     5       6       7
    // The comm field is wrapped in parentheses and may contain spaces and
    // parentheses itself. We find the LAST ')' and split on whitespace from
    // that point forward so field indices are stable.
    let stat_raw = fs::read_to_string(format!("{}/stat", base)).ok()?;
    let (state_char, utime, stime) = parse_stat(&stat_raw)?;

    // ── /proc/[pid]/status ──────────────────────────────────────────────
    let status_raw = fs::read_to_string(format!("{}/status", base)).ok()?;
    let (vmrss_kb, uid) = parse_status(&status_raw)?;

    // ── CPU% via delta ──────────────────────────────────────────────────
    let total_ticks: u64 = utime + stime;
    let cpu_percent = compute_cpu_percent(pid, total_ticks, now, cpu_state);

    // ── Resolve uid → username ──────────────────────────────────────────
    let user = uid_map
        .get(&uid)
        .cloned()
        .or_else(|| Some(uid.to_string())); // fall back to raw uid string

    // ── Process state ────────────────────────────────────────────────────
    let state = map_state(state_char);

    Some(ProcessReading {
        pid,
        name,
        user,
        cpu_percent,
        memory_mb: vmrss_kb as f32 / 1024.0,
        state,
    })
}

// ---------------------------------------------------------------------------
// /proc/[pid]/stat parser
// ---------------------------------------------------------------------------

/// Returns `(state_char, utime, stime)` from a raw /proc/[pid]/stat string.
///
/// The tricky part: the comm field (field 2) is wrapped in `(...)` and can
/// contain spaces and nested parentheses (e.g. `(kworker/0:1H-kblockd)`).
/// Strategy: find the position of the LAST `)`, then split everything after
/// that on whitespace. This correctly handles all pathological process names.
fn parse_stat(raw: &str) -> Option<(char, u64, u64)> {
    // Find the last closing parenthesis — everything after it is stable fields.
    let last_rparen = raw.rfind(')')?;
    let rest = raw[last_rparen + 1..].trim();

    // Fields after ')' (0-indexed from the space after ')'):
    //   0: state
    //   1: ppid
    //   2: pgroup
    //   ...
    //  11: utime  (field 14 in 1-indexed /proc/stat documentation, so index 11 after ')')
    //  12: stime  (field 15 → index 12)
    let parts: Vec<&str> = rest.split_whitespace().collect();
    // parts[0] = state (field 3)
    // parts[11] = utime (field 14)
    // parts[12] = stime (field 15)
    if parts.len() < 13 {
        return None;
    }

    let state_char = parts[0].chars().next()?;
    let utime: u64 = parts[11].parse().ok()?;
    let stime: u64 = parts[12].parse().ok()?;

    Some((state_char, utime, stime))
}

// ---------------------------------------------------------------------------
// /proc/[pid]/status parser
// ---------------------------------------------------------------------------

/// Returns `(vmrss_kb, uid)` from a raw /proc/[pid]/status string.
fn parse_status(raw: &str) -> Option<(u64, u32)> {
    let mut vmrss_kb: Option<u64> = None;
    let mut uid: Option<u32> = None;

    for line in raw.lines() {
        if vmrss_kb.is_none() {
            if let Some(rest) = line.strip_prefix("VmRSS:") {
                vmrss_kb = rest
                    .trim()
                    .trim_end_matches("kB")
                    .trim()
                    .parse()
                    .ok();
            }
        }
        if uid.is_none() {
            if let Some(rest) = line.strip_prefix("Uid:") {
                // Format: "Uid:\treal\teffective\tsaved\tfilesystem"
                // We want the real uid (first number).
                uid = rest
                    .split_whitespace()
                    .next()
                    .and_then(|s| s.parse().ok());
            }
        }
        if vmrss_kb.is_some() && uid.is_some() {
            break;
        }
    }

    Some((vmrss_kb.unwrap_or(0), uid?))
}

// ---------------------------------------------------------------------------
// CPU% delta computation
// ---------------------------------------------------------------------------

/// Compute CPU% for this PID using the delta between the current tick count
/// and the previously recorded tick count.
///
/// On the FIRST observation of a PID (no entry in `cpu_state`), we record the
/// baseline and return 0.0 — returning garbage from a zero elapsed time would
/// produce meaninglessly large spikes.
fn compute_cpu_percent(
    pid: u32,
    total_ticks: u64,
    now: Instant,
    cpu_state: &mut HashMap<u32, (u64, Instant)>,
) -> f32 {
    if let Some((prev_ticks, prev_time)) = cpu_state.get(&pid) {
        let tick_delta = total_ticks.saturating_sub(*prev_ticks) as f64;
        let elapsed = now.duration_since(*prev_time).as_secs_f64();

        // Update the stored state for the next call.
        cpu_state.insert(pid, (total_ticks, now));

        if elapsed < 0.001 {
            // Guard against a divide-by-near-zero on the very first tight call.
            return 0.0;
        }

        // percent of one core:  delta_ticks / (elapsed_secs * ticks_per_sec) * 100
        let pct = (tick_delta / (elapsed * TICKS_PER_SEC)) * 100.0;
        pct.clamp(0.0, 100.0 * 128.0) as f32 // allow >100% for multi-threaded procs
    } else {
        // First observation — record baseline, report 0%.
        cpu_state.insert(pid, (total_ticks, now));
        0.0
    }
}

// ---------------------------------------------------------------------------
// State character mapping
// ---------------------------------------------------------------------------

fn map_state(c: char) -> String {
    match c {
        'R' => "Running",
        'S' => "Sleeping",
        'D' => "Uninterruptible",
        'Z' => "Zombie",
        'T' => "Stopped",
        't' => "Tracing stop",
        'I' => "Idle",
        'X' => "Dead",
        _ => "Unknown",
    }
    .to_string()
}

// ---------------------------------------------------------------------------
// /etc/passwd uid→username map
// ---------------------------------------------------------------------------

/// Read /etc/passwd and build a uid→username map.
///
/// Called once per get_process_list invocation, not once per PID.
/// Format per line:  username:password:uid:gid:comment:home:shell
fn build_uid_map() -> HashMap<u32, String> {
    let mut map = HashMap::new();
    let content = match fs::read_to_string("/etc/passwd") {
        Ok(c) => c,
        Err(_) => return map,
    };
    for line in content.lines() {
        let mut parts = line.splitn(4, ':');
        let username = match parts.next() {
            Some(u) => u.to_string(),
            None => continue,
        };
        parts.next(); // password field (x)
        let uid_str = match parts.next() {
            Some(u) => u,
            None => continue,
        };
        if let Ok(uid) = uid_str.parse::<u32>() {
            map.insert(uid, username);
        }
    }
    map
}

