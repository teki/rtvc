use super::{
    GameEntry, fixed_width_label, framebuffer_image, game_web_run_url, gamebase_media_path,
    normalize_game_name, take_view_shortcut,
};
use eframe::egui;
use eframe::egui::Color32;

#[test]
fn framebuffer_image_preserves_rgba_channel_order() {
    let image = framebuffer_image(&[0xFF332211, 0x80402010], [2, 1]);

    assert_eq!(
        image.pixels,
        vec![
            Color32::from_rgba_premultiplied(0x11, 0x22, 0x33, 0xFF),
            Color32::from_rgba_premultiplied(0x10, 0x20, 0x40, 0x80),
        ]
    );
}

#[test]
fn game_name_normalization_folds_case_and_hungarian_accents() {
    assert_eq!(
        normalize_game_name("ÁÉÍÓÖŐÚÜŰ áéíóöőúüű"),
        "aeiooouuu aeiooouuu"
    );
}

#[test]
fn game_filter_matches_normalized_name_only() {
    let game: GameEntry =
        serde_json::from_str(r#"{"Name":"Árvíztűrő tükörfúrógép","Genre":"Shooter"}"#).unwrap();

    assert!(game.matches(&normalize_game_name("ARVIZTURO")));
    assert!(game.matches(&normalize_game_name("tukorfurogep")));
    assert!(!game.matches(&normalize_game_name("shooter")));
}

#[test]
fn game_web_run_url_points_web_emulator_at_gamebase_archive() {
    assert_eq!(
        game_web_run_url("aknamezo.zip"),
        "https://teki.one/rtvc/?run=https://teki.one/tvc_games/Games/aknamezo.zip"
    );
    // Archive names are encoded once for the path and once more for the query.
    assert_eq!(
        game_web_run_url("a b&c.zip"),
        "https://teki.one/rtvc/?run=https://teki.one/tvc_games/Games/a%2520b%2526c.zip"
    );
}

#[test]
fn gamebase_media_goes_under_the_root_gamebase_folder() {
    let game: GameEntry = serde_json::from_str(
        r#"{"Name":"Laser Squad","Filename":"Laser Squad.zip","FileToRun":"disks/LASER.DSK"}"#,
    )
    .unwrap();
    let path = gamebase_media_path(&game);
    assert_eq!(path, "gamebase/Laser_Squad/LASER.DSK");
    assert_eq!(crate::files::normalize(&path).unwrap(), path);
}

fn key_event(key: egui::Key, physical: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: Some(physical),
        pressed: true,
        repeat: false,
        modifiers,
    }
}

#[test]
fn view_shortcuts_match_the_physical_number_key() {
    let ctrl = egui::Modifiers::CTRL;
    let ctrl_shift = egui::Modifiers::CTRL | egui::Modifiers::SHIFT;
    let ctrl_alt = egui::Modifiers::CTRL | egui::Modifiers::ALT;
    let cases = [
        (key_event(egui::Key::Num1, egui::Key::Num1, ctrl), Some(1)),
        (key_event(egui::Key::Num3, egui::Key::Num3, ctrl), Some(3)),
        // Ctrl+Shift+2 on the web: the logical key is `@` (or `"`).
        (
            key_event(egui::Key::Quote, egui::Key::Num2, ctrl_shift),
            Some(2),
        ),
        (key_event(egui::Key::Num4, egui::Key::Num4, ctrl_alt), None),
        (key_event(egui::Key::Num5, egui::Key::Num5, ctrl), None),
        (
            key_event(egui::Key::Num1, egui::Key::Num1, egui::Modifiers::NONE),
            None,
        ),
    ];
    for (event, want) in cases {
        let mut input = egui::InputState::default();
        input.events.push(event);
        assert_eq!(take_view_shortcut(&mut input), want);
        assert_eq!(input.events.is_empty(), want.is_some());
    }
}

#[test]
fn a_fixed_width_label_keeps_what_follows_in_place() {
    let next = |text: &str| {
        let mut x = 0.0;
        let _ = egui::Context::default().run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.horizontal(|ui| {
                    fixed_width_label(ui, text, "FPS: 000 (000 Hz, 00.0 ms)");
                    x = ui.button("next").rect.left();
                });
            });
        });
        x
    };
    let short = next("FPS: 0 (4 Hz, 0.9 ms)");
    for text in ["FPS: 50 (60 Hz, 2.1 ms)", "FPS: 444 (120 Hz, 18.8 ms)"] {
        assert!((next(text) - short).abs() < 1.0, "{text}");
    }
}
