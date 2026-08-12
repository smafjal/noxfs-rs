use crate::alloc::bitmap::BitmapAllocator;
use crate::device::BlockDevice;
use crate::device::BlockId;
use crate::error::FsError;
use crate::fs::vfs::InodeId;
use crate::spec::inode::OnDiskInode;
use crate::spec::superblock::Superblock;
use crate::spec::{BLOCK_SIZE, OnDiskStruct};
use std::sync::Arc;

pub struct InodeRepository {
    device: Arc<dyn BlockDevice>,
    sb: Superblock,
}

impl InodeRepository {
    pub fn new(device: Arc<dyn BlockDevice>, sb: Superblock) -> Self {
        Self { device, sb }
    }

    pub fn read(&self, id: InodeId) -> Result<OnDiskInode, FsError> {
        let inodes_per_block = BLOCK_SIZE / std::mem::size_of::<OnDiskInode>();
        let block_offset = id.0 / inodes_per_block as u32;
        let index_in_block = id.0 % inodes_per_block as u32;

        let target_block = crate::device::BlockId(self.sb.inode_table_block + block_offset);
        let mut buf = [0u8; BLOCK_SIZE];
        self.device.read_block(target_block, &mut buf)?;

        let start = index_in_block as usize * std::mem::size_of::<OnDiskInode>();
        Ok(OnDiskInode::from_bytes(&buf[start..]))
    }

    pub fn write(&self, id: InodeId, inode: &OnDiskInode) -> Result<(), FsError> {
        let inodes_per_block = BLOCK_SIZE / std::mem::size_of::<OnDiskInode>();
        let block_offset = id.0 / inodes_per_block as u32;
        let index_in_block = id.0 % inodes_per_block as u32;

        let target_block = crate::device::BlockId(self.sb.inode_table_block + block_offset);
        let mut buf = [0u8; BLOCK_SIZE];
        self.device.read_block(target_block, &mut buf)?;

        let start = index_in_block as usize * std::mem::size_of::<OnDiskInode>();
        buf[start..start + std::mem::size_of::<OnDiskInode>()].copy_from_slice(inode.as_bytes());

        self.device.write_block(target_block, &buf)
    }

    pub fn allocate(&self) -> Result<InodeId, FsError> {
        let idx = BitmapAllocator::alloc(
            self.device.as_ref(),
            BlockId(self.sb.inode_bitmap_block),
            self.sb.total_inodes,
        )?;
        Ok(InodeId(idx))
    }
}
