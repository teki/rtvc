use super::*;

fn tokens(kind: SourceKind, text: &str) -> Vec<(&str, Token)> {
    let runs = highlight(kind, text);
    // Runs cover the text exactly, in order.
    let mut end = 0;
    for (range, _) in &runs {
        assert_eq!(range.start, end);
        end = range.end;
    }
    assert_eq!(end, text.len());
    runs.into_iter()
        .map(|(range, token)| (&text[range], token))
        .filter(|(text, _)| !text.trim().is_empty())
        .collect()
}

#[test]
fn basic_highlighting() {
    use Token::*;
    assert_eq!(
        tokens(SourceKind::Basic, "10 PRINT \"HI\";A$:REM note\n"),
        [
            ("10", LineNumber),
            ("PRINT", Keyword),
            ("\"HI\"", Text),
            (";A$:", Plain),
            ("REM", Keyword),
            (" note\n", Comment),
        ]
    );
    assert_eq!(
        tokens(SourceKind::Basic, "20 x=1.5 ! árvíztűrő"),
        [
            ("20", LineNumber),
            (" x=", Plain),
            ("1.5", Number),
            ("! árvíztűrő", Comment),
        ]
    );
}

#[test]
fn asm_highlighting() {
    use Token::*;
    assert_eq!(
        tokens(
            SourceKind::Asm,
            "START: LD A,'x' ; go\n  EX AF,AF'\n  JP NZ,$1A3E\n"
        ),
        [
            ("START:", Label),
            ("LD", Keyword),
            ("A", Register),
            (",", Plain),
            ("'x'", Text),
            ("; go\n", Comment),
            ("EX", Keyword),
            ("AF", Register),
            (",", Plain),
            ("AF'", Register),
            ("JP", Keyword),
            ("NZ", Register),
            (",", Plain),
            ("$1A3E", Number),
        ]
    );
    assert_eq!(
        tokens(SourceKind::Text, "plain ; text"),
        [("plain ; text", Token::Plain)]
    );
}

#[test]
fn cursor_positions() {
    let text = "ab\ncd\n\nő";
    assert_eq!(line_and_column(text, 0), (1, 1));
    assert_eq!(line_and_column(text, 4), (2, 2));
    assert_eq!(line_and_column(text, 8), (4, 2));
    assert_eq!(char_index_of_line(text, 1), 0);
    assert_eq!(char_index_of_line(text, 2), 3);
    assert_eq!(char_index_of_line(text, 4), 7);
    assert_eq!(char_index_of_line(text, 99), 8);
}

#[test]
fn cas_info_lists_basic() {
    let files = crate::files::MemoryRoot::new();
    let out = crate::studio::build(&files, "A/hi.bas", "10 PRINT 42\n").unwrap();
    let (header, listing) = binary_header("A/hi.cas", &out.cas);
    assert!(header.starts_with("hi.cas  "), "{header}");
    assert!(listing.unwrap().contains("10 PRINT 42"));
}

#[test]
fn find_wraps_and_ignores_case() {
    let text = "Print a\nPRINT b\nőrző ŐR";
    assert_eq!(count_matches(text, "print"), 2);
    assert_eq!(find(text, "print", 0, false), Some((0, 5)));
    assert_eq!(find(text, "print", 5, false), Some((8, 13)));
    assert_eq!(find(text, "print", 13, false), Some((0, 5)));
    assert_eq!(find(text, "print", 8, true), Some((0, 5)));
    assert_eq!(find(text, "print", 0, true), Some((8, 13)));
    assert_eq!(find(text, "őr", 0, false), Some((16, 18)));
    assert_eq!(count_matches(text, "őr"), 2);
    assert_eq!(find(text, "nope", 0, false), None);
    assert_eq!(find(text, "", 0, false), None);
}

#[test]
fn selections_cover_whole_lines() {
    let text = "ab\ncd\n\nef";
    assert_eq!(selected_lines(text, (4, 4)), [(3, 5)]);
    assert_eq!(selected_lines(text, (1, 4)), [(0, 2), (3, 5)]);
    // Ending at the start of a line leaves that line out.
    assert_eq!(selected_lines(text, (0, 3)), [(0, 2)]);
    assert_eq!(selected_lines(text, (9, 9)), [(7, 9)]);
    assert!(spans_lines(text, 1, 4));
    assert!(!spans_lines(text, 0, 2));
}

#[test]
fn comments_toggle_per_language() {
    let basic = "10 PRINT 1\n20 GOTO 10\n\n30 END";
    let (text, range) = toggle_comment(SourceKind::Basic, basic, (2, 13)).unwrap();
    assert_eq!(text, "10 ! PRINT 1\n20 ! GOTO 10\n\n30 END");
    assert_eq!(range, (0, 25));
    let (text, _) = toggle_comment(SourceKind::Basic, &text, range).unwrap();
    assert_eq!(text, basic);

    let asm = "START: LD A,1\n  ; note\n  RET";
    // Not every line is commented, so all get one.
    let (text, _) = toggle_comment(SourceKind::Asm, asm, (0, 28)).unwrap();
    assert_eq!(text, "; START: LD A,1\n  ; ; note\n  ; RET");
    let (text, _) = toggle_comment(SourceKind::Asm, &text, (0, 0)).unwrap();
    assert_eq!(text, "START: LD A,1\n  ; ; note\n  ; RET");
    assert!(toggle_comment(SourceKind::Text, asm, (0, 0)).is_none());
}

#[test]
fn indent_and_unindent_lines() {
    let text = "a\n\n  b\nc";
    let (indented, range) = indent_lines(text, (0, 6), false);
    assert_eq!(indented, "\ta\n\n\t  b\nc");
    assert_eq!(range, (0, 8));
    let (back, _) = indent_lines(&indented, range, true);
    assert_eq!(back, text);
    let (back, _) = indent_lines("      x", (0, 0), true);
    assert_eq!(back, "  x");
}

/// Timing of a frame's highlight and layout work on large files; run with
/// `cargo test --release --lib editor_speed -- --ignored --nocapture`.
#[test]
#[ignore]
fn editor_speed_on_rom_listings() {
    let ctx = egui::Context::default();
    for path in ["roms/TVC12_D4.64K.asm", "roms/48.rom.asm"] {
        let text = std::fs::read_to_string(path).unwrap();
        let font = FontId::monospace(13.0);
        let time = |label: &str, f: &mut dyn FnMut()| {
            let start = std::time::Instant::now();
            for _ in 0..10 {
                f();
            }
            eprintln!(
                "{path} {label}: {:.2} ms",
                start.elapsed().as_secs_f64() * 100.0
            );
        };
        time("highlight", &mut || {
            std::hint::black_box(highlight(SourceKind::Asm, &text));
        });
        time("layout job", &mut || {
            std::hint::black_box(layout_job(SourceKind::Asm, &text, &font, true));
        });
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            let start = std::time::Instant::now();
            let job = layout_job(SourceKind::Asm, &text, &font, true);
            ctx.fonts_mut(|fonts| fonts.layout_job(job));
            eprintln!(
                "{path} first galley: {:.2} ms",
                start.elapsed().as_secs_f64() * 1000.0
            );
            let start = std::time::Instant::now();
            let job = layout_job(SourceKind::Asm, &text, &font, true);
            ctx.fonts_mut(|fonts| fonts.layout_job(job));
            eprintln!(
                "{path} cached galley: {:.2} ms",
                start.elapsed().as_secs_f64() * 1000.0
            );
            let job = layout_job(SourceKind::Asm, &text, &font, true);
            let start = std::time::Instant::now();
            ctx.fonts_mut(|fonts| fonts.layout_job(job.clone()));
            eprintln!(
                "{path} cached job, cached galley: {:.2} ms",
                start.elapsed().as_secs_f64() * 1000.0
            );
            let mut edited = text.clone();
            let middle = edited[..edited.len() / 2].rfind('\n').unwrap() + 1;
            edited.insert(middle, 'x');
            let start = std::time::Instant::now();
            let job = layout_job(SourceKind::Asm, &edited, &font, true);
            ctx.fonts_mut(|fonts| fonts.layout_job(job));
            eprintln!(
                "{path} one-line edit: {:.2} ms",
                start.elapsed().as_secs_f64() * 1000.0
            );
        });
    }
}

#[test]
fn hex_view_lines() {
    let bytes: Vec<u8> = (0x3E..0x50).collect();
    assert_eq!(
        hex_line(&bytes, 0, 8),
        "00000000  3E 3F 40 41 42 43 44 45  >?@ABCDE"
    );
    assert_eq!(
        hex_line(&bytes, 16, 16),
        "00000010  4E 4F                                            NO"
    );
    assert_eq!(hex_line(&[0x00, 0x7F, 0xC1], 0, 8).split_at(35).1, "...");
    assert_eq!(hex_columns(1000.0, 8.0), 16);
    assert_eq!(hex_columns(500.0, 8.0), 8);
}

#[test]
fn run_writes_the_cas_as_build_does() {
    let root = std::env::temp_dir().join(format!("rtvc-ide-run-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let mut emu = Emu::new(crate::emu::MachineType::from_id(crate::emu::DEV_BOOT_MACHINE).unwrap());
    emu.set_root_dir(root.clone());
    emu.load_roms();
    let place = Place::of(&emu);
    let mut ide = Ide::default();
    ide.project = Some(Project::create(place.store.as_ref(), "", "Hello", Starter::Basic).unwrap());

    let command = Command::Run {
        reset: false,
        full_screen: false,
    };
    assert!(ide.run_command(&place, &mut emu, command).is_some());
    let cas = place
        .store
        .read("Hello/main.cas")
        .expect("Run wrote main.cas");
    assert!(
        ide.pane.status.starts_with("Running main.bas"),
        "{}",
        ide.pane.status
    );
    let built = studio::build(
        place.store.as_ref(),
        "Hello/main.bas",
        &String::from_utf8(place.store.read("Hello/main.bas").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(cas, built.cas);
    let _ = std::fs::remove_dir_all(root);
}
