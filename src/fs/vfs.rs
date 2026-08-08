use std::sync::Arc;

use crate::alloc::bitmap::BitmapAllocator;
use crate::device::{BlockDevice, BlockId};
use crate::error::FsError;
use crate::spec::dirent::{DirEntry, DIRENTS_PER_BLOCK};
use crate::spec::inode::{FileType, OnDiskInode, INODE_DIRECT_POINTERS};
use crate::spec::superblock::Superblock;
use crate::spec::{OnDiskStruct, BLOCK_SIZE, FS_MAGIC, TOTAL_INODES};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InodeId(pub u32);

pub struct FileSystem {
    device: Arc<dyn BlockDevice>,
    superblock: Superblock,
}

impl FileSystem {
    pub fn format(device: Arc<dyn BlockDevice>, total_blocks: u32) -> Result<Self, FsError> {
        let inode_table_blocks = ((TOTAL_INODES * std::mem::size_of::<OnDiskInode>()) + BLOCK_SIZE - 1) / BLOCK_SIZE;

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

        let zero_block = [0u8; BLOCK_SIZE];
        for b in 1..sb.data_blocks_start {
            device.write_block(BlockId(b), &zero_block)?;
        }

        let fs = Self { device, superblock: sb };

        let root_ino = BitmapAllocator::alloc(fs.device.as_ref(), BlockId(sb.inode_bitmap_block), sb.total_inodes)?;
        assert_eq!(root_ino, 0);

        let root_data_block = BitmapAllocator::alloc(fs.device.as_ref(), BlockId(sb.block_bitmap_block), sb.total_blocks)?;

        let mut direct = [0u32; INODE_DIRECT_POINTERS];
        direct[0] = root_data_block + sb.data_blocks_start;

        let root_inode = OnDiskInode {
            file_type: FileType::Directory as u16,
            links_count: 1,
            size: 0,
            direct_blocks: direct,
            indirect_block: 0,
            _padding: [0u8; 68],
        };

        fs.write_inode(InodeId(0), &root_inode)?;
        Ok(fs)
    }

    pub fn read_inode(&self, id: InodeId) -> Result<OnDiskInode, FsError> {
        let inodes_per_block = BLOCK_SIZE / std::mem::size_of::<OnDiskInode>();
        let block_offset = id.0 / inodes_per_block as u32;
        let index_in_block = id.0 % inodes_per_block as u32;

        let target_block = BlockId(self.superblock.inode_table_block + block_offset);
        let mut buf = [0u8; BLOCK_SIZE];
        self.device.read_block(target_block, &mut buf)?;

        let start = index_in_block as usize * std::mem::size_of::<OnDiskInode>();
        let inode = OnDiskInode::from_bytes(&buf[start..]);
        Ok(inode)
    }

    pub fn write_inode(&self, id: InodeId, inode: &OnDiskInode) -> Result<(), FsError> {
        let inodes_per_block = BLOCK_SIZE / std::mem::size_of::<OnDiskInode>();
        let block_offset = id.0 / inodes_per_block as u32;
        let index_in_block = id.0 % inodes_per_block as u32;

        let target_block = BlockId(self.superblock.inode_table_block + block_offset);
        let mut buf = [0u8; BLOCK_SIZE];
        self.device.read_block(target_block, &mut buf)?;

        let start = index_in_block as usize * std::mem::size_of::<OnDiskInode>();
        buf[start..start + std::mem::size_of::<OnDiskInode>()].copy_from_slice(inode.as_bytes());

        self.device.write_block(target_block, &buf)
    }

    pub fn create_file(&self, path: &str) -> Result<InodeId, FsError> {
        self.create_entry(path, FileType::Regular)
    }

    fn create_entry(&self, path: &str, file_type: FileType) -> Result<InodeId, FsError> {
        let (parent_ino_id, filename) = self.parse_path(path)?;
        let parent_inode = self.read_inode(parent_ino_id)?;

        if parent_inode.file_type != FileType::Directory as u16 {
            return Err(FsError::NotADirectory);
        }

        let mut block_buf = [0u8; BLOCK_SIZE];
        self.device.read_block(BlockId(parent_inode.direct_blocks[0]), &mut block_buf)?;

        for i in 0..DIRENTS_PER_BLOCK {
            let offset = i * std::mem::size_of::<DirEntry>();
            let entry = DirEntry::from_bytes(&block_buf[offset..]);
            if entry.inode_id != 0 {
                let name = std::str::from_utf8(&entry.name[..entry.name_len as usize])
                    .map_err(|_| FsError::Corrupted("Invalid UTF-8 filename"))?;
                if name == filename {
                    return Err(FsError::AlreadyExists);
                }
            }
        }

        let block_idx = BitmapAllocator::alloc(self.device.as_ref(), BlockId(self.superblock.block_bitmap_block), self.superblock.total_blocks)?;
        let data_block = block_idx + self.superblock.data_blocks_start;

        let mut direct = [0u32; INODE_DIRECT_POINTERS];
        direct[0] = data_block;

        let new_inode = OnDiskInode {
            file_type: file_type as u16,
            links_count: 1,
            size: 0,
            direct_blocks: direct,
            indirect_block: 0,
            _padding: [0u8; 68],
        };

        let inode_idx = BitmapAllocator::alloc(self.device.as_ref(), BlockId(self.superblock.inode_bitmap_block), self.superblock.total_inodes)?;
        let new_ino_id = InodeId(inode_idx);
        self.write_inode(new_ino_id, &new_inode)?;

        let mut placed = false;
        for i in 0..DIRENTS_PER_BLOCK {
            let offset = i * std::mem::size_of::<DirEntry>();
            let entry = DirEntry::from_bytes(&block_buf[offset..]);
            if entry.inode_id == 0 {
                let mut name_bytes = [0u8; crate::spec::dirent::MAX_FILENAME_LEN];
                name_bytes[..filename.len()].copy_from_slice(filename.as_bytes());

                let new_entry = DirEntry {
                    inode_id: new_ino_id.0,
                    name_len: filename.len() as u8,
                    file_type: file_type as u8,
                    name: name_bytes,
                };

                block_buf[offset..offset + std::mem::size_of::<DirEntry>()].copy_from_slice(new_entry.as_bytes());
                placed = true;
                break;
            }
        }

        if !placed {
            return Err(FsError::NoFreeBlocks);
        }

        self.device.write_block(BlockId(parent_inode.direct_blocks[0]), &block_buf)?;
        Ok(new_ino_id)
    }

    pub fn write_file(&self, path: &str, data: &[u8]) -> Result<usize, FsError> {
        let ino_id = self.lookup(path)?;
        let mut inode = self.read_inode(ino_id)?;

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
                let idx = BitmapAllocator::alloc(self.device.as_ref(), BlockId(self.superblock.block_bitmap_block), self.superblock.total_blocks)?;
                inode.direct_blocks[block_idx] = idx + self.superblock.data_blocks_start;
            }

            let target_block = BlockId(inode.direct_blocks[block_idx]);
            let write_size = remaining.min(BLOCK_SIZE);

            let mut block_buf = [0u8; BLOCK_SIZE];
            block_buf[..write_size].copy_from_slice(&data[bytes_written..bytes_written + write_size]);

            self.device.write_block(target_block, &block_buf)?;

            bytes_written += write_size;
            remaining -= write_size;
        }

        inode.size = bytes_written as u32;
        self.write_inode(ino_id, &inode)?;

        Ok(bytes_written)
    }

    pub fn read_file(&self, path: &str) -> Result<Vec<u8>, FsError> {
        let ino_id = self.lookup(path)?;
        let inode = self.read_inode(ino_id)?;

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

    fn lookup(&self, path: &str) -> Result<InodeId, FsError> {
        let (parent_ino, filename) = self.parse_path(path)?;
        let parent_inode = self.read_inode(parent_ino)?;

        let mut block_buf = [0u8; BLOCK_SIZE];
        self.device.read_block(BlockId(parent_inode.direct_blocks[0]), &mut block_buf)?;

        for i in 0..DIRENTS_PER_BLOCK {
            let offset = i * std::mem::size_of::<DirEntry>();
            let entry = DirEntry::from_bytes(&block_buf[offset..]);
            if entry.inode_id != 0 {
                let name = std::str::from_utf8(&entry.name[..entry.name_len as usize])
                    .map_err(|_| FsError::Corrupted("Invalid UTF-8 filename"))?;
                if name == filename {
                    return Ok(InodeId(entry.inode_id));
                }
            }
        }
        Err(FsError::NotFound)
    }

    fn parse_path<'a>(&self, path: &'a str) -> Result<(InodeId, &'a str), FsError> {
        let clean = path.trim_matches('/');
        if clean.is_empty() {
            return Err(FsError::OutOfBounds);
        }
        let parts: Vec<&str> = clean.split('/').collect();
        let filename = parts.last().ok_or(FsError::NotFound)?;
        Ok((InodeId(0), filename))
    }
}