pub mod superblock;
pub mod inode;
pub mod dirent;

pub const BLOCK_SIZE: usize = 4096;
pub const FS_MAGIC: u32 = 0x52555354;
pub const TOTAL_INODES: usize = 128;

/// Helper trait for converting repr(C) structs to/from byte slices safely without external libraries.
pub trait OnDiskStruct: Sized + Copy {
    fn as_bytes(&self) -> &[u8] {
        unsafe {
            std::slice::from_raw_parts(
                self as *const Self as *const u8,
                std::mem::size_of::<Self>(),
            )
        }
    }

    fn from_bytes(bytes: &[u8]) -> Self {
        assert!(bytes.len() >= std::mem::size_of::<Self>());
        unsafe { std::ptr::read_unaligned(bytes.as_ptr() as *const Self) }
    }
}