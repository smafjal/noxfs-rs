use std::sync::Arc;
use filesys_rs::{
    device::ramdisk::RamDisk,
    error::FsError,
    fs::vfs::FileSystem,
    spec::BLOCK_SIZE,
};

#[test]
fn test_end_to_end_filesystem_flow() {
    let ramdisk = Arc::new(RamDisk::new(1024, BLOCK_SIZE));
    let fs = FileSystem::format(ramdisk, 1024).expect("Format failed");

    // 1. Create file
    let ino_id = fs.create_file("/test.txt").expect("File creation failed");
    assert_eq!(ino_id.0, 1);

    // 2. Write data
    let text = b"Full zero-dependency Rust file system complete!";
    fs.write_file("/test.txt", text).expect("Write failed");

    // 3. Read data back
    let read_data = fs.read_file("/test.txt").expect("Read failed");
    assert_eq!(read_data, text);

    // 4. Duplicate prevention test
    let dup_res = fs.create_file("/test.txt");
    assert!(matches!(dup_res, Err(FsError::AlreadyExists)));
}