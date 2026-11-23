use super::*;

fn tvc_boot_sector() -> [u8; BOOT_SECTOR_LEN] {
    let mut boot = [0u8; BOOT_SECTOR_LEN];
    boot[0..3].copy_from_slice(&[0xEB, 0xFE, 0x90]);
    boot[3..11].copy_from_slice(b"DiskMgr1");
    boot[11..13].copy_from_slice(&512u16.to_le_bytes());
    boot[13] = 2;
    boot[14..16].copy_from_slice(&1u16.to_le_bytes());
    boot[16] = 2;
    boot[17..19].copy_from_slice(&112u16.to_le_bytes());
    boot[19..21].copy_from_slice(&720u16.to_le_bytes());
    boot[21] = 0xF8;
    boot[22..24].copy_from_slice(&2u16.to_le_bytes());
    boot[24..26].copy_from_slice(&9u16.to_le_bytes());
    boot[26..28].copy_from_slice(&1u16.to_le_bytes());
    boot[32..36].copy_from_slice(&[0x53, 0x58, 0xC0, 0x32]);
    boot
}

#[test]
fn recognizes_tvc_boot_sector_without_pc_signature() {
    assert!(should_synthesize_boot_signature(&tvc_boot_sector()));
}

#[test]
fn presents_legacy_tvc_boot_sector_as_fat_compatible() {
    let mut disk = TvcDiskImage::new(Cursor::new(tvc_boot_sector())).unwrap();
    let mut boot = [0u8; BOOT_SECTOR_LEN];
    disk.read_exact(&mut boot).unwrap();
    assert_eq!(&boot[32..36], &[0, 0, 0, 0]);
    assert_eq!(&boot[510..512], &[0x55, 0xAA]);
}

#[test]
fn host_names_become_dos_names() {
    assert_eq!(dos_name("hello.cas").unwrap(), "HELLO.CAS");
    assert_eq!(dos_name("a long name.basic").unwrap(), "ALONGNAM.BAS");
    assert_eq!(dos_name("é+x").unwrap(), "__X");
    assert_eq!(dos_name("README").unwrap(), "README");
    assert_eq!(dos_name(".hidden").unwrap(), "HIDDEN");
    assert!(dos_name("...").is_err());
}

#[test]
fn new_disk_round_trips_files() {
    for geometry in [DiskGeometry::TVC_360K, DiskGeometry::TVC_720K] {
        let mut disk = DskImage::new(geometry).unwrap();
        assert_eq!(disk.bytes().len(), geometry.bytes);
        assert_eq!(&disk.bytes()[..3], &[0xEB, 0xFE, 0x90]);
        assert!(disk.list("").unwrap().is_empty());
        let free = disk.free_bytes().unwrap();

        disk.write("HELLO.CAS", b"first").unwrap();
        disk.write("HELLO.CAS", b"second").unwrap();
        disk.write("A.BAS", &[7; 3000]).unwrap();
        let names: Vec<_> = disk
            .list("")
            .unwrap()
            .into_iter()
            .map(|e| (e.name, e.size))
            .collect();
        assert_eq!(
            names,
            [("A.BAS".to_string(), 3000), ("HELLO.CAS".to_string(), 6)]
        );
        assert_eq!(disk.read("hello.cas").unwrap(), b"second");
        assert_eq!(disk.free_bytes().unwrap(), free - 4096);

        // The bytes reopen as the same disk.
        let mut reopened = DskImage::open(disk.clone().into_bytes()).unwrap();
        assert_eq!(reopened.read("A.BAS").unwrap(), vec![7; 3000]);
        reopened.delete("A.BAS").unwrap();
        assert_eq!(reopened.size_of("A.BAS").unwrap(), None);
        assert_eq!(reopened.free_bytes().unwrap(), free - 1024);
        assert!(reopened.read("A.BAS").is_err());
    }
}

#[test]
fn rejects_long_names_full_disks_and_garbage() {
    let mut disk = DskImage::new(DiskGeometry::TVC_360K).unwrap();
    assert!(disk.write("hello.cas", b"x").is_err(), "lower case");
    assert!(disk.write("TOOLONGNAME.CAS", b"x").is_err());
    let free = disk.free_bytes().unwrap() as usize;
    let err = disk.write("BIG.BIN", &vec![0; free + 1]).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::StorageFull);
    disk.write("BIG.BIN", &vec![0; free]).unwrap();
    assert!(DskImage::open(vec![0; 1000]).is_err());
    assert!(DskImage::open(vec![0; 10]).is_err());
}

#[test]
fn reads_the_bundled_vt_dos_system_disk() {
    let bytes = std::fs::read("progs/VTDOS-SYSTEM.DSK").unwrap();
    let mut disk = DskImage::open(bytes.clone()).unwrap();
    let entries = disk.list("").unwrap();
    assert!(!entries.is_empty());
    let file = entries.iter().find(|e| !e.is_dir).unwrap();
    assert_eq!(disk.read(&file.name).unwrap().len() as u64, file.size);
    assert_eq!(
        disk.bytes(),
        &bytes[..],
        "reading leaves the image unchanged"
    );
}
