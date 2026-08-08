use crate::spec::{OnDiskStruct, BLOCK_SIZE};

pub const MAX_FILENAME_LEN: usize = 58;

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct DirEntry {
    pub inode_id: u32,
    pub name_len: u8,
    pub file_type: u8,
    pub name: [u8; MAX_FILENAME_LEN],
}

impl OnDiskStruct for DirEntry {}
const _: () = assert!(std::mem::size_of::<DirEntry>() == 64);
pub const DIRENTS_PER_BLOCK: usize = BLOCK_SIZE / std::mem::size_of::<DirEntry>();