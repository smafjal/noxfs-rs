use crate::device::{BlockDevice, BlockId};
use crate::error::FsError;
use crate::spec::BLOCK_SIZE;

pub struct BitmapAllocator;

impl BitmapAllocator {
    pub fn alloc(
        device: &dyn BlockDevice,
        bitmap_block: BlockId,
        max_bits: u32,
    ) -> Result<u32, FsError> {
        let mut buf = [0u8; BLOCK_SIZE];
        device.read_block(bitmap_block, &mut buf)?;

        for byte_idx in 0..BLOCK_SIZE {
            if buf[byte_idx] != 0xFF {
                for bit_idx in 0..8 {
                    let bit_index = (byte_idx * 8 + bit_idx) as u32;
                    if bit_index >= max_bits {
                        return Err(FsError::NoFreeBlocks);
                    }
                    if (buf[byte_idx] & (1 << bit_idx)) == 0 {
                        buf[byte_idx] |= 1 << bit_idx;
                        device.write_block(bitmap_block, &buf)?;
                        return Ok(bit_index);
                    }
                }
            }
        }
        Err(FsError::NoFreeBlocks)
    }

    pub fn free(
        device: &dyn BlockDevice,
        bitmap_block: BlockId,
        index: u32,
    ) -> Result<(), FsError> {
        let mut buf = [0u8; BLOCK_SIZE];
        device.read_block(bitmap_block, &mut buf)?;

        let byte_idx = (index / 8) as usize;
        let bit_idx = index % 8;

        if byte_idx >= BLOCK_SIZE {
            return Err(FsError::OutOfBounds);
        }

        buf[byte_idx] &= !(1 << bit_idx);
        device.write_block(bitmap_block, &buf)
    }
}
