use std::sync::Arc;
use filesys_rs::{FileSystem, RamDisk, spec::BLOCK_SIZE};

#[test]
fn test_zero_dep_filesystem() {
    let ramdisk = Arc::new(RamDisk::new(1024, BLOCK_SIZE));
    let fs = FileSystem::format(ramdisk, 1024).expect("Format failed");

    fs.create_file("/demo.txt").expect("Create failed");

    let text = b"Standard Rust FileSystem LLD with zero external crate dependencies!";
    fs.write_file("/demo.txt", text).expect("Write failed");

    let read_data = fs.read_file("/demo.txt").expect("Read failed");
    assert_eq!(read_data, text);
}