use super::*;

fn temp_root(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("rtvc-files-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn stores(name: &str) -> Vec<(&'static str, Arc<dyn FileStore>)> {
    vec![
        ("dir", Arc::new(RootDir::new(temp_root(name)))),
        ("memory", Arc::new(MemoryRoot::new())),
    ]
}

fn names(store: &dyn FileStore, dir: &str) -> Vec<String> {
    store
        .list(dir)
        .unwrap()
        .into_iter()
        .map(|e| {
            if e.is_dir {
                format!("{}/", e.name)
            } else {
                e.name
            }
        })
        .collect()
}

#[test]
fn paths_cannot_leave_the_root() {
    assert_eq!(normalize("A/./x.cas").unwrap(), "A/x.cas");
    assert_eq!(normalize("A\\B\\").unwrap(), "A/B");
    assert_eq!(normalize("").unwrap(), "");
    for bad in ["../x", "A/../../x", "/etc", "\\x", "C:/x", "A/c:x"] {
        assert!(normalize(bad).is_err(), "{bad}");
    }
    assert_eq!(parent("A/B/x"), "A/B");
    assert_eq!(parent("x"), "");
    assert_eq!(file_name("A/B/x"), "x");
    assert_eq!(join("", "x"), "x");
    assert_eq!(join("A", "x"), "A/x");
}

#[test]
fn backends_list_read_write_and_delete_alike() {
    for (kind, store) in stores("basic") {
        assert!(store.list("").unwrap().is_empty(), "{kind}");
        store.write("A/hello.cas", b"hi").unwrap();
        store.write("A/sub/deep.bas", b"10").unwrap();
        store.write("Zed.txt", b"z").unwrap();
        store.mkdir("B").unwrap();
        assert_eq!(names(store.as_ref(), ""), ["A/", "B/", "Zed.txt"], "{kind}");
        assert_eq!(names(store.as_ref(), "A"), ["sub/", "hello.cas"], "{kind}");
        assert!(store.list("B").unwrap().is_empty(), "{kind}");
        assert_eq!(store.read("A/hello.cas").unwrap(), b"hi", "{kind}");
        assert_eq!(store.list("A").unwrap()[1].size, 2, "{kind}");
        assert!(
            store.is_dir("A/sub") && !store.is_dir("A/hello.cas"),
            "{kind}"
        );
        assert_eq!(
            store.read("A/missing").unwrap_err().kind(),
            io::ErrorKind::NotFound,
            "{kind}"
        );

        assert!(store.delete("A/sub").is_err(), "{kind}: non-empty folder");
        store.delete("A/sub/deep.bas").unwrap();
        store.delete("A/sub").unwrap();
        assert_eq!(names(store.as_ref(), "A"), ["hello.cas"], "{kind}");
        assert!(store.delete("").is_err(), "{kind}");
        assert!(store.write("../x", b"").is_err(), "{kind}");
    }
}

#[test]
fn backends_rename_files_and_folders() {
    for (kind, store) in stores("rename") {
        store.write("A/x.cas", b"x").unwrap();
        store.write("A/sub/y.cas", b"y").unwrap();
        store.rename("A/x.cas", "B/x2.cas").unwrap();
        assert_eq!(store.read("B/x2.cas").unwrap(), b"x", "{kind}");
        assert!(store.rename("A", "B").is_err(), "{kind}: target exists");
        store.rename("A", "C").unwrap();
        assert_eq!(store.read("C/sub/y.cas").unwrap(), b"y", "{kind}");
        assert_eq!(names(store.as_ref(), ""), ["B/", "C/"], "{kind}");
    }
}

#[test]
fn memory_root_queues_changes_but_not_inserts() {
    let root = MemoryRoot::new();
    root.insert("A/old.cas", b"o".to_vec()).unwrap();
    assert!(root.take_changes().is_empty());
    root.write("A/new.cas", b"n").unwrap();
    root.rename("A/old.cas", "A/renamed.cas").unwrap();
    assert_eq!(
        root.take_changes(),
        vec![
            Change::Write("A/new.cas".into(), b"n".to_vec()),
            Change::Delete("A/old.cas".into()),
            Change::Write("A/renamed.cas".into(), b"o".to_vec()),
        ]
    );
    assert!(root.take_changes().is_empty());
}

#[test]
fn drive_store_is_a_flat_view_of_one_folder() {
    for (kind, store) in stores("drive") {
        let drive = DriveStore::new(store.clone(), "games/x").unwrap();
        assert!(drive.list().unwrap().is_empty(), "{kind}: missing folder");
        drive.write("hello.cas", b"h").unwrap();
        store.write("games/x/sub/inner.cas", b"i").unwrap();
        assert_eq!(drive.list().unwrap(), ["hello.cas"], "{kind}");
        assert_eq!(store.read("games/x/hello.cas").unwrap(), b"h", "{kind}");
        assert!(drive.write("../x", b"").is_err(), "{kind}");
        assert!(drive.write("a/b", b"").is_err(), "{kind}");
        assert!(DriveStore::new(store.clone(), "../up").is_err(), "{kind}");
    }
}
