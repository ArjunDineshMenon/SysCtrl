//! Opt-in, elevated integration test. Every writable target is a newly created VHDX.
//! Run the compiled test binary as administrator with this test's exact name and --ignored.
use super::*;
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    os::windows::{fs::OpenOptionsExt, process::CommandExt},
    path::PathBuf,
    process::{Command, Stdio},
};

const FIXTURE_SIZE: u64 = 512 * ALIGNMENT;
const FIXTURE_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2.0
$ProgressPreference = 'SilentlyContinue'
$PSModuleAutoLoadingPreference = 'None'
[Console]::InputEncoding = [Text.UTF8Encoding]::new($false)
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
Import-Module ($PSHOME + '\Modules\Microsoft.PowerShell.Management\Microsoft.PowerShell.Management.psd1')
Import-Module ($PSHOME + '\Modules\Microsoft.PowerShell.Utility\Microsoft.PowerShell.Utility.psd1')
Import-Module ($PSHOME + '\Modules\Storage\Storage.psd1')
$r = [Console]::In.ReadToEnd() | ConvertFrom-Json
$path = [IO.Path]::GetFullPath([string]$r.path)
$parent = [IO.Directory]::GetParent($path)
if ([IO.Path]::GetFileName($path) -cne 'scratch.vhdx' -or $parent.Name -cnotmatch '^sysctrl-vhd-test-[0-9]+-[0-9]+$' -or $path.Contains('"') -or $path.Contains("`r") -or $path.Contains("`n")) { throw 'Invalid test image path.' }
if (-not ([Security.Principal.WindowsPrincipal] [Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) { throw 'The disposable VHD test requires administrator access.' }
if ($r.mode -eq 'create') {
    if ([IO.File]::Exists($path)) { throw 'The disposable image must not already exist.' }
    $commands = 'create vdisk file="' + $path + '" maximum=512 type=expandable' + "`r`n" + 'select vdisk file="' + $path + '"' + "`r`nattach vdisk`r`nexit`r`n"
    $commandFile = [IO.Path]::Combine($parent.FullName, 'create-diskpart.txt')
    [IO.File]::WriteAllText($commandFile, $commands, [Text.Encoding]::ASCII)
    $info = [Diagnostics.ProcessStartInfo]::new()
    $info.FileName = [IO.Path]::Combine([Environment]::GetFolderPath('System'), 'diskpart.exe')
    $info.Arguments = '/s "' + $commandFile + '"'
    $info.UseShellExecute = $false; $info.CreateNoWindow = $true
    $info.RedirectStandardOutput = $true; $info.RedirectStandardError = $true
    $child = [Diagnostics.Process]::Start($info)
    $out = $child.StandardOutput.ReadToEnd(); $err = $child.StandardError.ReadToEnd(); $child.WaitForExit()
    if ($child.ExitCode -ne 0) { throw ('VHD creation failed: ' + $out + $err) }
    $image = Storage\Get-DiskImage -ImagePath $path
    $disk = $image | Storage\Get-Disk
    if (-not $image.Attached -or $disk.Size -ne 536870912 -or $disk.IsBoot -or $disk.IsSystem -or $disk.PartitionStyle -ne 'RAW') { throw 'The new virtual disk did not match its expected identity.' }
    Storage\Initialize-Disk -InputObject $disk -PartitionStyle GPT -Confirm:$false | Out-Null
}
if ($r.mode -eq 'detach') {
    if ([IO.File]::Exists($path)) {
        $image = Storage\Get-DiskImage -ImagePath $path
        if ($image.Attached) { Storage\Dismount-DiskImage -ImagePath $path -Confirm:$false | Out-Null }
        if ((Storage\Get-DiskImage -ImagePath $path).Attached) { throw 'The disposable VHD remains attached.' }
    }
    @{ detached=$true } | ConvertTo-Json -Compress
    exit 0
}
if ($r.mode -notin @('create','identity')) { throw 'Invalid fixture operation.' }
$image = Storage\Get-DiskImage -ImagePath $path
$disk = $image | Storage\Get-Disk
if (-not $image.Attached -or $disk.Size -ne 536870912 -or $disk.IsBoot -or $disk.IsSystem) { throw 'The disposable VHD identity changed.' }
@{ id=('{0}|{1}|{2}|{3}' -f ([string]$disk.UniqueId).Trim(), [string]$disk.Guid, [string]$disk.Signature, [string]$disk.Size); number=[uint32]$disk.Number } | ConvertTo-Json -Compress
"#;

struct Fixture {
    directory: PathBuf,
    image: PathBuf,
    id: String,
}
impl Fixture {
    fn new() -> Self {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory =
            std::env::temp_dir().join(format!("sysctrl-vhd-test-{}-{nonce}", std::process::id()));
        fs::create_dir(&directory).expect("create a new, exclusively owned test directory");
        let directory = directory.canonicalize().unwrap();
        // Windows' extended path prefix is not understood by diskpart's command parser.
        let directory = PathBuf::from(
            directory
                .to_str()
                .unwrap()
                .strip_prefix(r"\\?\")
                .unwrap_or(directory.to_str().unwrap()),
        );
        assert!(
            directory.to_str().unwrap().is_ascii(),
            "Use an ASCII temporary directory for diskpart's test script"
        );
        let mut fixture = Self {
            image: directory.join("scratch.vhdx"),
            directory,
            id: String::new(),
        };
        let created = fixture
            .helper("create")
            .expect("create and initialize the disposable VHD");
        fixture.id = created["id"].as_str().expect("VHD stable identity").into();
        fixture
    }
    fn helper(&self, mode: &str) -> Result<serde_json::Value, String> {
        let system =
            crate::privileges::system_directory().ok_or("trusted system path unavailable")?;
        let encoded = base64(
            &FIXTURE_SCRIPT
                .encode_utf16()
                .flat_map(u16::to_le_bytes)
                .collect::<Vec<_>>(),
        );
        let mut child = Command::new(system.join("WindowsPowerShell/v1.0/powershell.exe"))
            .args(["-NoProfile", "-NonInteractive", "-EncodedCommand", &encoded])
            .env("PATH", &system)
            .env(
                "PSModulePath",
                system.join("WindowsPowerShell/v1.0/Modules"),
            )
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(0x0800_0000)
            .spawn()
            .map_err(|e| e.to_string())?;
        let payload =
            serde_json::to_vec(&serde_json::json!({"mode":mode,"path":self.image})).unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(&payload)
            .map_err(|e| e.to_string())?;
        let output = child.wait_with_output().map_err(|e| e.to_string())?;
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).into_owned());
        }
        serde_json::from_slice(&output.stdout)
            .map_err(|e| format!("{e}: {}", String::from_utf8_lossy(&output.stdout)))
    }
    fn disk(&self, manager: &DiskManager) -> DiskDevice {
        let identity = self
            .helper("identity")
            .expect("resolve the image to its current disk");
        assert_eq!(identity["id"].as_str(), Some(self.id.as_str()));
        let inventory = manager.inventory().expect("read native disk inventory");
        let disk = inventory
            .disks
            .into_iter()
            .find(|d| d.id == self.id)
            .expect("find only the new VHD");
        assert_eq!(u64::from(disk.number), identity["number"].as_u64().unwrap());
        assert_eq!(disk.size_bytes, FIXTURE_SIZE);
        assert!(!disk.is_boot && !disk.is_system && !disk.is_read_only && !disk.is_offline);
        disk
    }
    fn apply(&self, manager: &DiskManager, request: DiskRequest) -> DiskApplyResult {
        assert_eq!(request.disk_id, self.id);
        self.disk(manager);
        let preview = manager
            .preview(request)
            .expect("review disposable VHD change");
        manager
            .apply(preview.plan_id, preview.confirmation_text)
            .expect("apply disposable VHD change")
    }
}
impl Fixture {
    fn cleanup(&self) -> Result<(), String> {
        // Detach before deleting only the exact files this fixture created.
        self.helper("detach")?;
        for file in [&self.image, &self.directory.join("create-diskpart.txt")] {
            if file.is_file() {
                fs::remove_file(file).map_err(|e| e.to_string())?;
            }
        }
        fs::remove_dir(&self.directory).map_err(|e| e.to_string())
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        // Keep cleanup best-effort during an earlier panic. The successful test
        // explicitly asserts cleanup, so a cleanup failure cannot pass silently.
        if self.directory.exists() {
            if let Err(error) = self.cleanup() {
                eprintln!("Disposable VHD cleanup failed: {error}");
            }
        }
    }
}

fn request(
    disk: &DiskDevice,
    partition: Option<&DiskPartition>,
    operation: DiskOperation,
) -> DiskRequest {
    DiskRequest {
        disk_id: disk.id.clone(),
        partition_id: partition.map(|p| p.id.clone()),
        operation,
        size_bytes: None,
        offset_bytes: None,
        drive_letter: None,
        filesystem: None,
        label: None,
    }
}
fn host_layout(inventory: &DiskInventory, fixture_id: &str) -> serde_json::Value {
    let mut disks: Vec<_> = inventory
        .disks
        .iter()
        .filter(|d| d.id != fixture_id)
        .collect();
    disks.sort_by_key(|disk| &disk.id);
    serde_json::Value::Array(disks.into_iter().map(disk_guard).collect())
}

#[test]
#[ignore = "Requires administrator access; creates and writes only a new disposable 512 MiB VHDX"]
fn disposable_vhd_exercises_real_storage_operations() {
    assert!(
        crate::privileges::is_administrator(),
        "Run this explicit ignored test as administrator"
    );
    let manager = DiskManager::default();
    let baseline = manager.inventory().unwrap();
    let fixture = Fixture::new();
    eprintln!("Disposable VHD ready: {}", fixture.image.display());
    let original_host = host_layout(&baseline, &fixture.id);
    let disk = fixture.disk(&manager);
    let letter = ('D'..='Z')
        .rev()
        .find(|letter| {
            !baseline
                .disks
                .iter()
                .flat_map(|d| &d.partitions)
                .any(|p| p.drive_letter.as_deref() == Some(letter.to_string().as_str()))
                && !PathBuf::from(format!("{letter}:\\")).exists()
        })
        .expect("one free drive letter");
    let extent = disk
        .unallocated_ranges
        .iter()
        .find(|gap| gap.size_bytes >= 320 * ALIGNMENT)
        .expect("test VHD free extent");
    let mut create = request(&disk, None, DiskOperation::Create);
    create.size_bytes = Some(256 * ALIGNMENT);
    create.offset_bytes = Some(extent.offset_bytes);
    create.drive_letter = Some(letter.to_string());
    create.filesystem = Some("NTFS".into());
    create.label = Some("SysCtrlVHD".into());
    let preview = manager.preview(create.clone()).unwrap();
    assert_eq!(
        manager
            .apply(preview.plan_id, String::new())
            .unwrap_err()
            .code,
        "confirmation_required"
    );
    assert_eq!(
        manager
            .apply(0, preview.confirmation_text)
            .unwrap_err()
            .code,
        "changed_plan"
    );
    fixture.apply(&manager, create);
    eprintln!("VHD create + NTFS format and confirmation protection passed.");
    let disk = fixture.disk(&manager);
    let partition = disk.partitions.iter().find(|p| p.is_data).unwrap();
    assert_eq!(partition.filesystem.as_deref(), Some("NTFS"));
    assert_eq!(partition.label.as_deref(), Some("SysCtrlVHD"));
    assert_eq!(partition.size_bytes, 256 * ALIGNMENT);
    let marker = PathBuf::from(format!("{letter}:\\sysctrl-vhd-test.txt"));
    fs::write(&marker, b"SysCtrl integration data").unwrap();

    let assessment = manager
        .inspect_resize(disk.id.clone(), partition.id.clone())
        .unwrap();
    assert!(assessment.blocked_reason.is_none());
    assert!(assessment.max_size_bytes.unwrap() >= partition.size_bytes);
    let scan = fixture.apply(
        &manager,
        request(&disk, Some(partition), DiskOperation::CheckFilesystem),
    );
    assert!(scan.message.contains("No repair or reboot was requested"));
    assert_eq!(fs::read(&marker).unwrap(), b"SysCtrl integration data");
    eprintln!("VHD resize assessment + online NTFS scan preserved the marker file.");

    let mut rename = request(&disk, Some(partition), DiskOperation::Rename);
    rename.label = Some("SysCtrlRenamed".into());
    let result = fixture.apply(&manager, rename);
    let renamed = result
        .inventory
        .disks
        .iter()
        .find(|d| d.id == disk.id)
        .unwrap()
        .partitions
        .iter()
        .find(|p| p.id == partition.id)
        .unwrap();
    assert_eq!(renamed.label.as_deref(), Some("SysCtrlRenamed"));
    assert_eq!(fs::read(&marker).unwrap(), b"SysCtrl integration data");
    eprintln!("VHD non-formatting rename preserved the marker file.");

    let optimized = fixture.apply(
        &manager,
        request(&disk, Some(partition), DiskOperation::Optimize),
    );
    assert!(optimized.message.contains("optimization request"));
    assert_eq!(fs::read(&marker).unwrap(), b"SysCtrl integration data");
    eprintln!("VHD Windows media-aware optimization request preserved the marker file.");

    // A real open file must block destructive volume operations without erasing its contents.
    let open_file = OpenOptions::new()
        .read(true)
        .share_mode(3)
        .open(&marker)
        .unwrap();
    let mut format = request(&disk, Some(partition), DiskOperation::Format);
    format.filesystem = Some("exFAT".into());
    format.label = Some("SysCtrlTest".into());
    let preview = manager.preview(format.clone()).unwrap();
    let blocked = manager
        .apply(preview.plan_id, preview.confirmation_text)
        .unwrap_err();
    assert!(
        blocked.message.contains("in use") || blocked.message.contains("locked"),
        "{blocked:?}"
    );
    assert_eq!(fs::read(&marker).unwrap(), b"SysCtrl integration data");
    drop(open_file);
    eprintln!("VHD open-file protection passed; data preserved.");

    // A second real manager changes geometry after review. The old reviewed operation must reject.
    let stale_plan = manager.preview(format).unwrap();
    let other_manager = DiskManager::default();
    let mut resize = request(&disk, Some(partition), DiskOperation::Resize);
    resize.size_bytes = Some(320 * ALIGNMENT);
    fixture.apply(&other_manager, resize);
    assert_eq!(
        manager
            .apply(stale_plan.plan_id, stale_plan.confirmation_text)
            .unwrap_err()
            .code,
        "disk_changed"
    );
    let disk = fixture.disk(&manager);
    let partition = disk.partitions.iter().find(|p| p.is_data).unwrap();
    assert_eq!(partition.size_bytes, 320 * ALIGNMENT);
    assert_eq!(fs::read(&marker).unwrap(), b"SysCtrl integration data");
    let mut resize = request(&disk, Some(partition), DiskOperation::Resize);
    resize.size_bytes = Some(192 * ALIGNMENT);
    fixture.apply(&manager, resize);
    let disk = fixture.disk(&manager);
    let partition = disk.partitions.iter().find(|p| p.is_data).unwrap();
    assert_eq!(partition.size_bytes, 192 * ALIGNMENT);
    assert_eq!(fs::read(&marker).unwrap(), b"SysCtrl integration data");
    eprintln!("VHD stale-layout protection, growth and shrink passed; data preserved.");
    let next_letter = ('D'..='Z')
        .rev()
        .find(|candidate| {
            *candidate != letter && !PathBuf::from(format!("{candidate}:\\")).exists()
        })
        .expect("second free drive letter");
    let mut change = request(&disk, Some(partition), DiskOperation::DriveLetter);
    change.drive_letter = Some(next_letter.to_string());
    fixture.apply(&manager, change);
    let disk = fixture.disk(&manager);
    let partition = disk.partitions.iter().find(|p| p.is_data).unwrap();
    assert_eq!(
        partition.drive_letter.as_deref(),
        Some(next_letter.to_string().as_str())
    );
    let moved_marker = PathBuf::from(format!("{next_letter}:\\sysctrl-vhd-test.txt"));
    let mut contents = Vec::new();
    fs::File::open(&moved_marker)
        .unwrap()
        .read_to_end(&mut contents)
        .unwrap();
    assert_eq!(contents, b"SysCtrl integration data");
    let mut format = request(&disk, Some(partition), DiskOperation::Format);
    format.filesystem = Some("exFAT".into());
    format.label = Some("SysCtrlTest".into());
    fixture.apply(&manager, format);
    let disk = fixture.disk(&manager);
    let partition = disk.partitions.iter().find(|p| p.is_data).unwrap();
    assert_eq!(partition.filesystem.as_deref(), Some("exFAT"));
    assert!(!moved_marker.exists());
    fixture.apply(
        &manager,
        request(&disk, Some(partition), DiskOperation::Delete),
    );
    assert!(!fixture.disk(&manager).partitions.iter().any(|p| p.is_data));
    assert_eq!(
        host_layout(&manager.inventory().unwrap(), &fixture.id),
        original_host,
        "Physical disk layouts must stay unchanged"
    );
    eprintln!("Real VHD create/format, in-use protection, stale-layout protection, grow/shrink, letter change, format and delete passed; physical disk layouts unchanged.");
    fixture
        .cleanup()
        .expect("detach and remove the disposable VHD fixture");
    assert!(
        !fixture.directory.exists(),
        "The fixture must leave no files behind"
    );
    eprintln!("Disposable VHD detached and its owned files removed.");
}
