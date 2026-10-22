//! Native image tool and approved QEMU-only Windows recovery worker.
use std::{env, path::Path};
use sysctrl_disk_engine::{gpt, transaction, SafeImage};
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        #[cfg(windows)]
        Some("probe-blank-windows-lab-disk") if args.len()==1=>{sysctrl_disk_engine::windows_device::require_blank_windows_lab_disk()?;println!("{{\"qemu\":true,\"blank_windows_lab_disk\":true}}");}
        #[cfg(windows)]
        Some("inspect-storage") if args.len()==2 || args.len()==3 => {
            let snapshot=sysctrl_disk_engine::windows_storage::inspect(&args[1],args.get(2).map(String::as_str))?;
            println!("{}",serde_json::to_string_pretty(&snapshot)?);
        }
        #[cfg(windows)]
        Some("probe-boot") if args.len()==1 => {
            println!("{}",serde_json::to_string_pretty(&sysctrl_disk_engine::boot::describe()?)?);
        }
        #[cfg(windows)]
        Some("probe-boot-fixture") if args.len()==2 => {
            sysctrl_disk_engine::windows_device::require_qemu_recovery_context()?;
            println!("{}",serde_json::to_string_pretty(&sysctrl_disk_engine::boot::describe_fixture(&args[1])?)?);
        }
        #[cfg(windows)]
        Some("probe-volume") if args.len()==3 => {
            sysctrl_disk_engine::windows_device::require_qemu_recovery_context()?;
            let snapshot=sysctrl_disk_engine::windows_storage::inspect(&args[1],Some(&args[2]))?;
            let volume=snapshot.volumes.iter().find(|v|v.partition.guid==args[2]).ok_or("Probe partition missing")?;
            let clean=sysctrl_disk_engine::windows_device::volume_is_clean(volume.path.as_deref().ok_or("Volume path missing")?)?;
            println!("{}",serde_json::json!({"clean":clean,"volume":volume}));
        }
        #[cfg(windows)]
        Some("probe-qemu-context") if args.len()==1=> {sysctrl_disk_engine::windows_device::require_qemu_recovery_context()?;println!("{{\"qemu\":true,\"recovery\":true}}");}
        #[cfg(windows)]
        Some("probe-blank-lab-disk") if args.len()==1=> {sysctrl_disk_engine::windows_device::require_blank_lab_disk()?;println!("{{\"qemu\":true,\"blank_lab_disk\":true}}");}
        #[cfg(windows)]
        Some("probe-recovery") if args.len()==2 => {
            sysctrl_disk_engine::windows_device::require_recovery_storage_policy()?;
            let snapshot=sysctrl_disk_engine::windows_storage::inspect(&args[1],None)?;
            if !snapshot.recovery||!snapshot.qemu||!snapshot.offline{return Err("The probe requires QEMU WinPE with OfflineAll storage policy".into());}
            println!("{}",serde_json::to_string_pretty(&snapshot)?);
        }
        #[cfg(windows)]
        Some("run-recovery") if args.len()==1 || (args.len()==2 && args[1]=="retry-verified") => {
            let mut retry=args.len()==2;
            loop {
                match sysctrl_disk_engine::windows_worker::run_from_prepared_image(retry) {
                    Ok(_) => return Ok(()),
                    Err(error) => {
                        eprintln!("Recovery stopped: {error}\nNormal boot remains blocked while the job is incomplete. No whole-batch rollback is promised. Type RETRY to recheck the recorded checkpoint, or leave this screen open.");
                        let mut input=String::new();
                        if std::io::stdin().read_line(&mut input)?==0 {std::thread::park();}
                        if input.trim()=="RETRY" {retry=true;} else {std::thread::park();}
                    }
                }
            }
        }
        Some("sign-job") if args.len()==3 => {
            let job:sysctrl_disk_engine::job::RecoveryJob=serde_json::from_slice(&std::fs::read(&args[1])?)?;
            let directory=Path::new(&args[2]);
            if std::fs::read_dir(directory)?.next().is_some(){return Err("Signing requires a new empty directory".into());}
            let (signed,trust)=sysctrl_disk_engine::job::sign(&job)?;
            std::fs::write(directory.join("approved-job.json"),serde_json::to_vec_pretty(&signed)?)?;
            std::fs::write(directory.join("trust.json"),serde_json::to_vec_pretty(&trust)?)?;
            println!("{}",serde_json::json!({"job_id":trust.job_id,"digest":trust.job_digest,"execution_scope":"qemu_validation"}));
        }
        Some("verify-job") if args.len()==3 => {
            let signed:sysctrl_disk_engine::job::SignedJob=serde_json::from_slice(&std::fs::read(&args[1])?)?;
            let trust:sysctrl_disk_engine::job::Trust=serde_json::from_slice(&std::fs::read(&args[2])?)?;
            let approval=sysctrl_disk_engine::job::VerifiedJob::verify(&signed,&trust)?;
            println!("{}",serde_json::json!({"approval_verified":true,"job_id":approval.job().job_id,"digest":approval.digest(),"operation_count":approval.job().operations.len(),"execution_scope":approval.job().execution_scope,"scheduled":false}));
        }
        Some("inspect-image") if args.len()==3 => {
            let mut image=SafeImage::open(&args[1])?;
            println!("{}",serde_json::to_string_pretty(&gpt::inspect(&mut image,args[2].parse()?)?)?);
        }
        Some("plan-image-move") if args.len()==6 => {
            let plan=transaction::prepare(Path::new(&args[1]),Path::new(&args[5]),args[2].parse()?,&args[3],args[4].parse()?)?;
            println!("{}",serde_json::to_string_pretty(&plan)?);
        }
        Some("apply-image-job") if args.len()==4 && args[3]=="CONFIRM-IMAGE-WRITE" => {
            println!("{}",serde_json::to_string_pretty(&transaction::execute(Path::new(&args[1]),Path::new(&args[2]))?)?);
        }
        _=>return Err("Usage: inspect-image IMAGE SECTOR_SIZE | plan-image-move IMAGE SECTOR_SIZE PARTITION_GUID TARGET_LBA EMPTY_JOB_DIR | apply-image-job IMAGE JOB_DIR CONFIRM-IMAGE-WRITE | sign-job INPUT EMPTY_DIR | verify-job APPROVED_JOB TRUST | run-recovery [retry-verified] | inspect-storage DISK_GUID [PARTITION_GUID] | probe-boot | probe-volume DISK_GUID PARTITION_GUID. Windows recovery writes require the signed job bound into the prepared QEMU WinPE image. Public physical writes remain disabled.".into()),
    }
    Ok(())
}
fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
