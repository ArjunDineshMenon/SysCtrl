//! Experimental disk-image engine. The public file provider deliberately rejects
//! device handles. Windows device writes are restricted to approved disposable
//! QEMU recovery jobs; public physical writes remain unavailable.
pub mod boot;
pub mod copy;
pub mod durable;
pub mod gpt;
pub mod job;
pub mod provider;
pub mod recovery;
pub mod review;
pub mod system_lease;
pub mod transaction;
pub mod windows_device;
mod windows_helper;
pub mod windows_storage;
pub mod windows_worker;

pub use copy::{
    run_move, run_move_with_checkpoint, Checkpoint, CopyPaths, CopyReport, EngineError, MoveSpec,
    SafeImage,
};
