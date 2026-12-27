//! The TVC cassette interface: the motor bits of port `05H`, the output
//! flip-flop toggled by ports `50H`-`57H`, and the inserted tape, a
//! [`TapePlayer`] that advances while the motor runs.

use crate::tvc::CPU_CLOCK_HZ;
use crate::tzx::{Tape, TapePlayer};

pub(crate) struct TapeInterface {
    player: Option<TapePlayer>,
    cycles: u64,
    motor_on: bool,
    output_flip_flop: bool,
    /// Cycle times of output edges, for tests that watch the ROM write.
    recorded_edges: Option<Vec<u64>>,
    /// REC is down: the motor records instead of playing.
    record: bool,
    /// Output edges since the motor started, while recording.
    record_edges: Option<Vec<u64>>,
    /// The edges of each finished motor run, for the deck to write.
    recordings: Vec<Vec<u64>>,
}

impl TapeInterface {
    pub(crate) fn new() -> Self {
        Self {
            player: None,
            cycles: 0,
            motor_on: false,
            output_flip_flop: false,
            recorded_edges: None,
            record: false,
            record_edges: None,
            recordings: Vec::new(),
        }
    }

    /// A machine reset: the tape stays in, wound where it was.
    pub(crate) fn reset(&mut self) {
        self.finish_recording();
        self.cycles = 0;
        self.motor_on = false;
        self.output_flip_flop = false;
    }

    pub(crate) fn set_cycles(&mut self, cycles: u64) {
        self.cycles = cycles;
    }

    pub(crate) fn advance(&mut self, cycles: u64) {
        self.cycles += cycles;
        if self.motor_on
            && !self.record
            && let Some(player) = &mut self.player
        {
            let mut left = cycles;
            while left > 0 {
                let step = left.min(u32::MAX as u64);
                player.advance(step as u32);
                left -= step;
            }
        }
    }

    pub(crate) fn set_motor_from_port5(&mut self, val: u8) {
        let on = (val & 0xC0) != 0;
        if self.record && on && !self.motor_on {
            self.record_edges = Some(Vec::new());
        } else if !on {
            self.finish_recording();
        }
        self.motor_on = on;
    }

    pub(crate) fn toggle_output(&mut self) -> bool {
        self.output_flip_flop = !self.output_flip_flop;
        for edges in [&mut self.recorded_edges, &mut self.record_edges]
            .into_iter()
            .flatten()
        {
            edges.push(self.cycles);
        }
        self.output_flip_flop
    }

    /// Starts keeping the cycle time of every output edge.
    #[cfg(test)]
    pub(crate) fn start_recording(&mut self) {
        self.recorded_edges = Some(Vec::new());
    }

    /// Stops keeping edges and returns them.
    #[cfg(test)]
    pub(crate) fn take_recording(&mut self) -> Vec<u64> {
        self.recorded_edges.take().unwrap_or_default()
    }

    /// Presses or releases REC (with PLAY): while it is down the motor
    /// records the output instead of playing the tape. A run of the motor
    /// becomes one entry of [`TapeInterface::take_recordings`].
    pub(crate) fn set_record(&mut self, on: bool) {
        if !on {
            self.finish_recording();
        } else if !self.record && self.motor_on {
            self.record_edges = Some(Vec::new());
        }
        self.record = on;
    }

    pub(crate) fn is_recording(&self) -> bool {
        self.record
    }

    /// Whether a motor run is being recorded or waits to be taken.
    pub(crate) fn has_new_recording(&self) -> bool {
        !self.recordings.is_empty()
            || self
                .record_edges
                .as_ref()
                .is_some_and(|edges| !edges.is_empty())
    }

    fn finish_recording(&mut self) {
        if let Some(edges) = self.record_edges.take()
            && !edges.is_empty()
        {
            self.recordings.push(edges);
        }
    }

    /// The edges of each motor run recorded since the last call.
    pub(crate) fn take_recordings(&mut self) -> Vec<Vec<u64>> {
        std::mem::take(&mut self.recordings)
    }

    /// Inserts `tape` with PLAY pressed; the motor starts it.
    pub(crate) fn insert(&mut self, tape: Tape) {
        let mut player = TapePlayer::new(tape, CPU_CLOCK_HZ, false);
        player.play();
        self.player = Some(player);
    }

    pub(crate) fn eject(&mut self) {
        self.set_record(false);
        self.player = None;
    }

    pub(crate) fn player(&self) -> Option<&TapePlayer> {
        self.player.as_ref()
    }

    pub(crate) fn player_mut(&mut self) -> Option<&mut TapePlayer> {
        self.player.as_mut()
    }

    /// Presses STOP; the tape stays in.
    pub(crate) fn stop(&mut self) {
        if let Some(player) = &mut self.player {
            player.stop();
        }
    }

    /// Whether PLAY is down: a tape is in and not at its end.
    pub(crate) fn is_active(&self) -> bool {
        self.player.as_ref().is_some_and(TapePlayer::is_playing)
    }

    pub(crate) fn motor_on(&self) -> bool {
        self.motor_on
    }

    #[cfg(test)]
    pub(crate) fn cycles(&self) -> u64 {
        self.cycles
    }

    /// The bit the cassette input reads: the tape's level while it plays
    /// and the motor runs, else 0.
    pub(crate) fn input_bit(&mut self) -> u8 {
        (self.motor_on
            && !self.record
            && self.is_active()
            && self.player.as_ref().is_some_and(TapePlayer::level)) as u8
    }

    /// The signal for the tape LED: 1.0 high, 0.0 low, 0.5 when not playing.
    pub(crate) fn current_level(&self) -> f32 {
        match &self.player {
            Some(player) if player.is_playing() => {
                if player.level() {
                    1.0
                } else {
                    0.0
                }
            }
            _ => 0.5,
        }
    }

    pub(crate) fn progress_percent(&self) -> Option<u8> {
        self.player
            .as_ref()
            .filter(|player| player.is_playing())
            .map(TapePlayer::progress_percent)
    }

    /// The tape itself is not in a snapshot; the last field is the tape's
    /// position (the segment playing), kept for compatibility with older
    /// snapshots, which stored the cycles played there.
    pub(crate) fn write_snapshot(&self, w: &mut crate::snapshot::Writer) {
        w.u8(self.motor_on as u8);
        w.u8(self.output_flip_flop as u8);
        w.u64(self.cycles);
        w.u64(
            self.player
                .as_ref()
                .map_or(0, |player| player.position() as u64),
        );
    }

    /// Loading a snapshot takes the tape out, as before the TZX player.
    pub(crate) fn read_snapshot(
        &mut self,
        r: &mut crate::snapshot::Reader<'_>,
    ) -> crate::snapshot::Result<()> {
        self.player = None;
        self.record = false;
        self.record_edges = None;
        self.recordings.clear();
        self.motor_on = r.u8()? != 0;
        self.output_flip_flop = r.u8()? != 0;
        self.cycles = r.u64()?;
        let _position = r.u64()?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "tape_tests.rs"]
mod tests;
