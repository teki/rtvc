use super::*;
use crate::cas::{TVC_CAS_HEADER_LEN, decode_cas_container};
use crate::files::MemoryRoot;

#[test]
fn kinds_follow_the_extension() {
    assert_eq!(SourceKind::of("A/game.BAS"), SourceKind::Basic);
    assert_eq!(SourceKind::of("A/game.asm"), SourceKind::Asm);
    assert_eq!(SourceKind::of("A/lib.inc"), SourceKind::Asm);
    assert_eq!(SourceKind::of("A/game.cas"), SourceKind::Binary);
    assert_eq!(SourceKind::of("A/notes.txt"), SourceKind::Text);
    assert_eq!(SourceKind::of("A/tune.MUS"), SourceKind::Music);
    assert_eq!(SourceKind::of("A/README"), SourceKind::Text);
    assert_eq!(
        output_paths("A/x/game.asm"),
        ("A/x/game.cas".into(), "A/x/game.toml".into())
    );
    assert_eq!(
        output_paths("A/game"),
        ("A/game.cas".into(), "A/game.toml".into())
    );
}

#[test]
fn resolves_include_paths_inside_the_root() {
    assert_eq!(resolve("A/x", "lib.inc").as_deref(), Some("A/x/lib.inc"));
    assert_eq!(
        resolve("A/x", "../lib/m.inc").as_deref(),
        Some("A/lib/m.inc")
    );
    assert_eq!(resolve("A/x", "/B/m.inc").as_deref(), Some("B/m.inc"));
    assert_eq!(resolve("A", "../../m.inc"), None);
    assert_eq!(resolve("A", "C:m.inc"), None);
}

#[test]
fn basic_builds_match_rtvc_tocas() {
    let files = MemoryRoot::new();
    let out = build(&files, "A/hello.bas", "10 PRINT 42\n").unwrap();
    let payload = tokenize_program("10 PRINT 42\n").unwrap();
    assert_eq!(
        out.cas,
        encode_tvc_cas(&payload, TVC_CAS_TYPE_BASIC, 0x00, 0)
    );
    assert!(out.symbols.is_none());

    let err = build(&files, "A/hello.bas", "10 PRINT 1\n10 END\n").unwrap_err();
    assert_eq!(err.line, Some(2));
    assert_eq!(err.to_string(), "hello.bas:2: duplicate line number 10");
}

#[test]
fn asm_builds_read_includes_from_the_store() {
    let files = MemoryRoot::new();
    files
        .insert("A/lib/consts.inc", b"VALUE EQU 42\n".to_vec())
        .unwrap();
    let source = "  ORG 4000H\n  INCLUDE \"../lib/consts.inc\"\nSTART: LD A,VALUE\n  RET\n";
    let out = build(&files, "A/src/game.asm", source).unwrap();
    let (_, stream) = decode_cas_container(&out.cas).unwrap();
    assert!(stream.len() > 3);
    assert!(out.cas.len() > TVC_CAS_HEADER_LEN);
    let symbols = out.symbols.unwrap();
    assert!(symbols.contains("format = \"rtvc-asm-v1\""));
    assert!(symbols.contains("VALUE = 0x002A"));

    let err = build(&files, "A/src/game.asm", "  LD A,MISSING\n").unwrap_err();
    assert_eq!(err.file, "A/src/game.asm");
    assert_eq!(err.line, Some(1));

    let err = build(&files, "A/src/game.asm", "  INCLUDE \"nope.inc\"\n").unwrap_err();
    assert!(err.message.contains("nope.inc"), "{err}");

    files.insert("A/lib/bad.inc", b"  NOPE\n".to_vec()).unwrap();
    let err = build(&files, "A/src/game.asm", "  INCLUDE \"../lib/bad.inc\"\n").unwrap_err();
    assert_eq!(err.file, "A/lib/bad.inc");
    assert_eq!(err.to_string().split(':').next(), Some("bad.inc"));
}

#[test]
fn text_files_are_not_built() {
    let err = build(&MemoryRoot::new(), "A/notes.txt", "hi").unwrap_err();
    assert!(err.message.contains("not built"));
}

#[test]
fn asm_builds_read_incgfx_images_from_the_store() {
    let files = MemoryRoot::new();
    files
        .insert(
            "A/art/ship.gfx",
            b"mode 2\nsprite SHIP 8x1\n1.......\n".to_vec(),
        )
        .unwrap();
    let source = "  ORG 4000H\n  RET\n  INCGFX \"../art/ship.gfx\"\n";
    let out = build(&files, "A/src/game.asm", source).unwrap();
    let symbols = out.symbols.unwrap();
    assert!(symbols.contains("SHIP = 0x4001"), "{symbols}");
    assert!(symbols.contains("SHIP_W = 0x0008"), "{symbols}");
    files
        .insert("A/art/bad.gfx", b"mode 2\nsprite S 7x1\n".to_vec())
        .unwrap();
    let err = build(&files, "A/src/game.asm", "  INCGFX \"../art/bad.gfx\"\n").unwrap_err();
    assert_eq!((err.file.as_str(), err.line), ("A/art/bad.gfx", Some(2)));
}

#[test]
fn asm_builds_play_incmus_songs_with_the_built_in_players() {
    let files = MemoryRoot::new();
    let root = env!("CARGO_MANIFEST_DIR");
    for (song, player, start) in [
        (
            "tier0-demo.mus",
            "tvcmus0.inc",
            "LD HL,TIER0DEMO\n  CALL MUS0_START\n",
        ),
        (
            "adsr-demo.mus",
            "tvc3ch_adsr.inc",
            "LD HL,ADSRDEMO\n  LD BC,ADSRDEMO_BPM*MUS3_STEP_KBPM/1000\n  CALL MUS3_START\n",
        ),
    ] {
        let text = std::fs::read(format!("{root}/coding/music/{song}")).unwrap();
        files.insert(&format!("A/music/{song}"), text).unwrap();
        let mut source = String::from("  BASIC_START\n");
        if player == "tvc3ch_adsr.inc" {
            for name in ["IRQ_ENTER", "IRQ_LEAVE", "TICK_ENTER", "TICK_LEAVE"] {
                source.push_str(&format!("  MACRO MUS3_{name}\n  ENDM\n"));
            }
        }
        source.push_str(&format!(
            "  {start}  RET\n  INCLUDE \"{player}\"\n  INCMUS \"../music/{song}\"\n"
        ));
        let out = build(&files, "A/src/game.asm", &source)
            .unwrap_or_else(|err| panic!("{song}: {err:?}"));
        let symbols = out.symbols.unwrap();
        assert!(symbols.contains("_ENGINE = "), "{symbols}");
        assert!(symbols.contains("_SIZE = "), "{symbols}");
    }
    // A song error points into the .mus file.
    files
        .insert(
            "A/music/bad.mus",
            b"song S\nsection a\nH4\nplay a\n".to_vec(),
        )
        .unwrap();
    let err = build(&files, "A/src/game.asm", "  INCMUS \"../music/bad.mus\"\n").unwrap_err();
    assert_eq!((err.file.as_str(), err.line), ("A/music/bad.mus", Some(3)));
}

#[test]
fn asm_build_labels_skip_constants() {
    let files = crate::files::MemoryRoot::new();
    let source = "VALUE EQU 5\n  ORG 4000H\nSTART: LD A,VALUE\nLOOP: JR LOOP\n";
    let output = build(&files, "x.asm", source).unwrap();
    assert_eq!(
        output.labels,
        [(0x4000, "START".to_string()), (0x4002, "LOOP".to_string())]
    );
    assert!(
        build(&files, "x.bas", "10 END\n")
            .unwrap()
            .labels
            .is_empty()
    );
}
