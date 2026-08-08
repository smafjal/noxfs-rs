use crate::alloc::bitmap::BitmapAllocator;
use crate::device::{BlockDevice, BlockId};
use crate::error::FsError;
use crate::fs::directory::DirectoryManager;
use crate::fs::inode_repo::InodeRepository;
use crate::fs::path::PathParser;
use crate::spec::inode::{FileType, INODE_DIRECT_POINTERS, OnDiskInode};
use crate::spec::superblock::Superblock;
use crate::spec::{BLOCK_SIZE, FS_MAGIC, OnDiskStruct, TOTAL_INODES};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InodeId(pub u32);

pub struct FileSystem {
    device: Arc<dyn BlockDevice>,
    sb: Superblock,
    inodes: Arc<InodeRepository>,
    dirs: DirectoryManager,
}

impl FileSystem {
    pub fn format(device: Arc<dyn BlockDevice>, total_blocks: u32) -> Result<Self, FsError> {
        let inode_table_blocks =
            ((TOTAL_INODES * std::mem::size_of::<OnDiskInode>()) + BLOCK_SIZE - 1) / BLOCK_SIZE;

        let sb = Superblock {
            magic: FS_MAGIC,
            block_size: BLOCK_SIZE as u32,
            total_blocks,
            free_blocks: total_blocks - 4 - inode_table_blocks as u32,
            total_inodes: TOTAL_INODES as u32,
            free_inodes: TOTAL_INODES as u32 - 1,
            inode_bitmap_block: 1,
            block_bitmap_block: 2,
            inode_table_block: 3,
            data_blocks_start: 3 + inode_table_blocks as u32,
            _padding: [0u8; 4056],
        };

        device.write_block(BlockId(0), sb.as_bytes())?;

        let inode_repo = Arc::new(InodeRepository::new(device.clone(), sb));
        let dirs = DirectoryManager::new(device.clone(), inode_repo.clone());

        let fs = Self {
            device,
            sb,
            inodes: inode_repo,
            dirs,
        };
        fs.init_root_dir()?;

        Ok(fs)
    }

    fn init_root_dir(&self) -> Result<(), FsError> {
        let root_ino = self.inodes.allocate()?;
        assert_eq!(root_ino.0, 0);

        let root_data_block = BitmapAllocator::alloc(
            self.device.as_ref(),
            BlockId(self.sb.block_bitmap_block),
            self.sb.total_blocks,
        )?;

        let mut direct = [0u32; INODE_DIRECT_POINTERS];
        direct[0] = root_data_block + self.sb.data_blocks_start;

        let root_inode = OnDiskInode {
            file_type: FileType::Directory as u16,
            links_count: 1,
            size: 0,
            direct_blocks: direct,
            indirect_block: 0,
            _padding: [0u8; 68],
        };

        self.inodes.write(InodeId(0), &root_inode)
    }

    pub fn create_file(&self, path: &str) -> Result<InodeId, FsError> {
        let (_parents, filename) = PathParser::parse(path)?;
        let parent_id = InodeId(0); // Root directory

        // 1. Check if entry already exists before allocating any resources
        if self.dirs.lookup(parent_id, filename).is_ok() {
            return Err(FsError::AlreadyExists);
        }

        // 2. Allocate inode and data block
        let new_ino_id = self.inodes.allocate()?;
        let block_idx = match BitmapAllocator::alloc(
            self.device.as_ref(),
            BlockId(self.sb.block_bitmap_block),
            self.sb.total_blocks,
        ) {
            Ok(idx) => idx,
            Err(e) => {
                // Free allocated inode if block allocation fails
                let _ = BitmapAllocator::free(
                    self.device.as_ref(),
                    BlockId(self.sb.inode_bitmap_block),
                    new_ino_id.0,
                );
                return Err(e);
            }
        };

        let mut direct = [0u32; INODE_DIRECT_POINTERS];
        direct[0] = block_idx + self.sb.data_blocks_start;

        let new_inode = OnDiskInode {
            file_type: FileType::Regular as u16,
            links_count: 1,
            size: 0,
            direct_blocks: direct,
            indirect_block: 0,
            _padding: [0u8; 68],
        };

        // 3. Persist inode and directory entry
        self.inodes.write(new_ino_id, &new_inode)?;
        self.dirs
            .add_entry(parent_id, new_ino_id, filename, FileType::Regular)?;

        Ok(new_ino_id)
    }
    pub fn write_file(&self, path: &str, data: &[u8]) -> Result<usize, FsError> {
        let ino_id = self.lookup(path)?;
        let mut inode = self.inodes.read(ino_id)?;

        if inode.file_type != FileType::Regular as u16 {
            return Err(FsError::IsADirectory);
        }

        let mut bytes_written = 0;
        let mut remaining = data.len();

        for block_idx in 0..INODE_DIRECT_POINTERS {
            if remaining == 0 {
                break;
            }

            if inode.direct_blocks[block_idx] == 0 {
                let idx = BitmapAllocator::alloc(
                    self.device.as_ref(),
                    BlockId(self.sb.block_bitmap_block),
                    self.sb.total_blocks,
                )?;
                inode.direct_blocks[block_idx] = idx + self.sb.data_blocks_start;
            }

            let target_block = BlockId(inode.direct_blocks[block_idx]);
            let write_size = remaining.min(BLOCK_SIZE);

            let mut block_buf = [0u8; BLOCK_SIZE];
            block_buf[..write_size]
                .copy_from_slice(&data[bytes_written..bytes_written + write_size]);

            self.device.write_block(target_block, &block_buf)?;

            bytes_written += write_size;
            remaining -= write_size;
        }

        inode.size = bytes_written as u32;
        self.inodes.write(ino_id, &inode)?;

        Ok(bytes_written)
    }

    pub fn read_file(&self, path: &str) -> Result<Vec<u8>, FsError> {
        let ino_id = self.lookup(path)?;
        let inode = self.inodes.read(ino_id)?;

        if inode.file_type != FileType::Regular as u16 {
            return Err(FsError::IsADirectory);
        }

        let mut output = Vec::with_capacity(inode.size as usize);
        let mut remaining = inode.size as usize;

        for block_idx in 0..INODE_DIRECT_POINTERS {
            if remaining == 0 {
                break;
            }

            let target_block = BlockId(inode.direct_blocks[block_idx]);
            let mut block_buf = [0u8; BLOCK_SIZE];
            self.device.read_block(target_block, &mut block_buf)?;

            let read_size = remaining.min(BLOCK_SIZE);
            output.extend_from_slice(&block_buf[..read_size]);
            remaining -= read_size;
        }

        Ok(output)
    }

    pub fn lookup(&self, path: &str) -> Result<InodeId, FsError> {
        let (_parents, filename) = PathParser::parse(path)?;
        self.dirs.lookup(InodeId(0), filename)
    }
}
