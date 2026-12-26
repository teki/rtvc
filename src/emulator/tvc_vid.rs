//! TVC video pipeline.
//!
//! The interleaved renderer deliberately has three hardware boundaries:
//! [`Crtc`] emits timing/address signals, [`TvcVideoGenerator`] resolves
//! those signals and current TVC state into final IGRB video, and
//! [`TelevisionReceiver`] sees only that final video and its external sync.

#![allow(dead_code)]

use crate::crtc::{Crtc, CrtcTick, CrtcVariant};

const CPU_CLOCKS_PER_CHARACTER: u32 = 2;
const FRAMEBUFFER_WIDTH: usize = 608;
const FRAMEBUFFER_HEIGHT: usize = 288;
const FRAMEBUFFER_CHARACTER_CLOCKS: usize = FRAMEBUFFER_WIDTH / 8;

const SIGNAL_RING_SIZE: usize = 1 << 20;
const SIGNAL_RING_MASK: usize = SIGNAL_RING_SIZE - 1;
const MAX_LINE_CHARACTER_CLOCKS: usize = 256;

// Connected PAL-TV policy. These are receiver acceptance/aperture values, not
// CRTC limits. At 1.5625 MHz, 100 character clocks are a 64 us PAL line.
const MIN_H_PERIOD: usize = 90;
const MAX_H_PERIOD: usize = 110;
const H_LOCK_PERIODS: u8 = 3;
const H_MISSING_TIMEOUT: usize = MAX_H_PERIOD * 2;
const H_APERTURE_AFTER_SYNC: usize = 19;
const V_APERTURE_AFTER_SYNC: usize = 22;
// Capture starts 22 lines after VS and fills 288 lines, so a locked vertical
// period must leave room for the full aperture before the next VS.
const MIN_V_PERIOD: usize = V_APERTURE_AFTER_SYNC + FRAMEBUFFER_HEIGHT;
const MAX_V_PERIOD: usize = 340;
const VSYNC_HISTORY: usize = 16;

// The TVC's SN74LS123 circuits reshape raw CRTC sync. Their edge behavior is
// important here; exact board-variant RC widths remain an explicit
// approximation until measured component values are available.
const EXTERNAL_HSYNC_CHARACTER_CLOCKS: u8 = 8;
const EXTERNAL_VSYNC_LINES: u8 = 4;

const fn port_color_to_igrb(value: u8) -> u8 {
    ((value & 0x40) >> 3) | ((value & 0x10) >> 2) | ((value & 0x04) >> 1) | (value & 0x01)
}

const fn igrb_to_rgba(value: u8) -> u32 {
    let intensity = if value & 8 != 0 { 0xff } else { 0x7f };
    let green = if value & 4 != 0 { intensity } else { 0 };
    let red = if value & 2 != 0 { intensity } else { 0 };
    let blue = if value & 1 != 0 { intensity } else { 0 };
    0xff00_0000 | (blue << 16) | (green << 8) | red
}

const IGRB_TO_RGBA: [u32; 16] = {
    let mut colors = [0; 16];
    let mut index = 0;
    while index < 16 {
        colors[index] = igrb_to_rgba(index as u8);
        index += 1;
    }
    colors
};

fn gen_address(ma: u16, raster: u8) -> u16 {
    let ma = ma & 0x0fff;
    ((raster as u16 & 3) << 6) | (ma & 0x003f) | ((ma & 0x3fc0) << 2)
}

#[derive(Clone, Copy)]
struct Color {
    port_value: u8,
    igrb: u8,
}

impl Color {
    const fn new() -> Self {
        Self {
            port_value: 0,
            igrb: 0,
        }
    }

    fn set(&mut self, value: u8) {
        self.port_value = value;
        self.igrb = port_color_to_igrb(value);
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct VideoSignal {
    /// Eight final four-bit IGRB pixels, leftmost pixel in the low nibble.
    pixels: u32,
    hsync: bool,
    vsync: bool,
    blanked: bool,
}

impl VideoSignal {
    fn pixel(self, index: usize) -> u8 {
        ((self.pixels >> (index * 4)) & 0x0f) as u8
    }
}

struct TvcVideoGenerator {
    mode: u8,
    palette: [Color; 4],
    border_port_value: u8,
    border_igrb: u8,
    previous_raw_hsync: bool,
    previous_raw_vsync: bool,
    external_hsync_remaining: u8,
    external_vsync_remaining: u8,
    vertical_blanked: bool,
    ma9_seen_since_vsync: bool,
}

impl TvcVideoGenerator {
    fn new() -> Self {
        Self {
            mode: 0,
            palette: [Color::new(); 4],
            border_port_value: 0,
            border_igrb: 0,
            previous_raw_hsync: false,
            previous_raw_vsync: false,
            external_hsync_remaining: 0,
            external_vsync_remaining: 0,
            vertical_blanked: false,
            ma9_seen_since_vsync: true,
        }
    }

    fn reset_transient(&mut self) {
        self.previous_raw_hsync = false;
        self.previous_raw_vsync = false;
        self.external_hsync_remaining = 0;
        self.external_vsync_remaining = 0;
        self.vertical_blanked = false;
        self.ma9_seen_since_vsync = true;
    }

    fn emit(&mut self, tick: CrtcTick, vram: &[u8]) -> VideoSignal {
        if tick.raw_hsync && !self.previous_raw_hsync {
            self.external_hsync_remaining = EXTERNAL_HSYNC_CHARACTER_CLOCKS;
        }
        if tick.raw_vsync && !self.previous_raw_vsync {
            self.external_vsync_remaining = EXTERNAL_VSYNC_LINES;
            // If a whole VS interval passed without MA9 (e.g. BORDERLINES),
            // waiting for it would black out every subsequent frame. In that
            // case approximate retrace with raw VS alone.
            self.vertical_blanked = self.ma9_seen_since_vsync;
            self.ma9_seen_since_vsync = false;
        }
        // The TVC blanking latch is set by VS and released by CRTC MA9.
        if tick.ma & 0x0200 != 0 {
            self.ma9_seen_since_vsync = true;
            self.vertical_blanked = false;
        }

        let hsync = self.external_hsync_remaining != 0;
        let vsync = self.external_vsync_remaining != 0;
        let blanked =
            hsync || self.vertical_blanked || (tick.raw_vsync && !self.ma9_seen_since_vsync);
        let pixels = if blanked {
            0
        } else if tick.display_enable {
            let address = gen_address(tick.ma, tick.ra) as usize;
            self.paper_pixels(vram.get(address).copied().unwrap_or(0))
        } else {
            repeat_igrb(self.border_igrb)
        };

        if self.external_hsync_remaining != 0 {
            self.external_hsync_remaining -= 1;
        }
        if tick.line_start && self.external_vsync_remaining != 0 {
            self.external_vsync_remaining -= 1;
        }
        self.previous_raw_hsync = tick.raw_hsync;
        self.previous_raw_vsync = tick.raw_vsync;
        VideoSignal {
            pixels,
            hsync,
            vsync,
            blanked,
        }
    }

    fn paper_pixels(&self, byte: u8) -> u32 {
        match self.mode {
            0 => {
                let mut packed = 0;
                for pixel in 0..8 {
                    let index = ((byte >> (7 - pixel)) & 1) as usize;
                    packed |= (self.palette[index].igrb as u32) << (pixel * 4);
                }
                packed
            }
            1 => {
                let mut packed = 0;
                for source_pixel in 0..4 {
                    let index = (((byte >> (3 - source_pixel)) & 1) << 1)
                        | ((byte >> (7 - source_pixel)) & 1);
                    let color = self.palette[index as usize].igrb as u32;
                    packed |= color << (source_pixel * 8);
                    packed |= color << (source_pixel * 8 + 4);
                }
                packed
            }
            _ => {
                let left = port_color_to_igrb(byte >> 1) as u32;
                let right = port_color_to_igrb(byte) as u32;
                repeat_igrb(left as u8) & 0x0000_ffff | (repeat_igrb(right as u8) & 0xffff_0000)
            }
        }
    }
}

const fn repeat_igrb(color: u8) -> u32 {
    (color as u32) * 0x1111_1111
}

struct SignalRing {
    samples: Vec<VideoSignal>,
    head: usize,
    tail: usize,
    dropped: bool,
}

impl SignalRing {
    fn new() -> Self {
        Self {
            samples: vec![VideoSignal::default(); SIGNAL_RING_SIZE],
            head: 0,
            tail: 0,
            dropped: false,
        }
    }

    fn clear(&mut self) {
        self.head = 0;
        self.tail = 0;
        self.dropped = false;
    }

    fn push(&mut self, signal: VideoSignal) {
        let next = (self.head + 1) & SIGNAL_RING_MASK;
        if next == self.tail {
            self.tail = (self.tail + 1) & SIGNAL_RING_MASK;
            self.dropped = true;
        }
        self.samples[self.head] = signal;
        self.head = next;
    }

    fn pop(&mut self) -> Option<VideoSignal> {
        if self.head == self.tail {
            None
        } else {
            let signal = self.samples[self.tail];
            self.tail = (self.tail + 1) & SIGNAL_RING_MASK;
            Some(signal)
        }
    }

    fn take_dropped(&mut self) -> bool {
        std::mem::take(&mut self.dropped)
    }
}

struct TelevisionReceiver {
    previous_hsync: bool,
    previous_vsync: bool,
    clocks_since_hsync: usize,
    lines_since_vsync: usize,
    measured_h_period: Option<usize>,
    measured_v_period: Option<usize>,
    // Raw periods last observed, plausible or not (debugger only).
    last_h_period: usize,
    last_v_period: usize,
    // Lines between raw VSYNC edges, ignored ones included (debugger only).
    lines_since_raw_vsync: usize,
    vsync_intervals: [u16; VSYNC_HISTORY],
    vsync_interval_count: usize,
    // Lines since the last raw VSYNC edge when the last timeout fired.
    timeout_raw_lines: usize,
    stats: VideoStats,
    stable_h_periods: u8,
    horizontal_locked: bool,
    vertical_origin_seen: bool,
    vertical_locked: bool,
    // The vertical oscillator retraced on its own after VSYNC went missing.
    free_running: bool,
    line: [VideoSignal; MAX_LINE_CHARACTER_CLOCKS],
    line_len: usize,
    output_y: usize,
}

impl TelevisionReceiver {
    fn new() -> Self {
        Self {
            previous_hsync: false,
            previous_vsync: false,
            clocks_since_hsync: 0,
            lines_since_vsync: 0,
            measured_h_period: None,
            measured_v_period: None,
            last_h_period: 0,
            last_v_period: 0,
            lines_since_raw_vsync: 0,
            vsync_intervals: [0; VSYNC_HISTORY],
            vsync_interval_count: 0,
            timeout_raw_lines: 0,
            stats: VideoStats::default(),
            stable_h_periods: 0,
            horizontal_locked: false,
            vertical_origin_seen: false,
            vertical_locked: false,
            free_running: false,
            line: [VideoSignal::default(); MAX_LINE_CHARACTER_CLOCKS],
            line_len: 0,
            output_y: 0,
        }
    }

    fn lose_vertical_lock(&mut self) {
        if self.vertical_locked {
            self.stats.v_lock_losses += 1;
        }
        self.measured_v_period = None;
        self.vertical_origin_seen = false;
        self.vertical_locked = false;
        self.free_running = false;
        self.output_y = 0;
    }

    fn lose_lock(&mut self) {
        if self.horizontal_locked {
            self.stats.h_lock_losses += 1;
        }
        self.previous_hsync = false;
        self.previous_vsync = false;
        self.clocks_since_hsync = 0;
        self.lines_since_vsync = 0;
        self.measured_h_period = None;
        self.stable_h_periods = 0;
        self.horizontal_locked = false;
        self.line_len = 0;
        self.lose_vertical_lock();
    }

    fn consume(&mut self, signal: VideoSignal, framebuffer: &mut [u32], width: usize) -> bool {
        let hsync_edge = signal.hsync && !self.previous_hsync;
        let vsync_edge = signal.vsync && !self.previous_vsync;
        let mut frame_complete = false;

        if hsync_edge {
            let period = self.clocks_since_hsync;
            self.observe_horizontal_period(period);
            if self.horizontal_locked && self.vertical_locked {
                frame_complete = self.copy_completed_line(framebuffer, width);
            }
            self.line_len = 0;
            self.clocks_since_hsync = 0;
            if self.horizontal_locked {
                self.lines_since_vsync += 1;
                self.lines_since_raw_vsync += 1;
                if self.lines_since_vsync > MAX_V_PERIOD {
                    if self.vertical_locked {
                        // No VSYNC in time: a TV's vertical oscillator
                        // free-runs and retraces by itself, so the picture
                        // rolls instead of disappearing.
                        self.stats.vsync_timeouts += 1;
                        self.timeout_raw_lines = self.lines_since_raw_vsync;
                        self.free_running = true;
                        self.lines_since_vsync = 0;
                        self.output_y = 0;
                    } else {
                        self.lose_vertical_lock();
                    }
                }
            }
        }

        if vsync_edge {
            self.record_vsync_interval();
            self.observe_vertical_period();
        }

        if self.line_len < MAX_LINE_CHARACTER_CLOCKS {
            self.line[self.line_len] = signal;
            self.line_len += 1;
        }
        self.clocks_since_hsync += 1;
        if self.clocks_since_hsync > H_MISSING_TIMEOUT {
            self.lose_lock();
        }
        self.previous_hsync = signal.hsync;
        self.previous_vsync = signal.vsync;
        frame_complete
    }

    fn observe_horizontal_period(&mut self, period: usize) {
        self.last_h_period = period;
        if !(MIN_H_PERIOD..=MAX_H_PERIOD).contains(&period) {
            if self.horizontal_locked {
                self.stats.h_lock_losses += 1;
            }
            self.measured_h_period = None;
            self.stable_h_periods = 0;
            self.horizontal_locked = false;
            self.lose_vertical_lock();
            return;
        }
        let stable = self
            .measured_h_period
            .is_some_and(|old| old.abs_diff(period) <= 1);
        if stable {
            self.stable_h_periods = self.stable_h_periods.saturating_add(1);
        } else {
            if self.horizontal_locked {
                self.stats.h_lock_losses += 1;
            }
            self.stable_h_periods = 1;
            self.lose_vertical_lock();
        }
        self.measured_h_period = Some(period);
        self.horizontal_locked = self.stable_h_periods >= H_LOCK_PERIODS;
    }

    fn record_vsync_interval(&mut self) {
        let slot = self.vsync_interval_count % VSYNC_HISTORY;
        self.vsync_intervals[slot] = self.lines_since_raw_vsync.min(u16::MAX as usize) as u16;
        self.vsync_interval_count += 1;
        self.lines_since_raw_vsync = 0;
    }

    /// Recent raw VSYNC intervals in lines, oldest first.
    fn vsync_history(&self) -> Vec<u16> {
        let len = self.vsync_interval_count.min(VSYNC_HISTORY);
        (self.vsync_interval_count - len..self.vsync_interval_count)
            .map(|i| self.vsync_intervals[i % VSYNC_HISTORY])
            .collect()
    }

    fn observe_vertical_period(&mut self) {
        if !self.horizontal_locked {
            self.lose_vertical_lock();
            self.lines_since_vsync = 0;
            return;
        }
        if !self.vertical_origin_seen {
            self.vertical_origin_seen = true;
            self.vertical_locked = false;
            self.measured_v_period = None;
            self.lines_since_vsync = 0;
            self.output_y = 0;
            return;
        }
        let period = self.lines_since_vsync;
        self.last_v_period = period;
        if self.free_running {
            // The first VSYNC after free-running sets the vertical phase.
            self.free_running = false;
            self.lines_since_vsync = 0;
            self.output_y = 0;
            return;
        }
        // Vertical hold: the deflection oscillator can only be triggered near
        // the end of its free-running period, so an earlier pulse is ignored
        // and the count runs on to a later one.
        if period < MIN_V_PERIOD {
            self.stats.early_vsyncs += 1;
            return;
        }
        let plausible = (MIN_V_PERIOD..=MAX_V_PERIOD).contains(&period);
        if !plausible {
            self.stats.bad_v_periods += 1;
            if self.vertical_locked {
                self.stats.v_lock_losses += 1;
            }
        }
        self.vertical_locked = plausible;
        self.measured_v_period = plausible.then_some(period);
        self.lines_since_vsync = 0;
        self.output_y = 0;
    }

    fn copy_completed_line(&mut self, framebuffer: &mut [u32], width: usize) -> bool {
        if self.lines_since_vsync < V_APERTURE_AFTER_SYNC || self.output_y >= FRAMEBUFFER_HEIGHT {
            return false;
        }
        if width < FRAMEBUFFER_WIDTH || framebuffer.len() < width * FRAMEBUFFER_HEIGHT {
            return false;
        }
        let Some(period) = self.measured_h_period else {
            return false;
        };
        if self.line_len < period.min(MAX_LINE_CHARACTER_CLOCKS) {
            return false;
        }
        let base = self.output_y * width;
        for character in 0..FRAMEBUFFER_CHARACTER_CLOCKS {
            let source = (H_APERTURE_AFTER_SYNC + character) % period;
            let signal = self.line[source];
            for pixel in 0..8 {
                let igrb = if signal.blanked {
                    0
                } else {
                    signal.pixel(pixel)
                };
                framebuffer[base + character * 8 + pixel] = IGRB_TO_RGBA[igrb as usize];
            }
        }
        self.output_y += 1;
        let complete = self.output_y == FRAMEBUFFER_HEIGHT;
        if complete {
            self.stats.synced_frames += 1;
        }
        complete
    }
}

/// Running video counters for the debugger, since reset.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VideoStats {
    /// Frames the television receiver completed (locked to sync).
    pub synced_frames: u64,
    /// Host frames in which the receiver completed no frame.
    pub unsynced_host_frames: u64,
    pub host_frames: u64,
    /// Horizontal lock lost (line period out of range or changing).
    pub h_lock_losses: u64,
    /// Vertical lock lost while horizontally locked or on a bad frame period.
    pub v_lock_losses: u64,
    /// Rejected vertical periods (more than 340 lines between VSYNCs).
    pub bad_v_periods: u64,
    /// VSYNC edges ignored because they came under 310 lines after the
    /// previous accepted one.
    pub early_vsyncs: u64,
    /// Retraces the receiver made by itself because no VSYNC came within
    /// 340 lines; it keeps showing the (rolling) picture meanwhile.
    pub vsync_timeouts: u64,
}

/// CRTC and television-receiver state for the debugger.
#[derive(Clone, Debug)]
pub struct VideoDebugState {
    pub registers: [u8; 18],
    pub selected_register: u8,
    /// Current CRTC (row, raster, horizontal count).
    pub position: (u16, u16, u16),
    pub horizontal_locked: bool,
    pub vertical_locked: bool,
    /// Accepted periods: character clocks per line, lines per frame.
    pub measured_h_period: Option<usize>,
    pub measured_v_period: Option<usize>,
    /// Last periods observed between sync edges, accepted or not.
    pub last_h_period: usize,
    pub last_v_period: usize,
    pub lines_since_vsync: usize,
    /// Lines between recent raw VSYNC edges (ignored ones too), oldest first.
    pub vsync_intervals: Vec<u16>,
    /// Lines since the last raw VSYNC edge when the last timeout fired.
    pub timeout_raw_lines: usize,
    pub stats: VideoStats,
}

pub struct Vid {
    crtc: Crtc,
    generator: TvcVideoGenerator,
    ring: SignalRing,
    television: TelevisionReceiver,
    run_for: u32,
    // The shared interrupt latches on the falling edge of the cursor pulse.
    cursor_pulse: bool,
}

impl Vid {
    pub fn new() -> Self {
        Self {
            crtc: Crtc::new(CrtcVariant::Mc6845),
            generator: TvcVideoGenerator::new(),
            ring: SignalRing::new(),
            television: TelevisionReceiver::new(),
            run_for: 0,
            cursor_pulse: false,
        }
    }

    pub fn reset(&mut self) {
        self.crtc.reset();
        self.generator = TvcVideoGenerator::new();
        self.ring.clear();
        self.television.lose_lock();
        self.television.stats = VideoStats::default();
        self.run_for = 0;
        self.cursor_pulse = false;
    }

    pub fn set_reg_idx(&mut self, index: u8) {
        self.crtc.select(index);
    }

    pub fn get_reg_idx(&self) -> u8 {
        self.crtc.selected()
    }

    pub fn raw_reg(&self, index: u8) -> Option<u8> {
        self.crtc.registers().get(index as usize).copied()
    }

    pub fn set_reg(&mut self, value: u8) {
        self.crtc.write(value);
    }

    pub fn get_reg(&self) -> u8 {
        self.crtc.read()
    }

    pub fn write_crtc_port(&mut self, port: u8, value: u8) {
        if port & 1 == 0 {
            self.set_reg_idx(value);
        } else {
            self.set_reg(value);
        }
    }

    pub fn read_crtc_port(&self, port: u8) -> u8 {
        if port & 1 == 0 { 0xff } else { self.get_reg() }
    }

    pub fn set_palette(&mut self, index: u8, color: u8) {
        if let Some(entry) = self.generator.palette.get_mut(index as usize) {
            entry.set(color);
        }
    }

    pub fn get_palette(&self, index: u8) -> u8 {
        self.generator
            .palette
            .get(index as usize)
            .map_or(0, |entry| entry.port_value)
    }

    pub fn set_border(&mut self, color: u8) {
        self.generator.border_port_value = color;
        // Unlike palette ports, the border latch uses bits 7,5,3,1.
        self.generator.border_igrb = port_color_to_igrb(color >> 1);
    }

    pub fn set_mode(&mut self, mode: u8) {
        self.generator.mode = mode & 3;
    }

    pub fn is_initialized(&self) -> bool {
        self.crtc.configured()
            && self.crtc.horizontal_displayed() <= self.crtc.line_character_clocks()
    }

    pub fn cursor_enabled(&self) -> bool {
        self.crtc.cursor_enabled()
    }

    pub fn display_start_address(&self) -> u16 {
        self.crtc.display_start()
    }

    pub fn cursor_interrupt_setup(&self) -> (u16, Option<u16>) {
        let cursor = self.crtc.cursor_address();
        let start = self.display_start_address();
        let relative = cursor.wrapping_sub(start) & 0x3fff;
        let hd = self.crtc.horizontal_displayed();
        let vd = self.crtc.vertical_displayed();
        let raster = (self.crtc.reg(10) & 0x1f) as u16;
        let max_raster = self.crtc.max_raster();
        let line = (hd != 0 && relative < hd * vd && raster <= max_raster)
            .then(|| relative / hd * (max_raster + 1) + raster);
        (cursor, line)
    }

    pub fn write_snapshot(&self, writer: &mut crate::snapshot::Writer) {
        writer.u8(self.generator.mode);
        writer.u8(self.crtc.selected());
        writer.raw_bytes(self.crtc.registers());
        for color in &self.generator.palette {
            writer.u8(color.port_value);
        }
        writer.u8(self.generator.border_port_value);
    }

    pub fn read_snapshot(
        &mut self,
        reader: &mut crate::snapshot::Reader<'_>,
    ) -> crate::snapshot::Result<()> {
        self.reset();
        self.generator.mode = reader.u8()? & 3;
        let reg_idx = reader.u8()?;
        self.crtc.load_registers(reg_idx, reader.raw_bytes(18)?);
        for index in 0..4 {
            let color = reader.u8()?;
            self.set_palette(index, color);
        }
        let border = reader.u8()?;
        self.set_border(border);
        Ok(())
    }

    /// Advance the CRTC and TVC output by CPU clocks. The ring receives only
    /// final colors and external sync; palette/VRAM cannot leak downstream.
    pub fn stream_some(&mut self, vram: &[u8], run_for: u32) -> bool {
        self.run_for = self.run_for.saturating_add(run_for);
        while self.run_for >= CPU_CLOCKS_PER_CHARACTER {
            let tick = self.crtc.tick();
            // CURSOR is high for the cursor character on every raster from
            // R10 to R11, so each of those lines requests an interrupt.
            let cursor_pulse = tick.cursor;
            let cursor_interrupt = self.cursor_pulse && !cursor_pulse;
            self.cursor_pulse = cursor_pulse;
            let signal = self.generator.emit(tick, vram);
            self.ring.push(signal);
            self.run_for -= CPU_CLOCKS_PER_CHARACTER;
            if cursor_interrupt {
                return true;
            }
        }
        false
    }

    /// CRTC beam position and selected register, for the instruction trace.
    pub fn beam(&self) -> crate::instruction_trace::TraceBeam {
        let (row, raster, h) = self.crtc.position();
        crate::instruction_trace::TraceBeam {
            row,
            raster,
            h,
            in_adjust: self.crtc.in_adjust(),
            crtc_register: self.crtc.selected(),
        }
    }

    pub fn debug_state(&self) -> VideoDebugState {
        let tv = &self.television;
        VideoDebugState {
            registers: *self.crtc.registers(),
            selected_register: self.crtc.selected(),
            position: self.crtc.position(),
            horizontal_locked: tv.horizontal_locked,
            vertical_locked: tv.vertical_locked,
            measured_h_period: tv.measured_h_period,
            measured_v_period: tv.measured_v_period,
            last_h_period: tv.last_h_period,
            last_v_period: tv.last_v_period,
            lines_since_vsync: tv.lines_since_vsync,
            vsync_intervals: tv.vsync_history(),
            timeout_raw_lines: tv.timeout_raw_lines,
            stats: tv.stats,
        }
    }

    pub fn stats(&self) -> VideoStats {
        self.television.stats
    }

    /// Records the end of one host frame for [`VideoStats`].
    pub fn note_host_frame(&mut self, frame_complete: bool) {
        let stats = &mut self.television.stats;
        stats.host_frames += 1;
        if !frame_complete {
            stats.unsynced_host_frames += 1;
        }
    }

    #[cfg(test)]
    pub(crate) fn stream_position(&self) -> (i32, u16, u16, u32) {
        let (row, raster, h_count) = self.crtc.position();
        (row as i32, raster, h_count, self.run_for)
    }

    #[cfg(test)]
    pub(crate) fn rendered_frame_for_test(&mut self, vram: &[u8]) -> Vec<u32> {
        let mut framebuffer = vec![0u32; FRAMEBUFFER_WIDTH * FRAMEBUFFER_HEIGHT];
        for _ in 0..4 {
            self.stream_some(vram, 62_500);
            if self.render_stream(&mut framebuffer, FRAMEBUFFER_WIDTH) {
                break;
            }
        }
        framebuffer
    }

    pub fn render_stream(&mut self, framebuffer: &mut [u32], width: usize) -> bool {
        if self.ring.take_dropped() {
            self.television.lose_lock();
        }
        while let Some(signal) = self.ring.pop() {
            if self.television.consume(signal, framebuffer, width) {
                return true;
            }
        }
        false
    }

    /// Simplified current-state renderer. It intentionally does not emulate
    /// sync acquisition, retrace blanking, or mid-frame register changes.
    /// What the screen shows, for grabbing into an image: the mode, the
    /// palette, and the bytes of each displayed line, read as
    /// [`Vid::draw_frame`] reads them. Before the CRTC is programmed it is
    /// the firmware's 64 bytes by 240 lines from address 0.
    pub fn screen_capture(&self, vram: &[u8]) -> ScreenCapture {
        let (width, rows, rasters, start) = if self.is_initialized() {
            (
                (self.crtc.horizontal_displayed() as usize).min(FRAMEBUFFER_CHARACTER_CLOCKS),
                self.crtc.vertical_displayed() as usize,
                self.crtc.max_raster() as usize + 1,
                self.crtc.display_start(),
            )
        } else {
            (64, 60, 4, 0)
        };
        let lines = rows.saturating_mul(rasters).min(FRAMEBUFFER_HEIGHT);
        let mut bytes = Vec::with_capacity(width * lines);
        for y in 0..lines {
            let (row, raster) = (y / rasters, y % rasters);
            for character in 0..width {
                let ma = start.wrapping_add((row * width + character) as u16) & 0x3fff;
                bytes.push(
                    vram.get(gen_address(ma, raster as u8) as usize)
                        .copied()
                        .unwrap_or(0),
                );
            }
        }
        ScreenCapture {
            mode: self.generator.mode,
            palette: self.generator.palette.map(|color| color.igrb),
            width_bytes: width,
            lines,
            bytes,
        }
    }

    pub fn draw_frame(&self, vram: &[u8], framebuffer: &mut [u32]) {
        let programmed_width = self.crtc.horizontal_displayed() as usize;
        let active_width = programmed_width.min(FRAMEBUFFER_CHARACTER_CLOCKS);
        let rows = self.crtc.vertical_displayed() as usize;
        let rasters = self.crtc.max_raster() as usize + 1;
        let active_height = rows.saturating_mul(rasters).min(FRAMEBUFFER_HEIGHT);
        let top = (FRAMEBUFFER_HEIGHT - active_height) / 2;
        let left = (FRAMEBUFFER_CHARACTER_CLOCKS - active_width) / 2;
        let border = IGRB_TO_RGBA[self.generator.border_igrb as usize];
        let Some(framebuffer) = framebuffer.get_mut(..FRAMEBUFFER_WIDTH * FRAMEBUFFER_HEIGHT)
        else {
            framebuffer.fill(border);
            return;
        };
        // The colours of each byte's eight pixels, worked out once per frame
        // rather than once per character: phones may run this without a JIT.
        let mut byte_pixels = [[0u32; 8]; 256];
        for (byte, pixels) in byte_pixels.iter_mut().enumerate() {
            let packed = self.generator.paper_pixels(byte as u8);
            for (pixel, rgba) in pixels.iter_mut().enumerate() {
                *rgba = IGRB_TO_RGBA[((packed >> (pixel * 4)) & 0x0f) as usize];
            }
        }

        let (above, rest) = framebuffer.split_at_mut(top * FRAMEBUFFER_WIDTH);
        let (active, below) = rest.split_at_mut(active_height * FRAMEBUFFER_WIDTH);
        above.fill(border);
        below.fill(border);
        let display_start = self.crtc.display_start();
        for (y, line) in active
            .as_chunks_mut::<FRAMEBUFFER_WIDTH>()
            .0
            .iter_mut()
            .enumerate()
        {
            let row_start = display_start.wrapping_add((y / rasters * programmed_width) as u16);
            let raster = (y % rasters) as u8;
            let (margin_left, rest) = line.split_at_mut(left * 8);
            let (paper, margin_right) = rest.split_at_mut(active_width * 8);
            margin_left.fill(border);
            margin_right.fill(border);
            for (character, out) in paper.as_chunks_mut::<8>().0.iter_mut().enumerate() {
                let ma = row_start.wrapping_add(character as u16) & 0x3fff;
                let byte = vram
                    .get(gen_address(ma, raster) as usize)
                    .copied()
                    .unwrap_or(0);
                *out = byte_pixels[byte as usize];
            }
        }
    }
}

/// The displayed screen as video bytes; see [`Vid::screen_capture`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenCapture {
    /// Port 06H mode bits: 0 two colours, 1 four, 2 and 3 sixteen.
    pub mode: u8,
    /// The four palette registers as colour numbers (IGRB).
    pub palette: [u8; 4],
    pub width_bytes: usize,
    pub lines: usize,
    /// `lines` rows of `width_bytes` bytes.
    pub bytes: Vec<u8>,
}

impl Default for Vid {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
#[path = "tvc_vid_tests.rs"]
mod tvc_vid_tests;
