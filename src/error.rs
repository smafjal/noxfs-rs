use std::fmt;

#[derive(Debug)]
pub enum FsError {
    OutOfBounds,
    NoFreeBlocks,
    NoFreeInodes,
    NotFound,
    AlreadyExists,
    NotADirectory,
    IsADirectory,
    Corrupted(&'static str),
}

impl fmt::Display for FsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FsError::OutOfBounds => write!(f, "Block I/O out of bounds"),
            FsError::NoFreeBlocks => write!(f, "No free data blocks available"),
            FsError::NoFreeInodes => write!(f, "No free inodes available"),
            FsError::NotFound => write!(f, "Target node not found"),
            FsError::AlreadyExists => write!(f, "Entry already exists"),
            FsError::NotADirectory => write!(f, "Path element is not a directory"),
            FsError::IsADirectory => write!(f, "Path target is a directory"),
            FsError::Corrupted(msg) => write!(f, "File system data corrupted: {}", msg),
        }
    }
}

impl std::error::Error for FsError {}
