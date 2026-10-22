//! Preallocated redundant records. The older verified slot survives a torn write.
use crate::{copy, EngineError};
use serde::{de::DeserializeOwned, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    path::Path,
};
const MAGIC: &[u8; 8] = b"SCTRLJ02";
const SLOT: usize = 1024 * 1024;
pub struct Journal {
    file: File,
    sequence: Option<u64>,
}
fn bad(s: &str) -> EngineError {
    EngineError::RecoveryRequired(s.into())
}
impl Journal {
    pub fn open(path: &Path) -> Result<Self, EngineError> {
        let path = copy::checked_path(path, true)?;
        let exists = path.exists();
        let file = copy::open_exclusive(&path, !exists)?;
        if !exists {
            file.set_len((SLOT * 2) as u64)?;
            file.sync_all()?;
            copy::sync_parent(&path)?;
        }
        if file.metadata()?.len() != (SLOT * 2) as u64 {
            return Err(bad("Invalid recovery journal length"));
        }
        Ok(Self {
            file,
            sequence: None,
        })
    }
    pub fn read<T: DeserializeOwned>(&mut self) -> Result<Option<T>, EngineError> {
        let mut records = Vec::new();
        let mut initialized = false;
        for index in 0..2 {
            self.file.seek(SeekFrom::Start((index * SLOT) as u64))?;
            let mut bytes = vec![0; SLOT];
            self.file.read_exact(&mut bytes)?;
            initialized |= bytes.iter().any(|b| *b != 0);
            if &bytes[..8] != MAGIC {
                continue;
            }
            let sequence = u64::from_le_bytes(bytes[8..16].try_into().unwrap());
            let length = u32::from_le_bytes(bytes[16..20].try_into().unwrap()) as usize;
            if length > SLOT - 52 || sequence % 2 != index as u64 {
                continue;
            }
            // Include generation and length in the checksum, not just payload.
            let mut hash = Sha256::new();
            hash.update(&bytes[8..20]);
            hash.update(&bytes[52..52 + length]);
            if hash.finalize()[..] != bytes[20..52] {
                continue;
            }
            if let Ok(value) = serde_json::from_slice::<T>(&bytes[52..52 + length]) {
                records.push((sequence, value));
            }
        }
        records.sort_by_key(|(sequence, _)| *sequence);
        if records.len() == 2 && records[0].0.checked_add(1) != Some(records[1].0) {
            return Err(bad("Recovery journal generations disagree"));
        }
        if let Some((sequence, value)) = records.pop() {
            self.sequence = Some(sequence);
            Ok(Some(value))
        } else if initialized {
            Err(bad("Both recovery journal slots are damaged"))
        } else {
            Ok(None)
        }
    }
    pub fn write<T: Serialize>(&mut self, value: &T) -> Result<(), EngineError> {
        let payload = serde_json::to_vec(value).map_err(|_| bad("Cannot encode recovery state"))?;
        if payload.len() > SLOT - 52 {
            return Err(bad("Recovery state exceeds journal capacity"));
        }
        let sequence = match self.sequence {
            Some(s) => s
                .checked_add(1)
                .ok_or_else(|| bad("Recovery sequence exhausted"))?,
            None => 0,
        };
        let mut bytes = vec![0; SLOT];
        bytes[..8].copy_from_slice(MAGIC);
        bytes[8..16].copy_from_slice(&sequence.to_le_bytes());
        bytes[16..20].copy_from_slice(&(payload.len() as u32).to_le_bytes());
        bytes[52..52 + payload.len()].copy_from_slice(&payload);
        let mut hash = Sha256::new();
        hash.update(&bytes[8..20]);
        hash.update(&payload);
        bytes[20..52].copy_from_slice(&hash.finalize());
        self.file
            .seek(SeekFrom::Start(sequence % 2 * SLOT as u64))?;
        self.file.write_all(&bytes)?;
        self.file.sync_all()?;
        self.sequence = Some(sequence);
        Ok(())
    }
    pub fn initialize<T: Serialize>(&mut self, value: &T) -> Result<(), EngineError> {
        if self.sequence.is_some() {
            return Err(bad("Journal already initialized"));
        }
        self.write(value)?;
        self.write(value)
    }
}
