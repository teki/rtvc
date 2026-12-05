use super::*;
use crate::files::MemoryRoot;

#[test]
fn create_writes_a_project_with_a_starter_entry() {
    let store = MemoryRoot::new();
    let project = Project::create(&store, "", "Laser", Starter::Asm).unwrap();
    assert_eq!(project.dir(), "Laser");
    assert_eq!(project.name(), "Laser");
    assert_eq!(project.entry_path().as_deref(), Some("Laser/main.asm"));
    assert_eq!(project.machine_id(), DEV_BOOT_MACHINE);
    assert_eq!(project.run_method(), RunMethod::Inject);
    assert_eq!(Project::open(&store, "Laser").unwrap(), project);
    assert!(Project::create(&store, "", "Laser", Starter::Basic).is_err());
    assert!(Project::create(&store, "", "a/b", Starter::Basic).is_err());

    // Both starters build.
    for starter in [Starter::Asm, Starter::Basic] {
        let project = Project::create(&store, "games", &format!("{starter:?}"), starter).unwrap();
        let entry = project.entry_path().unwrap();
        let source = String::from_utf8(store.read(&entry).unwrap()).unwrap();
        crate::studio::build(&store, &entry, &source).unwrap();
    }
}

#[test]
fn edits_keep_unknown_keys_and_comments() {
    let store = MemoryRoot::new();
    let text = "# my game\nname = \"Laser \\\"Squad\\\"\"\ncolour = 3\nentry = \"old.asm\"\n";
    store.write("laser/project.toml", text.as_bytes()).unwrap();
    store.write("laser/game.asm", b"").unwrap();
    let mut project = Project::open(&store, "laser").unwrap();
    assert_eq!(project.name(), "Laser \"Squad\"");
    project.set_entry(&store, "laser/game.asm").unwrap();
    project
        .set_machine(&store, "64kplus,tvc12,ex0:vtdos12")
        .unwrap();
    let saved = String::from_utf8(store.read("laser/project.toml").unwrap()).unwrap();
    assert_eq!(
        saved,
        "# my game\nname = \"Laser \\\"Squad\\\"\"\ncolour = 3\nentry = \"game.asm\"\n\
         machine = \"64kplus,tvc12,ex0:vtdos12\"\n"
    );
    let reopened = Project::open(&store, "laser").unwrap();
    assert_eq!(reopened.entry_path().as_deref(), Some("laser/game.asm"));
    assert_eq!(reopened.machine_id(), "64kplus,tvc12,ex0:vtdos12");
}

#[test]
fn entry_rules() {
    let store = MemoryRoot::new();
    let mut project = Project::create(&store, "", "p", Starter::Basic).unwrap();
    for (path, ok) in [
        ("p/sub/game.bas", true),
        ("p/game.asm", true),
        ("p/project.asm", false),
        ("p/lib.inc", false),
        ("p/notes.txt", false),
        ("other/game.asm", false),
        ("pq/game.asm", false),
    ] {
        assert_eq!(project.set_entry(&store, path).is_ok(), ok, "{path}");
    }
    assert_eq!(project.entry().as_deref(), Some("game.asm"));
}

#[test]
fn make_project_guesses_the_entry() {
    let store = MemoryRoot::new();
    store.write("A/game.bas", b"10 END\n").unwrap();
    store.write("A/lib.inc", b"").unwrap();
    store.write("B/one.asm", b"").unwrap();
    store.write("B/two.asm", b"").unwrap();
    store.write("C/x.asm", b"").unwrap();
    store.write("C/main.asm", b"").unwrap();
    assert_eq!(
        Project::make(&store, "A").unwrap().entry().as_deref(),
        Some("game.bas")
    );
    assert_eq!(Project::make(&store, "B").unwrap().entry(), None);
    assert_eq!(
        Project::make(&store, "C").unwrap().entry().as_deref(),
        Some("main.asm")
    );
    assert!(Project::make(&store, "").is_err());
    store.write("games/laser/project.toml", b"").unwrap();
    store.write("D/x.bas", b"").unwrap();
    assert_eq!(find_projects(&store), ["A", "B", "C", "games/laser"]);
    assert_eq!(plain_folders(&store), ["D", "games"]);
}
