use super::*;
use crate::files::MemoryRoot;

fn root() -> Arc<dyn FileStore> {
    let files = MemoryRoot::new();
    files.insert("A/hello.cas", b"hello".to_vec()).unwrap();
    files.insert("A/game.asm", b"ORG 1000H".to_vec()).unwrap();
    files.insert("A/sub/inner.bas", b"10 END".to_vec()).unwrap();
    files.mkdir("B").unwrap();
    Arc::new(files)
}

fn names(files: &dyn FileStore, loc: &Location) -> Vec<String> {
    list(files, loc)
        .unwrap()
        .into_iter()
        .map(|i| i.name)
        .collect()
}

fn items(files: &dyn FileStore, loc: &Location, wanted: &[&str]) -> Vec<Item> {
    list(files, loc)
        .unwrap()
        .into_iter()
        .filter(|i| wanted.contains(&i.name.as_str()))
        .collect()
}

#[test]
fn locations_walk_up_through_disks_and_folders() {
    let disk = Location {
        dir: "games".into(),
        disk: Some(DiskLocation {
            image: "games/x.dsk".into(),
            dir: "SUB".into(),
        }),
    };
    assert_eq!(disk.label(), "/games/x.dsk:/SUB");
    let up = disk.parent();
    assert_eq!(up.disk.as_ref().unwrap().dir, "");
    assert_eq!(up.parent(), Location::root_dir("games"));
    assert_eq!(Location::root_dir("games").parent(), Location::root_dir(""));
    assert!(Location::root_dir("").is_top());
}

#[test]
fn copies_folders_and_files_between_root_folders() {
    let files = root();
    let a = Location::root_dir("A");
    let b = Location::root_dir("B");
    let transfer = plan_transfer(
        files.as_ref(),
        TransferKind::Copy,
        &a,
        &b,
        items(files.as_ref(), &a, &["hello.cas", "sub"]),
    )
    .unwrap();
    assert!(transfer.conflicts.is_empty());
    assert_eq!(run_transfer(files.as_ref(), &transfer).unwrap(), 2);
    assert_eq!(names(files.as_ref(), &b), ["sub", "hello.cas"]);
    assert_eq!(files.read("B/sub/inner.bas").unwrap(), b"10 END");

    let again = plan_transfer(
        files.as_ref(),
        TransferKind::Copy,
        &a,
        &b,
        items(files.as_ref(), &a, &["hello.cas"]),
    )
    .unwrap();
    assert_eq!(again.conflicts, ["hello.cas"]);

    let into_self = plan_transfer(
        files.as_ref(),
        TransferKind::Copy,
        &Location::root_dir(""),
        &Location::root_dir("A/sub"),
        items(files.as_ref(), &Location::root_dir(""), &["A"]),
    );
    assert!(into_self.is_err());
}

#[test]
fn copies_into_and_out_of_a_disk_image() {
    let files = root();
    let a = Location::root_dir("A");
    assert_eq!(
        new_disk(files.as_ref(), &a, "work", DiskGeometry::TVC_720K).unwrap(),
        "work.dsk"
    );
    let disk = Location {
        dir: "A".into(),
        disk: Some(DiskLocation {
            image: "A/work.dsk".into(),
            dir: String::new(),
        }),
    };
    let transfer = plan_transfer(
        files.as_ref(),
        TransferKind::Copy,
        &a,
        &disk,
        items(files.as_ref(), &a, &["hello.cas", "game.asm"]),
    )
    .unwrap();
    run_transfer(files.as_ref(), &transfer).unwrap();
    assert_eq!(names(files.as_ref(), &disk), ["GAME.ASM", "HELLO.CAS"]);
    assert!(
        plan_transfer(
            files.as_ref(),
            TransferKind::Copy,
            &a,
            &disk,
            items(files.as_ref(), &a, &["sub"]),
        )
        .is_err(),
        "folders do not go into disks"
    );

    // Move out to B: the disk loses the file.
    let b = Location::root_dir("B");
    let out = plan_transfer(
        files.as_ref(),
        TransferKind::Move,
        &disk,
        &b,
        items(files.as_ref(), &disk, &["HELLO.CAS"]),
    )
    .unwrap();
    run_transfer(files.as_ref(), &out).unwrap();
    assert_eq!(files.read("B/HELLO.CAS").unwrap(), b"hello");
    assert_eq!(names(files.as_ref(), &disk), ["GAME.ASM"]);

    rename_item(files.as_ref(), &disk, "GAME.ASM", "main.asm").unwrap();
    assert_eq!(names(files.as_ref(), &disk), ["MAIN.ASM"]);
    delete_items(
        files.as_ref(),
        &disk,
        &items(files.as_ref(), &disk, &["MAIN.ASM"]),
    )
    .unwrap();
    assert!(names(files.as_ref(), &disk).is_empty());
    assert!(make_folder(files.as_ref(), &disk, "X").is_err());
}

#[test]
fn deletes_folders_recursively_and_renames() {
    let files = root();
    let a = Location::root_dir("A");
    make_folder(files.as_ref(), &a, "new").unwrap();
    assert!(make_folder(files.as_ref(), &a, "new").is_err());
    rename_item(files.as_ref(), &a, "hello.cas", "hi.cas").unwrap();
    delete_items(
        files.as_ref(),
        &a,
        &items(files.as_ref(), &a, &["sub", "new"]),
    )
    .unwrap();
    assert_eq!(names(files.as_ref(), &a), ["game.asm", "hi.cas"]);
    assert!(rename_item(files.as_ref(), &a, "hi.cas", "x/y").is_err());
}

#[test]
fn mounted_paths_are_busy() {
    let busy = vec!["A".to_string(), "games/x.dsk".to_string()];
    assert!(touches_busy("A", &busy));
    assert!(touches_busy("games/x.dsk", &busy));
    assert!(touches_busy("games", &busy), "contains a mounted disk");
    assert!(!touches_busy("B", &busy));
    assert!(!touches_busy("Ab", &busy));
}

#[test]
fn preview_shows_text_or_hex() {
    assert_eq!(preview(b"10 PRINT\n"), "10 PRINT\n");
    let hex = preview(&[0, 1, 0x41]);
    assert!(hex.starts_with("000000  00 01 41"));
    assert!(hex.trim_end().ends_with("..A"));
}

#[test]
fn imports_into_folders_and_disks() {
    let files = root();
    let b = Location::root_dir("B");
    let uploads = vec![("my prog.bas".to_string(), b"10".to_vec())];
    assert_eq!(
        import(files.as_ref(), &b, &uploads).unwrap(),
        ["my prog.bas"]
    );
    new_disk(files.as_ref(), &b, "d.dsk", DiskGeometry::TVC_360K).unwrap();
    let disk = Location {
        dir: "B".into(),
        disk: Some(DiskLocation {
            image: "B/d.dsk".into(),
            dir: String::new(),
        }),
    };
    assert_eq!(
        import(files.as_ref(), &disk, &uploads).unwrap(),
        ["MYPROG.BAS"]
    );
    let zip = zip_files(&uploads).unwrap();
    assert!(crate::emu::is_zip_data(&zip));
}
