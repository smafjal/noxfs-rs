use crate::device::{BlockDevice, BlockId};
use crate::error::FsError;
use crate::fs::inode_repo::InodeRepository;
use crate::fs::vfs::InodeId;
use crate::spec::dirent::{DIRENTS_PER_BLOCK, DirEntry, MAX_FILENAME_LEN};
use crate::spec::inode::FileType;
use crate::spec::{BLOCK_SIZE, OnDiskStruct};
use std::sync::Arc;

pub struct DirectoryManager {
    device: Arc<dyn BlockDevice>,
    inodes: Arc<InodeRepository>,
}

impl DirectoryManager {
    pub fn new(device: Arc<dyn BlockDevice>, inodes: Arc<InodeRepository>) -> Self {
        Self { device, inodes }
    }

    pub fn lookup(&self, parent: InodeId, name: &str) -> Result<InodeId, FsError> {
        let parent_inode = self.inodes.read(parent)?;
        let mut block_buf = [0u8; BLOCK_SIZE];
        self.device
            .read_block(BlockId(parent_inode.direct_blocks[0]), &mut block_buf)?;

        for i in 0..DIRENTS_PER_BLOCK {
            let offset = i * std::mem::size_of::<DirEntry>();
            let entry = DirEntry::from_bytes(&block_buf[offset..]);
            if entry.inode_id != 0 {
                let entry_name = std::str::from_utf8(&entry.name[..entry.name_len as usize])
                    .map_err(|_| FsError::Corrupted("Invalid UTF-8 filename"))?;
                if entry_name == name {
                    return Ok(InodeId(entry.inode_id));
                }
            }
        }
        Err(FsError::NotFound)
    }

    pub fn add_entry(
        &self,
        parent: InodeId,
        child_id: InodeId,
        name: &str,
        file_type: FileType,
    ) -> Result<(), FsError> {
        let parent_inode = self.inodes.read(parent)?;
        let parent_block = BlockId(parent_inode.direct_blocks[0]);

        let mut block_buf = [0u8; BLOCK_SIZE];
        self.device.read_block(parent_block, &mut block_buf)?;

        for i in 0..DIRENTS_PER_BLOCK {
            let offset = i * std::mem::size_of::<DirEntry>();
            let entry = DirEntry::from_bytes(&block_buf[offset..]);
            if entry.inode_id == 0 {
                let mut name_bytes = [0u8; MAX_FILENAME_LEN];
                name_bytes[..name.len()].copy_from_slice(name.as_bytes());

                let new_entry = DirEntry {
                    inode_id: child_id.0,
                    name_len: name.len() as u8,
                    file_type: file_type as u8,
                    name: name_bytes,
                };

                block_buf[offset..offset + std::mem::size_of::<DirEntry>()]
                    .copy_from_slice(new_entry.as_bytes());
                return self.device.write_block(parent_block, &block_buf);
            }
        }

        Err(FsError::NoFreeBlocks)
    }
}
