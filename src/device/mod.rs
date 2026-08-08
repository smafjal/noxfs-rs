use crate::FsError;

pub mod ramdisk;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockId(pub u32);

pub trait BlockDevice: Send + Sync {
    fn block_size(&self) -> usize;
    fn read_block(&self, block: BlockId, buf: &mut [u8]) -> Result<(), FsError>;
    fn write_block(&self, block: BlockId, buf: &[u8]) -> Result<(), FsError>;
}