//! Experimental disk-image engine. The public file provider deliberately rejects
//! device handles: this crate does not authorize or implement physical disk writes.
pub mod copy;
pub mod gpt;
pub mod transaction;

pub use copy::{
    run_move, run_move_with_checkpoint, Checkpoint, CopyPaths, CopyReport, EngineError, MoveSpec,
    SafeImage,
};
