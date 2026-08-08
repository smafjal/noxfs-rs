use crate::spec::{OnDiskStruct, BLOCK_SIZE};

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Superblock {
    pub magic: u32,
    pub block_size: u32,
    pub total_blocks: u32,
    pub free_blocks: u32,
    pub total_inodes: u32,
    pub free_inodes: u32,
    pub inode_bitmap_block: u32,
    pub block_bitmap_block: u32,
    pub inode_table_block: u32,
    pub data_blocks_start: u32,
    pub _padding: [u8; 4056],
}

impl OnDiskStruct for Superblock {}
const _: () = assert!(std::mem::size_of::<Superblock>() == BLOCK_SIZE);