use crate::spec::OnDiskStruct;

pub const INODE_DIRECT_POINTERS: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileType {
    Unused = 0,
    Regular = 1,
    Directory = 2,
}

#[derive(Debug, Clone, Copy)]
pub struct OnDiskInode {
    pub file_type: u16,
    pub links_count: u16,
    pub size: u32,
    pub direct_blocks: [u32; INODE_DIRECT_POINTERS],
    pub indirect_block: u32,
    pub _padding: [u8; 68],
}

impl OnDiskStruct for OnDiskInode {}
