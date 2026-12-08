const CPU_CLOCK_HZ: u64 = 3_125_000;
pub const AUDIO_SAMPLE_RATE: u32 = 44_100;
const MAX_BUFFERED_SAMPLES: usize = AUDIO_SAMPLE_RATE as usize;
const AUDIO_OUTPUT_LEVEL: f32 = 0.25;
const AUDIO_HIGHPASS_CUTOFF_HZ: f32 = 20.0;
const SOUND_COUNTER_OUTPUT: u8 = 0x08;
/// Conductance of each amplitude bit's ladder resistor in 1/MOhm, LSB first:
/// 82k, 39k, 20k and 10k from the CD4001 outputs into the 12k load. Every
/// resistor always sees either 0 V or +5 V, so the node voltage is the sum of
/// the high bits' conductances over a fixed total: linear in these weights,
/// which are only nearly binary.
const DAC_CONDUCTANCE: [f32; 4] = [1000.0 / 82.0, 1000.0 / 39.0, 1000.0 / 20.0, 1000.0 / 10.0];

/// Renders tones through the sound circuit as the ROM's `TONE_SET` sets
/// them: each entry is a BASIC `PITCH` (`None` stops the oscillator), a
/// volume 0-15 and a length in CPU clocks. Returns the output samples at
/// [`AUDIO_SAMPLE_RATE`].
pub fn render_tones(tones: &[(Option<u16>, u8, u64)]) -> Vec<f32> {
    let mut timer = SoundTimer::new();
    let mut out = Vec::new();
    for &(pitch, volume, cycles) in tones {
        let divisor = pitch.unwrap_or(0x0FFF) & 0x0FFF;
        let gate = if pitch.is_some() { 0x10 } else { 0 };
        timer.write_amplitude((volume & 0x0F) << 2);
        timer.write_control(gate | (divisor >> 8) as u8);
        timer.write_low(divisor as u8);
        // In slices, since the timer keeps at most one second of samples.
        let mut left = cycles;
        while left > 0 {
            let slice = left.min(CPU_CLOCK_HZ / 10);
            timer.advance(slice);
            out.extend(timer.take_samples());
            left -= slice;
        }
    }
    out
}

pub(crate) struct SoundTimer {
    pub(crate) freq_low: u8,
    pub(crate) ctrl: u8,
    amplitude: u8,
    programmable_period_cycles: Option<u64>,
    programmable_counter: u64,
    running: bool,
    sound_counter: u8,
    sample_accum: u64,
    /// The output level integrated over the sample in progress, in
    /// level x (CPU cycles x sample rate).
    sample_area: f64,
    filter_prev_input: f32,
    filter_prev_output: f32,
    samples: Vec<f32>,
}

impl SoundTimer {
    pub(crate) fn new() -> Self {
        Self {
            freq_low: 0,
            ctrl: 0,
            amplitude: 0,
            programmable_period_cycles: Some(0x1000),
            programmable_counter: 0,
            running: false,
            sound_counter: 0,
            sample_accum: 0,
            sample_area: 0.0,
            filter_prev_input: 0.0,
            filter_prev_output: 0.0,
            samples: Vec::new(),
        }
    }

    pub(crate) fn reset(&mut self) {
        self.freq_low = 0;
        self.ctrl = 0;
        self.amplitude = 0;
        self.programmable_period_cycles = Some(0x1000);
        self.programmable_counter = 0;
        self.running = false;
        self.sound_counter = 0;
        self.sample_accum = 0;
        self.sample_area = 0.0;
        self.filter_prev_input = 0.0;
        self.filter_prev_output = 0.0;
        self.samples.clear();
    }

    pub(crate) fn write_low(&mut self, val: u8) {
        self.freq_low = val;
        self.update_period_cycles();
    }

    pub(crate) fn write_control(&mut self, val: u8) {
        self.ctrl = val;
        self.update_period_cycles();
    }

    pub(crate) fn write_amplitude(&mut self, val: u8) {
        self.amplitude = (val >> 2) & 0x0F;
    }

    pub(crate) fn amplitude(&self) -> u8 {
        self.amplitude
    }

    pub(crate) fn divisor(&self) -> u16 {
        ((self.ctrl as u16 & 0x0F) << 8) | self.freq_low as u16
    }

    fn update_period_cycles(&mut self) {
        let divisor = self.divisor();
        self.programmable_period_cycles = if divisor == 0x0FFF {
            None
        } else {
            Some(0x1000u64 - divisor as u64)
        };
        match self.programmable_period_cycles {
            Some(period) if !self.running => {
                self.programmable_counter = period;
                self.running = true;
            }
            Some(period) if self.running && self.programmable_counter > period => {
                self.programmable_counter = period;
            }
            Some(period) if self.running && self.programmable_counter == 0 => {
                self.programmable_counter = period;
            }
            None => {
                self.running = false;
                self.programmable_counter = 0;
                self.sound_counter = 0;
            }
            _ => {}
        }
    }

    pub(crate) fn interrupt_enabled(&self) -> bool {
        (self.ctrl & 0x20) != 0
    }

    fn oscillator_enabled(&self) -> bool {
        (self.ctrl & 0x10) != 0
    }

    pub(crate) fn audible_oscillator_enabled(&self) -> bool {
        self.oscillator_enabled() && self.programmable_period_cycles.is_some()
    }

    pub(crate) fn frequency_hz(&self) -> Option<f64> {
        let divisor = self.divisor();
        if divisor == 0x0FFF {
            None
        } else {
            Some(CPU_CLOCK_HZ as f64 / 16.0 / (0x1000u64 - divisor as u64) as f64)
        }
    }

    pub(crate) fn sample_rate(&self) -> u32 {
        AUDIO_SAMPLE_RATE
    }

    pub(crate) fn take_samples(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.samples)
    }

    #[cfg(test)]
    pub(crate) fn counter(&self) -> u64 {
        self.programmable_counter
    }

    #[cfg(test)]
    pub(crate) fn running(&self) -> bool {
        self.running
    }

    #[cfg(test)]
    pub(crate) fn filter_state_bits(&self) -> (u32, u32) {
        (
            self.filter_prev_input.to_bits(),
            self.filter_prev_output.to_bits(),
        )
    }

    pub(crate) fn restart(&mut self) {
        self.programmable_counter = self.programmable_period_cycles.unwrap_or(0);
        self.running = self.programmable_counter != 0;
        self.sound_counter = 0;
    }

    pub(crate) fn advance(&mut self, cycles: u64) -> bool {
        let mut remaining = cycles;
        let mut fired = false;
        while remaining > 0 {
            let step = if self.running {
                remaining.min(self.programmable_counter.max(1))
            } else {
                remaining
            };

            self.render_audio(step);
            remaining -= step;

            if self.running {
                self.programmable_counter = self.programmable_counter.saturating_sub(step);
                if self.programmable_counter == 0 {
                    fired |= self.advance_sound_counter();
                    if let Some(period) = self.programmable_period_cycles {
                        self.programmable_counter = period;
                    } else {
                        self.running = false;
                    }
                }
            }
        }
        fired
    }

    fn advance_sound_counter(&mut self) -> bool {
        let old_counter = self.sound_counter;
        self.sound_counter = self.sound_counter.wrapping_add(1) & 0x0F;
        old_counter == 0x0F && self.sound_counter == 0 && self.interrupt_enabled()
    }

    /// Emits the samples due in the next `cycles`. The output level cannot
    /// change within a call; each sample is the mean level over its own
    /// period, so edges between sample points (fast 1-bit and DAC players)
    /// shape the output instead of aliasing. This runs after every
    /// instruction.
    fn render_audio(&mut self, cycles: u64) {
        let level = self.raw_sample() as f64;
        let mut units = cycles * AUDIO_SAMPLE_RATE as u64;
        while units > 0 {
            let room = CPU_CLOCK_HZ - self.sample_accum;
            if units < room {
                self.sample_area += level * units as f64;
                self.sample_accum += units;
                return;
            }
            self.sample_area += level * room as f64;
            units -= room;
            let mean = (self.sample_area / CPU_CLOCK_HZ as f64) as f32;
            self.sample_area = 0.0;
            self.sample_accum = 0;
            self.push_sample(mean);
        }
    }

    fn push_sample(&mut self, raw: f32) {
        if self.samples.len() >= MAX_BUFFERED_SAMPLES {
            let overflow = self.samples.len() + 1 - MAX_BUFFERED_SAMPLES;
            self.samples.drain(..overflow);
        }
        let sample = self.filter_sample(raw);
        self.samples.push(sample);
    }

    /// The `SOUND` level for an amplitude value, 0.0 to 1.0.
    fn dac_level(amplitude: u8) -> f32 {
        let total: f32 = DAC_CONDUCTANCE.iter().sum();
        let on: f32 = (0..4)
            .filter(|bit| amplitude & (1 << bit) != 0)
            .map(|bit| DAC_CONDUCTANCE[bit])
            .sum();
        on / total
    }

    fn raw_sample(&self) -> f32 {
        let level = Self::dac_level(self.amplitude) * AUDIO_OUTPUT_LEVEL;
        if self.oscillator_enabled() {
            if !self.running {
                return 0.0;
            }
            if self.programmable_period_cycles.is_some() {
                if (self.sound_counter & SOUND_COUNTER_OUTPUT) != 0 {
                    level
                } else {
                    0.0
                }
            } else {
                0.0
            }
        } else {
            level
        }
    }

    fn filter_sample(&mut self, input: f32) -> f32 {
        let dt = 1.0 / AUDIO_SAMPLE_RATE as f32;
        let rc = 1.0 / (2.0 * std::f32::consts::PI * AUDIO_HIGHPASS_CUTOFF_HZ);
        let alpha = rc / (rc + dt);
        let output = alpha * (self.filter_prev_output + input - self.filter_prev_input);
        self.filter_prev_input = input;
        self.filter_prev_output = output;
        output
    }

    pub(crate) fn write_snapshot(&self, w: &mut crate::snapshot::Writer) {
        w.u8(self.freq_low);
        w.u8(self.ctrl);
        w.u64(self.programmable_counter);
        w.u8(self.running as u8);
        w.u8(self.amplitude);
        w.u64(self.sound_counter as u64);
        w.u64(self.sample_accum);
        w.u32(self.filter_prev_input.to_bits());
        w.u32(self.filter_prev_output.to_bits());
        w.u64(self.sample_area.to_bits());
    }

    pub(crate) fn read_snapshot(
        &mut self,
        r: &mut crate::snapshot::Reader<'_>,
    ) -> crate::snapshot::Result<()> {
        self.freq_low = r.u8()?;
        self.ctrl = r.u8()?;
        self.update_period_cycles();
        self.programmable_counter = r.u64()?;
        self.running = r.u8()? != 0;
        self.amplitude = if r.remaining() > 0 { r.u8()? & 0x0F } else { 0 };
        self.sound_counter = if r.remaining() > 0 {
            (r.u64()? & 0x0F) as u8
        } else {
            0
        };
        self.sample_accum = if r.remaining() > 0 {
            r.u64()? % CPU_CLOCK_HZ
        } else {
            0
        };
        self.filter_prev_input = if r.remaining() > 0 {
            f32::from_bits(r.u32()?)
        } else {
            0.0
        };
        self.filter_prev_output = if r.remaining() > 0 {
            f32::from_bits(r.u32()?)
        } else {
            0.0
        };
        self.sample_area = if r.remaining() > 0 {
            f64::from_bits(r.u64()?)
        } else {
            0.0
        };
        self.samples.clear();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dac_levels_follow_the_resistor_ladder() {
        assert_eq!(SoundTimer::dac_level(0), 0.0);
        assert_eq!(SoundTimer::dac_level(15), 1.0);
        // 82k/39k/20k/10k are only nearly binary: 7 sits above 7/15 and
        // 8 below 8/15.
        assert!(SoundTimer::dac_level(7) > 7.0 / 15.0);
        assert!(SoundTimer::dac_level(8) < 8.0 / 15.0);
        for v in 1..16 {
            assert!(SoundTimer::dac_level(v) > SoundTimer::dac_level(v - 1));
        }
    }

    #[test]
    fn a_pulse_shorter_than_a_sample_is_averaged_not_dropped() {
        let mut timer = SoundTimer::new();
        // Direct DAC mode: the amplitude register alone sets the level.
        timer.write_control(0x0F);
        timer.write_low(0xFF);
        let per_sample = CPU_CLOCK_HZ / AUDIO_SAMPLE_RATE as u64; // 70 cycles
        timer.advance(per_sample * 10);
        timer.write_amplitude(15 << 2);
        timer.advance(per_sample / 2);
        timer.write_amplitude(0);
        timer.advance(per_sample * 10);
        let raw: Vec<f32> = timer.take_samples();
        // The pulse covers half a sample period, perhaps split over two
        // samples; their sum keeps its area (the high-pass barely acts).
        let area: f32 = raw.iter().filter(|s| **s > 0.001).sum();
        let expected = AUDIO_OUTPUT_LEVEL * (per_sample / 2) as f32 * AUDIO_SAMPLE_RATE as f32
            / CPU_CLOCK_HZ as f32;
        assert!(
            (area - expected).abs() < 0.005,
            "area {area}, expected {expected}"
        );
    }

    #[test]
    fn snapshot_keeps_the_partial_sample() {
        let mut timer = SoundTimer::new();
        timer.write_control(0x0F);
        timer.write_low(0xFF);
        timer.write_amplitude(15 << 2);
        timer.advance(1234);
        let mut w = crate::snapshot::Writer::new();
        timer.write_snapshot(&mut w);
        let bytes = w.into_inner();
        let mut restored = SoundTimer::new();
        let mut r = crate::snapshot::Reader::new(&bytes);
        restored.read_snapshot(&mut r).unwrap();
        assert_eq!(restored.sample_area.to_bits(), timer.sample_area.to_bits());
        assert_eq!(restored.sample_accum, timer.sample_accum);
    }
}
