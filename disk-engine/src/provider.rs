//! Storage operations shared by file fixtures and guarded Windows recovery devices.
use crate::{copy::ImageIdentity, EngineError, SafeImage};
use sha2::{Digest, Sha256};
pub trait BlockDevice {
    fn identity(&self) -> &ImageIdentity;
    fn len(&self) -> u64 {
        self.identity().length
    }
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    fn read_at(&mut self, offset: u64, length: usize) -> Result<Vec<u8>, EngineError>;
    fn write_at(&mut self, offset: u64, bytes: &[u8]) -> Result<(), EngineError>;
    fn sync(&self) -> Result<(), EngineError>;
    /// Physical providers exclude live, untouched journal volumes. File fixtures
    /// bind every byte. Returned ranges must be disjoint and within the provider.
    fn integrity_ranges(&self) -> Vec<(u64, u64)> {
        vec![(0, self.len())]
    }
    fn sha256(&mut self) -> Result<String, EngineError> {
        let mut hash = Sha256::new();
        for (start, length) in self.integrity_ranges() {
            let mut done = 0;
            while done < length {
                let bytes =
                    self.read_at(start + done, (length - done).min(1024 * 1024) as usize)?;
                done += bytes.len() as u64;
                hash.update(bytes);
            }
        }
        Ok(format!("{:x}", hash.finalize()))
    }
}
impl BlockDevice for SafeImage {
    fn identity(&self) -> &ImageIdentity {
        self.identity()
    }
    fn read_at(&mut self, offset: u64, length: usize) -> Result<Vec<u8>, EngineError> {
        self.read_at(offset, length)
    }
    fn write_at(&mut self, offset: u64, bytes: &[u8]) -> Result<(), EngineError> {
        self.write_at(offset, bytes)
    }
    fn sync(&self) -> Result<(), EngineError> {
        self.sync()
    }
    fn sha256(&mut self) -> Result<String, EngineError> {
        self.sha256()
    }
}
