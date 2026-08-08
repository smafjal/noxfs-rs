use std::sync::RwLock;
use crate::device::{BlockDevice, BlockId};
use crate::FsError;

pub struct RamDisk {
    block_size: usize,
    total_blocks: usize,
    data: RwLock<Vec<u8>>,
}

impl RamDisk {
    pub fn new(total_blocks: usize, block_size: usize) -> Self {
        Self {
            block_size,
            total_blocks,
            data: RwLock::new(vec![0u8; total_blocks * block_size]),
        }
    }
}

impl BlockDevice for RamDisk {
    fn block_size(&self) -> usize {
        self.block_size
    }

    fn read_block(&self, block: BlockId, buf: &mut [u8]) -> Result<(), FsError> {
        if block.0 as usize >= self.total_blocks || buf.len() < self.block_size {
            return Err(FsError::OutOfBounds);
        }
        let storage = self.data.read().unwrap();
        let offset = (block.0 as usize) * self.block_size;
        buf[..self.block_size].copy_from_slice(&storage[offset..offset + self.block_size]);
        Ok(())
    }

    fn write_block(&self, block: BlockId, buf: &[u8]) -> Result<(), FsError> {
        if block.0 as usize >= self.total_blocks || buf.len() < self.block_size {
            return Err(FsError::OutOfBounds);
        }
        let mut storage = self.data.write().unwrap();
        let offset = block.0 as usize * self.block_size;
        storage[offset..offset + self.block_size].copy_from_slice(&buf[..self.block_size]);
        Ok(())
    }
}