use super::*;

#[test]
fn lines_and_rectangles_cover_their_pixels() {
    assert_eq!(
        line_points((0, 0), (3, 1)),
        [(0, 0), (1, 0), (2, 1), (3, 1)]
    );
    assert_eq!(line_points((2, 2), (2, 0)), [(2, 2), (2, 1), (2, 0)]);
    assert_eq!(line_points((1, 1), (1, 1)), [(1, 1)]);
    let mut rect = rect_points((2, 2), (0, 0));
    rect.sort();
    assert_eq!(
        rect,
        [
            (0, 0),
            (0, 1),
            (0, 2),
            (1, 0),
            (1, 2),
            (2, 0),
            (2, 1),
            (2, 2)
        ]
    );
    assert_eq!(rect_points((1, 0), (1, 0)), [(1, 0)]);
}

#[test]
fn flood_fill_stays_inside_its_area() {
    let mut file = gfx::parse("mode 4\nsprite A 4x3\n.1..\n.1..\n.1..\n").unwrap();
    let sprite = &mut file.sprites[0];
    flood_fill(sprite, (3, 0), 2);
    assert_eq!(sprite.pixels, [0, 1, 2, 2, 0, 1, 2, 2, 0, 1, 2, 2]);
    flood_fill(sprite, (1, 1), 1);
    assert_eq!(sprite.pixels[1], 1);
}

#[test]
fn changing_mode_keeps_pixels_that_fit() {
    let file = gfx::parse("mode 16\nsprite A 6x1\n.1F2..\n").unwrap();
    let two = change_mode(&file, GfxMode::Two);
    assert_eq!(two.mode, GfxMode::Two);
    assert_eq!(two.sprites[0].width, 8);
    assert_eq!(two.sprites[0].pixels, [0, 1, 1, 1, 0, 0, 0, 0]);
    assert!(two.validate().is_ok());
    let four = gfx::parse("mode 4\npalette P 0 1 2 3\nsprite A 4x1\n.123\n").unwrap();
    let sixteen = change_mode(&four, GfxMode::Sixteen);
    assert!(sixteen.palette.is_none());
    let two = change_mode(&four, GfxMode::Two);
    assert_eq!(
        two.palette.as_ref().unwrap().colors,
        GfxMode::Two.default_palette()
    );
    assert_eq!(two.sprites[0].pixels, [0, 1, 1, 1, 0, 0, 0, 0]);
}

/// Draws one frame of `editor` for `text`.
fn frame(editor: &mut GfxEditor, text: &mut String) {
    let ctx = egui::Context::default();
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            editor.ui(ui, egui::Id::new("gfx"), text, &|| None);
        });
    });
}

fn one_sprite_text() -> String {
    let mut file = GfxFile::new(GfxMode::Four);
    file.sprites.push(GfxSprite::new("SHIP", 8, 4));
    file.to_text()
}

fn names(editor: &GfxEditor) -> Vec<String> {
    let file = editor.file.as_ref().unwrap();
    file.sprites.iter().map(|s| s.name.clone()).collect()
}

#[test]
fn adding_a_sprite_selects_it_and_draws() {
    let mut text = one_sprite_text();
    let mut editor = GfxEditor::default();
    frame(&mut editor, &mut text);
    editor.add_sprite();
    frame(&mut editor, &mut text);
    editor.add_sprite();
    frame(&mut editor, &mut text);
    assert_eq!(names(&editor), ["SHIP", "SPRITE1", "SPRITE2"]);
    assert_eq!(editor.sprite, 2);
}

#[test]
fn deleting_every_sprite_and_undoing_draws() {
    let mut text = one_sprite_text();
    let mut editor = GfxEditor::default();
    frame(&mut editor, &mut text);
    editor.add_sprite();
    editor.delete_sprite();
    editor.delete_sprite();
    editor.delete_sprite();
    frame(&mut editor, &mut text);
    assert!(names(&editor).is_empty());
    editor.undo_step();
    editor.undo_step();
    // The selection still points past the end until the next frame.
    editor.sprite = 5;
    frame(&mut editor, &mut text);
    assert_eq!(names(&editor), ["SHIP", "SPRITE1"]);
    assert_eq!(editor.sprite, 1);
}

/// A 4-colour sprite with distinct pixel values, `w` x `h`.
fn numbered(w: usize, h: usize) -> GfxSprite {
    let mut sprite = GfxSprite::new("N", w, h);
    for (i, value) in sprite.pixels.iter_mut().enumerate() {
        *value = (i % 3 + 1) as u8;
    }
    sprite
}

fn editor_with(sprite: GfxSprite) -> (GfxEditor, String) {
    let mut file = GfxFile::new(GfxMode::Four);
    file.sprites.push(sprite);
    let mut text = file.to_text();
    let mut editor = GfxEditor::default();
    frame(&mut editor, &mut text);
    (editor, text)
}

fn pixels(editor: &GfxEditor) -> GfxSprite {
    editor.current().unwrap().clone()
}

#[test]
fn area_helpers_clip_and_round_trip() {
    let sprite = numbered(8, 4);
    let area = Area::from_corners((3, 2), (1, 1));
    assert_eq!(
        area,
        Area {
            x: 1,
            y: 1,
            w: 3,
            h: 2
        }
    );
    let copy = copy_area(&sprite, area);
    assert_eq!(copy.get(0, 0), sprite.get(1, 1));

    let mut target = GfxSprite::new("T", 4, 4);
    stamp(&mut target, &copy, -1, 3);
    assert_eq!(target.pixels[12..], [copy.get(1, 0), copy.get(2, 0), 0, 0]);
    assert!(target.pixels[..12].iter().all(|&v| v == 0));

    assert_eq!(
        byte_aligned(
            Area {
                x: 5,
                y: 0,
                w: 2,
                h: 1
            },
            GfxMode::Four,
            8
        ),
        Area {
            x: 4,
            y: 0,
            w: 4,
            h: 1
        }
    );
    assert_eq!(
        pixels_from_rows(&pixel_rows(&copy), 3),
        Some(GfxSprite {
            name: "CLIP".into(),
            ..copy
        })
    );
    assert_eq!(
        pixels_from_rows("12\n3", 3),
        None,
        "rows of different lengths"
    );
    assert_eq!(pixels_from_rows("hello", 3), None);
    assert_eq!(pixels_from_rows("F.", 3).unwrap().pixels, [3, 0]);
}

#[test]
fn moving_a_selection_keeps_what_it_passes_over() {
    let original = numbered(8, 4);
    let (mut editor, mut text) = editor_with(original.clone());
    editor.select(Area {
        x: 0,
        y: 0,
        w: 2,
        h: 2,
    });
    editor.move_selection_to(3, 1);
    editor.move_selection_to(5, 2);
    frame(&mut editor, &mut text);

    let moved = pixels(&editor);
    // The source is cleared, the pixels sit at 5,2 (cut off at the bottom),
    // and 3,1, passed over, is as it was.
    assert_eq!((moved.get(0, 0), moved.get(1, 1)), (0, 0));
    assert_eq!(moved.get(5, 2), original.get(0, 0));
    assert_eq!(moved.get(6, 3), original.get(1, 1));
    assert_eq!(moved.get(3, 1), original.get(3, 1));

    editor.undo_step();
    frame(&mut editor, &mut text);
    assert_eq!(pixels(&editor).pixels, original.pixels, "one undo step");
}

#[test]
fn delete_paste_crop_and_new_sprite() {
    let original = numbered(8, 4);
    let (mut editor, mut text) = editor_with(original.clone());
    editor.select(Area {
        x: 1,
        y: 0,
        w: 2,
        h: 1,
    });
    editor.delete_selection();
    assert_eq!(
        pixels(&editor).pixels[..4],
        [original.pixels[0], 0, 0, original.pixels[3]]
    );

    // Pasted pixels land at the selection's corner, limited to the mode.
    editor.paste(pixels_from_rows("F3", 15).unwrap());
    frame(&mut editor, &mut text);
    assert_eq!(pixels(&editor).pixels[1..3], [3, 3]);

    editor.select(Area {
        x: 5,
        y: 1,
        w: 2,
        h: 2,
    });
    editor.sprite_from_selection();
    let made = pixels(&editor);
    assert_eq!(
        (made.name.as_str(), made.width, made.height),
        ("SPRITE1", 4, 2)
    );
    assert_eq!(made.get(0, 0), original.get(4, 1));

    editor.sprite = 0;
    editor.select(Area {
        x: 6,
        y: 3,
        w: 1,
        h: 1,
    });
    editor.crop_to_selection();
    let cropped = pixels(&editor);
    assert_eq!(
        (cropped.name.as_str(), cropped.width, cropped.height),
        ("N", 4, 1)
    );
    assert_eq!(cropped.get(0, 0), original.get(4, 3));
}

fn capture(mode: u8, palette: [u8; 4]) -> ScreenCapture {
    ScreenCapture {
        mode,
        palette,
        width_bytes: 2,
        lines: 2,
        bytes: vec![0x80, 0x00, 0x00, 0x11],
    }
}

#[test]
fn grab_adds_the_screen_in_its_mode_and_palette() {
    let empty = GfxFile::new(GfxMode::Two);
    let (file, index) = grab_screen(&empty, &capture(1, [0, 1, 2, 3])).unwrap();
    assert_eq!(file.mode, GfxMode::Four);
    assert_eq!(file.palette.as_ref().unwrap().colors, [0, 1, 2, 3]);
    let sprite = &file.sprites[index];
    assert_eq!(
        (sprite.name.as_str(), sprite.width, sprite.height),
        ("SCREEN", 8, 2)
    );
    assert_eq!(sprite.pixels[0], 1, "bit 7 is the left pixel's low bit");
    assert_eq!(sprite.pixels[12..], [0, 0, 0, 3]);

    let (again, index) = grab_screen(&file, &capture(1, [0, 1, 2, 3])).unwrap();
    assert_eq!(again.sprites[index].name, "SCREEN2");
    assert!(grab_screen(&file, &capture(0, [0; 4])).is_err());
}

#[test]
fn copy_then_paste_leaves_the_original() {
    let mut sprite = GfxSprite::new("N", 8, 6);
    sprite.set(4, 1, 1);
    sprite.set(6, 3, 2);
    let (mut editor, _) = editor_with(sprite.clone());
    editor.select(Area {
        x: 4,
        y: 1,
        w: 4,
        h: 4,
    });
    editor.copy_selection(&egui::Context::default());
    editor.deselect();
    editor.paste(editor.clipboard.clone().unwrap());
    // Passing over the originals (the pasted block is opaque) and on.
    for y in 0..=2 {
        editor.move_selection_to(y, y);
    }
    editor.move_selection_to(0, 2);
    let result = pixels(&editor);
    assert_eq!(
        (result.get(4, 1), result.get(6, 3)),
        (1, 2),
        "originals stay"
    );
    assert_eq!(
        (result.get(0, 2), result.get(2, 4)),
        (1, 2),
        "the copy moved"
    );
    assert_eq!(result.pixels.iter().filter(|&&v| v != 0).count(), 4);
}
