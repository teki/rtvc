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
