use super::*;

const SONG: &str =
    "song S engine=tier0 speed=3\ninstrument a\nvol 15\nsection s\nC4 a\nE4\nG4\n.\nplay s\n";

fn pane_with_preview() -> (MusicPane, Box<Emu>) {
    let machine = default_machine();
    (MusicPane::default(), Box::new(Emu::new(machine)))
}

#[test]
fn plays_in_the_editor_without_touching_the_machine() {
    let (mut pane, mut emu) = pane_with_preview();
    let before = emu.save_snapshot();
    let status = pane.play(&mut emu, SONG, None, default_machine()).unwrap();
    assert!(status.contains("in the editor"), "{status}");
    assert!(pane.previewing());
    assert!(pane.take_restart_audio());
    assert_eq!(
        emu.save_snapshot(),
        before,
        "the Screen's machine is untouched"
    );
    let rate = emu.sound_sample_rate();
    let mut queue = VecDeque::new();
    pane.fill_audio(&mut queue, rate);
    assert!(queue.len() >= (f64::from(rate) * LEAD) as usize);
    // A square wave at full volume: the sound is not silent.
    let (low, high) = queue
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, h), &s| (l.min(s), h.max(s)));
    assert!(high - low > 0.1, "{low}..{high}");
    // Nothing queued: the mark is at the frames run (6 frames: row 2).
    assert_eq!(pane.position(0, rate), Some((0, 2)));
    pane.stop(&mut emu);
    assert!(!pane.previewing() && pane.take_restart_audio());
}

#[test]
fn auditions_stop_by_themselves() {
    let (mut pane, mut emu) = pane_with_preview();
    pane.audition(SONG, 0, 1, 0);
    assert!(pane.previewing());
    let rate = emu.sound_sample_rate();
    let mut queue = VecDeque::new();
    for _ in 0..20 {
        queue.clear();
        pane.fill_audio(&mut queue, rate);
    }
    assert!(!pane.previewing(), "stopped after the note");
    // While a song plays, auditions are ignored.
    pane.play(&mut emu, SONG, None, default_machine()).unwrap();
    pane.audition(SONG, 0, 1, 0);
    assert_eq!(pane.position(0, rate), Some((0, 0)));
}

#[test]
fn stop_leaves_the_mark_and_play_goes_on_from_it() {
    let (mut pane, mut emu) = pane_with_preview();
    let rate = emu.sound_sample_rate();
    pane.play(&mut emu, SONG, None, default_machine()).unwrap();
    let mut queue = VecDeque::new();
    // Play past two rows (3 ticks each), the output keeping up.
    for _ in 0..3 {
        pane.fill_audio(&mut queue, rate);
        queue.clear();
    }
    pane.fill_audio(&mut queue, rate);
    let heard = pane.position(queue.len(), rate).unwrap();
    assert_ne!(heard, (0, 0));
    pane.stop(&mut emu);
    assert_eq!(pane.cue, Some(heard));
    // Play goes on from there.
    let status = pane.play(&mut emu, SONG, None, default_machine()).unwrap();
    assert!(status.contains("in the editor"));
    assert_eq!(pane.position(0, rate), Some(heard));
    // Moving the mark while playing asks to play again from there.
    assert!(pane.seek(0, 3));
    assert_eq!(pane.cue, Some((0, 3)));
    pane.play(&mut emu, SONG, None, default_machine()).unwrap();
    assert_eq!(pane.position(0, rate), Some((0, 3)));
    // In the machine, Play starts at the top as before.
    pane.stop(&mut emu);
    pane.in_machine = true;
    assert!(!pane.seek(0, 1), "nothing plays in the editor");
}

#[test]
fn play_once_stops_at_the_end() {
    let (mut pane, mut emu) = pane_with_preview();
    pane.mode = LoopMode::Once;
    let rate = emu.sound_sample_rate();
    // 4 rows of 3 ticks: 12 frames.
    pane.play(&mut emu, SONG, None, default_machine()).unwrap();
    let mut queue = VecDeque::new();
    for _ in 0..10 {
        pane.fill_audio(&mut queue, rate);
        queue.clear();
    }
    assert!(!pane.previewing(), "stopped after the last row");
    assert!(pane.take_ended() && !pane.take_ended());
    assert_eq!(pane.cue, None, "the next Play starts at the top");
}

#[test]
fn edits_are_patched_in_or_restart_at_the_row_heard() {
    let (mut pane, mut emu) = pane_with_preview();
    let rate = emu.sound_sample_rate();
    pane.play(&mut emu, SONG, None, default_machine()).unwrap();
    let mut queue = VecDeque::new();
    let mut run = |pane: &mut MusicPane, frames: usize| {
        for _ in 0..frames {
            queue.clear();
            pane.fill_audio(&mut queue, rate);
        }
    };
    run(&mut pane, 2);
    let frames = pane.playing.as_ref().unwrap().frames;
    // Another pitch: written into the running program, play goes on.
    let higher = SONG.replace("E4", "F4");
    pane.update(&higher);
    let playing = pane.playing.as_ref().unwrap();
    assert_eq!(playing.frames, frames, "not restarted");
    assert!(!pane.restart);
    let (at, bytes) = &playing.program.image;
    let ram = pane
        .preview
        .as_mut()
        .unwrap()
        .emu
        .read_mapped_memory(*at, bytes.len());
    let differ = ram.iter().zip(bytes).filter(|(a, b)| a != b).count();
    let old = music_play::build(&music::parse(SONG).unwrap(), PlayOptions::default()).unwrap();
    let patched = old
        .image
        .1
        .iter()
        .zip(bytes)
        .filter(|(a, b)| a != b)
        .count();
    assert!(patched > 0);
    assert!(
        differ < 64,
        "only the program's variables changed while running: {differ}"
    );
    // A longer section changes the timing: play starts again from the row
    // heard when the next row starts.
    pane.update(&higher.replace("play s", "G4\nplay s"));
    assert!(pane.restart);
    let before = pane.heard;
    for _ in 0..10 {
        if !pane.restart {
            break;
        }
        run(&mut pane, 1);
    }
    assert!(!pane.restart);
    let playing = pane.playing.as_ref().unwrap();
    assert_eq!(playing.frames, 0, "restarted");
    let (_, options) = playing.preview.as_ref().unwrap();
    assert_ne!(options.from_row, before, "from the next row");
    let (_, options) = playing.preview.as_ref().unwrap();
    assert!(options.from_row.is_some());
    // Text that does not read is skipped; the song plays on.
    pane.update("song");
    assert!(pane.previewing() && !pane.restart);
}

#[test]
fn stop_and_restart_keep_the_place_in_the_play_order() {
    // a: 2 rows, b: 1 row, 3 ticks a row; play a b a b.
    let text = "song S engine=tier0 speed=3\ninstrument i\nvol 15\nsection a\nC4 i\nD4\nsection b\nE4\nplay a b a b\n";
    let (mut pane, mut emu) = pane_with_preview();
    let rate = emu.sound_sample_rate();
    pane.play(&mut emu, text, None, default_machine()).unwrap();
    let mut queue = VecDeque::new();
    // Until the second a (frames 9-14).
    for _ in 0..10 {
        if pane.heard_order == Some(2) {
            break;
        }
        queue.clear();
        pane.fill_audio(&mut queue, rate);
    }
    assert_eq!(pane.heard_order, Some(2));
    let heard = pane.heard.unwrap();
    assert_eq!(heard.0, 0);
    // A restart after an edit keeps the place.
    pane.update(&text.replace("play a b a b", "G4\nplay a b a b"));
    pane.live_restart();
    let (_, options) = pane.playing.as_ref().unwrap().preview.as_ref().unwrap();
    assert_eq!(options.from_order, Some(2));
    // So do Stop and Play.
    pane.stop(&mut emu);
    assert_eq!(pane.cue_order.map(|(_, order)| order), Some(2));
    pane.play(&mut emu, text, None, default_machine()).unwrap();
    let (_, options) = pane.playing.as_ref().unwrap().preview.as_ref().unwrap();
    assert_eq!(options.from_order, Some(2));
}
