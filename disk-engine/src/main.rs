//! Native image worker; deliberately contains no raw-disk or boot-scheduling mode.
use std::{env, path::Path};
use sysctrl_disk_engine::{gpt, transaction, SafeImage};
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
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
        _=>return Err("Usage: inspect-image IMAGE SECTOR_SIZE | plan-image-move IMAGE SECTOR_SIZE PARTITION_GUID TARGET_LBA EMPTY_JOB_DIR | apply-image-job IMAGE JOB_DIR CONFIRM-IMAGE-WRITE. Only local regular image files are accepted. Physical execution and Windows recovery boot are not implemented.".into()),
    }
    Ok(())
}
fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
