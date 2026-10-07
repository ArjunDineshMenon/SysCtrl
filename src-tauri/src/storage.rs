//! Bounded, read-only directory analysis. Paths only enter through the native folder picker.
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

const TOP_ITEMS: usize = 50;

#[derive(Debug, Clone, Serialize)]
pub struct StorageItem {
    pub name: String,
    pub path: String,
    pub bytes: u64,
    pub files: u64,
    pub complete: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct StorageScan {
    pub scan_id: u64,
    pub root: String,
    pub status: &'static str,
    pub started_at_ms: u64,
    pub elapsed_ms: u64,
    pub scanned_files: u64,
    pub scanned_folders: u64,
    pub visited_entries: u64,
    pub total_bytes: u64,
    pub skipped_links: u64,
    pub skipped_other: u64,
    pub inaccessible_entries: u64,
    pub depth_limited: u64,
    pub largest_files: Vec<StorageItem>,
    pub largest_folders: Vec<StorageItem>,
    pub message: Option<String>,
}
impl StorageScan {
    fn new(scan_id: u64, root: &Path) -> Self {
        Self {
            scan_id,
            root: display_root(root),
            status: "running",
            started_at_ms: crate::sensors::now_ms(),
            elapsed_ms: 0,
            scanned_files: 0,
            scanned_folders: 0,
            visited_entries: 0,
            total_bytes: 0,
            skipped_links: 0,
            skipped_other: 0,
            inaccessible_entries: 0,
            depth_limited: 0,
            largest_files: vec![],
            largest_folders: vec![],
            message: None,
        }
    }
}

#[derive(Clone, Copy)]
struct ScanLimits {
    entries: u64,
    duration: Duration,
    depth: usize,
}
impl Default for ScanLimits {
    fn default() -> Self {
        Self {
            entries: 250_000,
            duration: Duration::from_secs(60),
            depth: 128,
        }
    }
}
struct Job {
    report: StorageScan,
    cancel: Arc<AtomicBool>,
}
#[derive(Default)]
pub struct StorageAnalyzer {
    job: Arc<Mutex<Option<Job>>>,
    sequence: AtomicU64,
    pub choosing: AtomicBool,
}
impl StorageAnalyzer {
    pub fn report(&self) -> Option<StorageScan> {
        self.job
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|j| j.report.clone())
    }
    pub fn cancel(&self, scan_id: u64) -> bool {
        let guard = self.job.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(job) = guard
            .as_ref()
            .filter(|j| j.report.scan_id == scan_id && j.report.status == "running")
        {
            job.cancel.store(true, Ordering::Relaxed);
            true
        } else {
            false
        }
    }
    pub fn cancel_current(&self) {
        if let Some(job) = self.job.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            job.cancel.store(true, Ordering::Relaxed);
        }
    }
    pub fn start(&self, root: PathBuf) -> Result<StorageScan, String> {
        // Reject links/reparse points before canonicalizing the user's selection.
        let metadata = fs::symlink_metadata(&root).map_err(|_| "Cannot read this folder")?;
        if is_link(&metadata) || !metadata.is_dir() {
            return Err("Choose a regular folder, rather than a shortcut or linked folder".into());
        }
        let root = root
            .canonicalize()
            .map_err(|_| "Cannot resolve this folder")?;
        let mut guard = self.job.lock().unwrap_or_else(|e| e.into_inner());
        if guard.as_ref().is_some_and(|j| j.report.status == "running") {
            return Err(
                "A folder scan is already running. Cancel it before starting another.".into(),
            );
        }
        let id = self.sequence.fetch_add(1, Ordering::Relaxed) + 1;
        let report = StorageScan::new(id, &root);
        let cancel = Arc::new(AtomicBool::new(false));
        *guard = Some(Job {
            report: report.clone(),
            cancel: cancel.clone(),
        });
        drop(guard);
        let shared = self.job.clone();
        let initial = report.clone();
        let result = std::thread::Builder::new()
            .name("storage-analysis".into())
            .spawn(move || {
                let mut walker =
                    Walker::new(root, initial, cancel, ScanLimits::default(), |report| {
                        let mut guard = shared.lock().unwrap_or_else(|e| e.into_inner());
                        if let Some(job) = guard.as_mut().filter(|j| j.report.scan_id == id) {
                            job.report = report.clone();
                        }
                    });
                walker.run();
            });
        if result.is_err() {
            let mut guard = self.job.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(job) = guard.as_mut() {
                job.report.status = "failed";
                job.report.message = Some("The scan worker could not start".into());
            }
            return Err("The scan worker could not start".into());
        }
        Ok(report)
    }
}

fn display_root(path: &Path) -> String {
    let path = path.to_string_lossy();
    #[cfg(windows)]
    {
        if let Some(unc) = path.strip_prefix(r"\\?\UNC\") {
            return format!(r"\\{unc}");
        }
        path.strip_prefix(r"\\?\").unwrap_or(&path).to_owned()
    }
    #[cfg(not(windows))]
    {
        path.into_owned()
    }
}

fn is_link(metadata: &fs::Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Junctions, cloud placeholders and other reparse points are deliberately skipped.
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn keep_largest(items: &mut Vec<StorageItem>, path: &Path, bytes: u64, files: u64, complete: bool) {
    let replace = if items.len() < TOP_ITEMS {
        None
    } else {
        let Some((index, smallest)) = items.iter().enumerate().min_by_key(|(_, item)| item.bytes)
        else {
            return;
        };
        if smallest.bytes >= bytes {
            return;
        }
        Some(index)
    };
    let item = StorageItem {
        name: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        path: path.to_string_lossy().into_owned(),
        bytes,
        files,
        complete,
    };
    if let Some(index) = replace {
        items[index] = item;
    } else {
        items.push(item);
    }
}

struct Walker<F> {
    root: PathBuf,
    report: StorageScan,
    cancel: Arc<AtomicBool>,
    limits: ScanLimits,
    started: Instant,
    last_publish: Instant,
    publish: F,
}
impl<F: FnMut(&StorageScan)> Walker<F> {
    fn new(
        root: PathBuf,
        report: StorageScan,
        cancel: Arc<AtomicBool>,
        limits: ScanLimits,
        publish: F,
    ) -> Self {
        Self {
            root,
            report,
            cancel,
            limits,
            started: Instant::now(),
            last_publish: Instant::now(),
            publish,
        }
    }
    fn stopped(&mut self) -> bool {
        if self.cancel.load(Ordering::Relaxed) {
            self.report.status = "cancelled";
            self.report.message =
                Some("Scan stopped. Results cover the files examined so far.".into());
        } else if self.report.visited_entries >= self.limits.entries
            || self.started.elapsed() >= self.limits.duration
        {
            self.report.status = "limited";
            self.report.message =
                Some("Scan limit reached. Choose a smaller folder to inspect more files.".into());
        }
        self.report.status != "running"
    }
    fn publish(&mut self) {
        self.report.elapsed_ms = self.started.elapsed().as_millis() as u64;
        self.report
            .largest_files
            .sort_by_key(|item| std::cmp::Reverse(item.bytes));
        self.report
            .largest_folders
            .sort_by_key(|item| std::cmp::Reverse(item.bytes));
        (self.publish)(&self.report);
        self.last_publish = Instant::now();
    }
    fn directory(&mut self, path: &Path, depth: usize) {
        if self.stopped() {
            return;
        }
        if depth > self.limits.depth {
            self.report.depth_limited += 1;
            return;
        }
        // Recheck each directory before opening it; symlink and Windows junction entries are skipped.
        let Ok(metadata) = fs::symlink_metadata(path) else {
            self.report.inaccessible_entries += 1;
            return;
        };
        if is_link(&metadata) {
            self.report.skipped_links += 1;
            return;
        }
        let entries = match fs::read_dir(path) {
            Ok(entries) => entries,
            Err(_) => {
                self.report.inaccessible_entries += 1;
                return;
            }
        };
        self.report.scanned_folders += 1;
        for entry in entries {
            if self.stopped() {
                break;
            }
            self.report.visited_entries += 1;
            let Ok(entry) = entry else {
                self.report.inaccessible_entries += 1;
                continue;
            };
            let path = entry.path();
            let metadata = match fs::symlink_metadata(&path) {
                Ok(metadata) => metadata,
                Err(_) => {
                    self.report.inaccessible_entries += 1;
                    continue;
                }
            };
            if is_link(&metadata) {
                self.report.skipped_links += 1;
            } else if metadata.is_file() {
                self.report.scanned_files += 1;
                self.report.total_bytes = self.report.total_bytes.saturating_add(metadata.len());
                keep_largest(
                    &mut self.report.largest_files,
                    path.strip_prefix(&self.root).unwrap_or(&path),
                    metadata.len(),
                    1,
                    true,
                );
            } else if metadata.is_dir() {
                let before = (
                    self.report.total_bytes,
                    self.report.scanned_files,
                    self.report.inaccessible_entries,
                    self.report.depth_limited,
                    self.report.skipped_links,
                );
                self.directory(&path, depth + 1);
                if depth == 0 {
                    keep_largest(
                        &mut self.report.largest_folders,
                        path.strip_prefix(&self.root).unwrap_or(&path),
                        self.report.total_bytes - before.0,
                        self.report.scanned_files - before.1,
                        self.report.status == "running"
                            && self.report.inaccessible_entries == before.2
                            && self.report.depth_limited == before.3
                            && self.report.skipped_links == before.4,
                    );
                }
            } else {
                self.report.skipped_other += 1;
            }
            if self.last_publish.elapsed() >= Duration::from_millis(250) {
                self.publish();
            }
        }
    }
    fn run(&mut self) {
        self.directory(&self.root.clone(), 0);
        if self.report.status == "running" {
            self.report.status = "complete";
            if self.report.inaccessible_entries != 0
                || self.report.depth_limited != 0
                || self.report.skipped_links != 0
            {
                self.report.message = Some("Scan finished with skipped entries. Results contain logical file sizes; links and inaccessible entries are excluded.".into());
            }
        }
        self.publish();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scan(root: &Path, limits: ScanLimits, cancel: bool) -> StorageScan {
        let mut walker = Walker::new(
            root.to_owned(),
            StorageScan::new(1, root),
            Arc::new(AtomicBool::new(cancel)),
            limits,
            |_| {},
        );
        walker.run();
        walker.report
    }
    #[test]
    fn nested_files_are_measured_and_only_largest_entries_are_retained() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("nested")).unwrap();
        for n in 0..80 {
            fs::write(
                root.path().join("nested").join(format!("{n}.txt")),
                vec![0; n],
            )
            .unwrap();
        }
        let report = scan(root.path(), ScanLimits::default(), false);
        assert_eq!(report.status, "complete");
        assert_eq!(report.total_bytes, (0..80).sum::<u64>());
        assert_eq!(report.scanned_files, 80);
        assert_eq!(report.largest_files.len(), TOP_ITEMS);
        assert_eq!(report.largest_files[0].bytes, 79);
        assert_eq!(report.largest_folders[0].bytes, report.total_bytes);
        assert!(report
            .largest_files
            .iter()
            .all(|item| !Path::new(&item.path).is_absolute()));
    }
    #[test]
    fn cancellation_and_limits_return_partial_results() {
        let root = tempfile::tempdir().unwrap();
        for n in 0..10 {
            fs::write(root.path().join(format!("{n}")), [1]).unwrap();
        }
        let report = scan(
            root.path(),
            ScanLimits {
                entries: 3,
                ..ScanLimits::default()
            },
            false,
        );
        assert_eq!(report.status, "limited");
        assert_eq!(report.visited_entries, 3);
        assert_eq!(report.scanned_files, 3);
        let report = scan(root.path(), ScanLimits::default(), true);
        assert_eq!(report.status, "cancelled");
        assert_eq!(report.visited_entries, 0);
        let report = scan(
            root.path(),
            ScanLimits {
                duration: Duration::ZERO,
                ..ScanLimits::default()
            },
            false,
        );
        assert_eq!(report.status, "limited");
        assert_eq!(report.visited_entries, 0);
    }
    #[test]
    fn nesting_depth_is_bounded() {
        let root = tempfile::tempdir().unwrap();
        let nested = root.path().join("a").join("b");
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join("hidden"), [1]).unwrap();
        let report = scan(
            root.path(),
            ScanLimits {
                depth: 1,
                ..ScanLimits::default()
            },
            false,
        );
        assert_eq!(report.scanned_files, 0);
        assert_eq!(report.depth_limited, 1);
        assert!(!report.largest_folders[0].complete);
    }
    #[cfg(unix)]
    #[test]
    fn links_are_not_followed_and_cycles_do_not_recurse() {
        use std::os::unix::fs::symlink;
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("private"), [0; 100]).unwrap();
        fs::write(root.path().join("local"), [0; 3]).unwrap();
        symlink(outside.path(), root.path().join("outside")).unwrap();
        symlink(root.path(), root.path().join("cycle")).unwrap();
        let report = scan(root.path(), ScanLimits::default(), false);
        assert_eq!(report.total_bytes, 3);
        assert_eq!(report.skipped_links, 2);
        assert_eq!(report.scanned_files, 1);
    }
}
