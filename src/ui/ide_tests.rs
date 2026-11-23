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
    let info = binary_info("A/hi.cas", &out.cas);
    assert!(info.starts_with("hi.cas\n"));
    assert!(info.contains("10 PRINT 42"), "{info}");
}
