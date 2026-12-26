//! 6845 CRTC counter and register model shared by the TVC and the CPC.
//!
//! The CRTC is advanced one character clock per [`Crtc::tick`] and reports the
//! memory address, raster address, display enable, raw sync levels, and cursor
//! for that character. Machine-specific address mapping, pixel decoding, and
//! sync shaping stay with the caller.

/// Chip variant, for the behaviors that differ between the fitted CRTCs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CrtcVariant {
    /// Motorola MC6845 (TVC): VSYNC is always 16 lines, an HSYNC width of 0
    /// means 16, and write-only registers read as `0xFF`.
    Mc6845,
    /// Hitachi HD6845S, CPC "type 0": the R3 high nibble sets the VSYNC
    /// width (0 means 16), an HSYNC width of 0 produces no HSYNC, and
    /// write-only registers read as `0x00`.
    Hd6845s,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CrtcTick {
    pub ma: u16,
    pub ra: u8,
    /// DE at the end of the character, where the TVC board samples it.
    pub display_enable: bool,
    pub raw_hsync: bool,
    pub raw_vsync: bool,
    pub line_start: bool,
    pub cursor: bool,
}

/// Counter state of the Motorola MC6845 that the HD6845S path does not use.
///
/// It is separate from the shared counters because [`Crtc::write_state`] is
/// the CPC snapshot format. The rules come from the MC6845 datasheet where it
/// states them, and otherwise from the "type 2" research summarized in
/// `info/tvc.md`; none of the latter is confirmed on a TVC.
#[derive(Clone, Copy, Default)]
struct Mc6845State {
    /// Set by the first tick; register writes before it are initial setup.
    running: bool,
    /// MA of the current line's first character. `Crtc::row_address` is the
    /// saved row start that the following lines begin from.
    line_address: u16,
    /// This line ends the R4/R9 part of the frame. Cannot be undone by later
    /// writes within the line.
    frame_end_armed: bool,
    /// An R4 or R9 write may still arm the frame end on this line.
    frame_end_open: bool,
    /// C4 = R4 and C9 = R9 held at the last HSYNC character, which keeps the
    /// next line from ending the frame again.
    ended_at_hsync: bool,
    /// The previous line was the last of its frame.
    frame_started: bool,
    /// Horizontal and vertical display flip-flops, cleared by the R1 and R6
    /// comparators.
    h_display: bool,
    v_display: bool,
    /// R6 was 0 on this frame's first line.
    r6_conflict: bool,
    /// HSYNC was active in the previous character.
    previous_hsync: bool,
    /// C4 = R7 has held since the last pulse, so it starts no other.
    vsync_matched: bool,
    /// The VSYNC timer runs, but the match fell in HSYNC: VS stays low.
    vsync_ghost: bool,
}

impl Mc6845State {
    fn new() -> Self {
        Self {
            v_display: true,
            ..Self::default()
        }
    }
}

pub struct Crtc {
    variant: CrtcVariant,
    reg_idx: u8,
    reg: [u8; 18],
    configured: bool,
    h_count: u16,
    row: u16,
    raster: u16,
    adjust_line: u16,
    in_adjust: bool,
    row_address: u16,
    hsync_remaining: u8,
    vsync_lines_remaining: u8,
    mc: Mc6845State,
}

impl Crtc {
    pub fn new(variant: CrtcVariant) -> Self {
        Self {
            variant,
            reg_idx: 0,
            reg: [0; 18],
            configured: false,
            h_count: 0,
            row: 0,
            raster: 0,
            adjust_line: 0,
            in_adjust: false,
            row_address: 0,
            hsync_remaining: 0,
            vsync_lines_remaining: 0,
            mc: Mc6845State::new(),
        }
    }

    pub fn variant(&self) -> CrtcVariant {
        self.variant
    }

    /// Clears the registers and counters, as after power-on.
    pub fn reset(&mut self) {
        self.reg_idx = 0;
        self.reg = [0; 18];
        self.configured = false;
        self.reset_transient();
    }

    /// Restores registers from a snapshot and restarts the counters.
    pub fn load_registers(&mut self, reg_idx: u8, reg: &[u8]) {
        self.reg_idx = reg_idx & 0x1f;
        self.reg.copy_from_slice(reg);
        self.configured = true;
        self.reset_transient();
    }

    /// Writes registers and counters, so a restored CRTC continues from the
    /// same raster position. (The TVC snapshot stores registers only.)
    pub fn write_state(&self, writer: &mut crate::snapshot::Writer) {
        writer.u8(self.reg_idx);
        writer.raw_bytes(&self.reg);
        writer.u8(self.configured as u8);
        for value in [
            self.h_count,
            self.row,
            self.raster,
            self.adjust_line,
            self.row_address,
        ] {
            writer.u16(value);
        }
        writer.u8(self.in_adjust as u8);
        writer.u8(self.hsync_remaining);
        writer.u8(self.vsync_lines_remaining);
    }

    pub fn read_state(
        &mut self,
        reader: &mut crate::snapshot::Reader<'_>,
    ) -> crate::snapshot::Result<()> {
        self.reg_idx = reader.u8()? & 0x1f;
        self.reg.copy_from_slice(reader.raw_bytes(18)?);
        self.configured = reader.u8()? != 0;
        self.h_count = reader.u16()? & 0x00ff;
        self.row = reader.u16()? & 0x007f;
        self.raster = reader.u16()? & 0x001f;
        self.adjust_line = reader.u16()?;
        self.row_address = reader.u16()? & 0x3fff;
        self.in_adjust = reader.u8()? != 0;
        self.hsync_remaining = reader.u8()?;
        self.vsync_lines_remaining = reader.u8()?;
        Ok(())
    }

    pub fn reset_transient(&mut self) {
        self.h_count = 0;
        self.row = 0;
        self.raster = 0;
        self.adjust_line = 0;
        self.in_adjust = false;
        self.row_address = self.display_start();
        self.hsync_remaining = 0;
        self.vsync_lines_remaining = 0;
        self.mc = Mc6845State::new();
    }

    pub fn select(&mut self, index: u8) {
        self.reg_idx = index & 0x1f;
    }

    pub fn selected(&self) -> u8 {
        self.reg_idx
    }

    pub fn registers(&self) -> &[u8; 18] {
        &self.reg
    }

    pub fn reg(&self, index: usize) -> u8 {
        self.reg.get(index).copied().unwrap_or(0)
    }

    pub fn write(&mut self, value: u8) {
        let index = self.reg_idx as usize;
        if index < 16 {
            self.reg[index] = value;
            self.configured = true;
            // Configuration performed before the first tick must use the new
            // start address immediately. A live mid-frame R12/R13 write is
            // instead picked up at the next CRTC frame restart.
            let initial_setup = match self.variant {
                CrtcVariant::Mc6845 => !self.mc.running,
                CrtcVariant::Hd6845s => self.h_count == 0 && self.row == 0 && self.raster == 0,
            };
            if matches!(index, 12 | 13) && initial_setup {
                self.row_address = self.display_start();
            }
            if matches!(index, 4 | 9) && self.variant == CrtcVariant::Mc6845 {
                self.arm_frame_end_by_write();
            }
        }
    }

    pub fn read(&self) -> u8 {
        match self.reg_idx {
            12 | 14 | 16 => self.reg[self.reg_idx as usize] & 0x3f,
            13 | 15 | 17 => self.reg[self.reg_idx as usize],
            _ => match self.variant {
                CrtcVariant::Mc6845 => 0xff,
                CrtcVariant::Hd6845s => 0x00,
            },
        }
    }

    pub fn configured(&self) -> bool {
        self.configured
    }

    /// Current (row, raster, horizontal count).
    pub fn position(&self) -> (u16, u16, u16) {
        (self.row, self.raster, self.h_count)
    }

    pub fn in_adjust(&self) -> bool {
        self.in_adjust
    }

    pub fn vsync(&self) -> bool {
        self.vsync_lines_remaining != 0 && !self.mc.vsync_ghost
    }

    pub fn display_start(&self) -> u16 {
        (((self.reg[12] as u16 & 0x3f) << 8) | self.reg[13] as u16) & 0x3fff
    }

    pub fn cursor_address(&self) -> u16 {
        (((self.reg[14] as u16 & 0x3f) << 8) | self.reg[15] as u16) & 0x3fff
    }

    pub fn cursor_enabled(&self) -> bool {
        self.reg[10] & 0x60 != 0x20
    }

    pub fn horizontal_total(&self) -> u16 {
        self.reg[0] as u16
    }

    pub fn horizontal_displayed(&self) -> u16 {
        self.reg[1] as u16
    }

    pub fn line_character_clocks(&self) -> u16 {
        self.horizontal_total() + 1
    }

    pub fn vertical_displayed(&self) -> u16 {
        (self.reg[6] & 0x7f) as u16
    }

    pub fn max_raster(&self) -> u16 {
        (self.reg[9] & 0x1f) as u16
    }

    fn horizontal_sync_width(&self) -> u8 {
        let width = self.reg[3] & 0x0f;
        match self.variant {
            CrtcVariant::Mc6845 if width == 0 => 16,
            _ => width,
        }
    }

    fn vertical_sync_lines(&self) -> u8 {
        match self.variant {
            CrtcVariant::Mc6845 => 16,
            CrtcVariant::Hd6845s => match self.reg[3] >> 4 {
                0 => 16,
                width => width,
            },
        }
    }

    /// Advances one character clock. A register write made before this call is
    /// seen by the comparisons of the character it returns.
    pub fn tick(&mut self) -> CrtcTick {
        match self.variant {
            CrtcVariant::Mc6845 => self.tick_mc6845(),
            CrtcVariant::Hd6845s => self.tick_hd6845s(),
        }
    }

    /// Whether C4 and C9 are at the programmed end of the frame, before
    /// vertical adjust.
    fn at_frame_end(&self) -> bool {
        !self.in_adjust
            && self.row == (self.reg[4] & 0x7f) as u16
            && self.raster == self.max_raster()
    }

    /// An R4 or R9 write can end the frame on the current line, but not during
    /// HSYNC and normally not on the frame's first line.
    fn arm_frame_end_by_write(&mut self) {
        let hsync = self.hsync_remaining != 0 || self.h_count == self.reg[2] as u16;
        if self.mc.frame_end_open && !hsync && self.at_frame_end() {
            self.mc.frame_end_armed = true;
        }
    }

    /// Whether the next adjust line count reaches R5. C5 is 5 bits wide.
    fn adjust_ends(&self) -> bool {
        (self.adjust_line + 1) & 0x1f == (self.reg[5] & 0x1f) as u16
    }

    /// Whether a new frame follows the current line.
    fn on_last_line(&self) -> bool {
        if self.in_adjust {
            self.adjust_ends()
        } else {
            self.mc.frame_end_armed && self.reg[5] & 0x1f == 0
        }
    }

    fn tick_mc6845(&mut self) -> CrtcTick {
        self.mc.running = true;
        let line_start = self.h_count == 0;
        if self.h_count == self.reg[2] as u16 {
            self.hsync_remaining = self.horizontal_sync_width();
        }
        let raw_hsync = self.hsync_remaining != 0;

        if line_start {
            // With R1=0 the address is due before the new line's state is
            // known, so R12-R13 are taken at the start of a frame, not of its
            // last line. The chip then only ANDs them into the old address.
            if self.horizontal_displayed() == 0 && self.mc.frame_started {
                self.row_address &= self.display_start();
            }
            self.mc.line_address = self.row_address;
            let at_end = self.at_frame_end();
            let repeated = at_end && self.mc.ended_at_hsync;
            let first_line = self.row == 0 && self.raster == 0;
            self.mc.frame_end_armed = at_end && !repeated && !raw_hsync;
            self.mc.frame_end_open = !first_line && !repeated;
            self.mc.h_display = !raw_hsync;
        }
        if self.hsync_remaining == 1 {
            self.mc.ended_at_hsync = self.at_frame_end();
            self.mc.frame_end_open |= !self.mc.ended_at_hsync;
        }

        // VSYNC: C4 is compared with R7 on every character. The timer counts
        // line ends, so a pulse that starts mid-line ends early.
        if self.row != (self.reg[7] & 0x7f) as u16 {
            self.mc.vsync_matched = false;
        } else if !self.mc.vsync_matched {
            self.mc.vsync_matched = true;
            if self.vsync_lines_remaining == 0 {
                self.vsync_lines_remaining = self.vertical_sync_lines();
                // The match still falls in HSYNC one character after its end.
                // With R2=0 HSYNC starts together with the row, and VS still
                // appears.
                let row_start_with_hsync = line_start && self.reg[2] == 0;
                self.mc.vsync_ghost =
                    (raw_hsync || self.mc.previous_hsync) && !row_start_with_hsync;
            }
        }

        let ma = self.mc.line_address.wrapping_add(self.h_count) & 0x3fff;
        // R6=0 conflicts with the start of the frame: on the first line DE is
        // high in the first half of each character and low in the second.
        let r6_match = self.row == self.vertical_displayed();
        let r6_conflict = r6_match && self.row == 0 && self.raster == 0;
        if r6_conflict {
            self.mc.r6_conflict = true;
        } else if r6_match {
            self.mc.v_display = false;
        }
        if self.h_count == self.horizontal_displayed() {
            self.mc.h_display = false;
            if self.mc.r6_conflict {
                self.mc.v_display = false;
            }
            if self.h_count == 0 {
                // R1=0: handled at the line start above.
            } else if self.on_last_line() {
                self.row_address = self.display_start();
            } else if self.raster == self.max_raster() {
                self.row_address = ma;
            }
        }
        // DE drops half a character before C0 returns to 0 even if R1 was not
        // reached, so its level at the end of the last character is low.
        let display_enable = self.mc.h_display
            && self.mc.v_display
            && !r6_conflict
            && self.h_count < self.horizontal_total();

        let result = CrtcTick {
            ma,
            ra: self.raster as u8,
            display_enable,
            raw_hsync,
            raw_vsync: self.vsync(),
            line_start,
            cursor: self.cursor_output(ma, display_enable),
        };

        self.mc.previous_hsync = raw_hsync;
        self.advance_mc6845();
        result
    }

    fn advance_mc6845(&mut self) {
        self.hsync_remaining = self.hsync_remaining.saturating_sub(1);
        // A lowered R0 ends the line at once instead of letting C0 wrap.
        if self.h_count < self.horizontal_total() {
            self.h_count += 1;
            return;
        }

        self.h_count = 0;
        self.vsync_lines_remaining = self.vsync_lines_remaining.saturating_sub(1);

        self.mc.frame_started = self.on_last_line();
        if self.mc.frame_started {
            self.row = 0;
            self.raster = 0;
            self.adjust_line = 0;
            self.in_adjust = false;
            self.mc.v_display = true;
            self.mc.r6_conflict = false;
            return;
        }
        if self.in_adjust {
            self.adjust_line = (self.adjust_line + 1) & 0x1f;
        } else if self.mc.frame_end_armed {
            self.in_adjust = true;
            self.adjust_line = 0;
        }
        if self.raster == self.max_raster() {
            self.raster = 0;
            self.row = (self.row + 1) & 0x7f;
        } else {
            self.raster = (self.raster + 1) & 0x1f;
        }
    }

    fn cursor_output(&self, ma: u16, display_enable: bool) -> bool {
        let cursor_start = (self.reg[10] & 0x1f) as u16;
        let cursor_end = (self.reg[11] & 0x1f) as u16;
        self.cursor_enabled()
            && display_enable
            && ma == self.cursor_address()
            && self.raster >= cursor_start
            && self.raster <= cursor_end
    }

    fn tick_hd6845s(&mut self) -> CrtcTick {
        let line_start = self.h_count == 0;
        if line_start
            && !self.in_adjust
            && self.row == (self.reg[7] & 0x7f) as u16
            && self.raster == 0
        {
            self.vsync_lines_remaining = self.vertical_sync_lines();
        }
        if self.h_count == self.reg[2] as u16 {
            self.hsync_remaining = self.horizontal_sync_width();
        }

        let ma = self.row_address.wrapping_add(self.h_count) & 0x3fff;
        let display_enable = !self.in_adjust
            && self.row < self.vertical_displayed()
            && self.h_count < self.horizontal_displayed();

        let result = CrtcTick {
            ma,
            ra: self.raster as u8,
            display_enable,
            raw_hsync: self.hsync_remaining != 0,
            raw_vsync: self.vsync_lines_remaining != 0,
            line_start,
            cursor: self.cursor_output(ma, display_enable),
        };

        self.advance_hd6845s();
        result
    }

    fn advance_hd6845s(&mut self) {
        if self.hsync_remaining != 0 {
            self.hsync_remaining -= 1;
        }
        if self.h_count != self.horizontal_total() {
            self.h_count = self.h_count.wrapping_add(1) & 0x00ff;
            return;
        }

        self.h_count = 0;
        if self.vsync_lines_remaining != 0 {
            self.vsync_lines_remaining -= 1;
        }

        if self.in_adjust {
            self.adjust_line += 1;
            if self.adjust_line >= (self.reg[5] & 0x1f) as u16 {
                self.start_frame();
            }
            return;
        }

        if self.raster != self.max_raster() {
            self.raster = self.raster.wrapping_add(1) & 0x001f;
        } else {
            self.raster = 0;
            if self.row != (self.reg[4] & 0x7f) as u16 {
                self.row = self.row.wrapping_add(1) & 0x007f;
                self.row_address =
                    self.row_address.wrapping_add(self.horizontal_displayed()) & 0x3fff;
            } else if self.reg[5] & 0x1f != 0 {
                self.in_adjust = true;
                self.adjust_line = 0;
            } else {
                self.start_frame();
            }
        }
    }

    fn start_frame(&mut self) {
        self.row = 0;
        self.raster = 0;
        self.adjust_line = 0;
        self.in_adjust = false;
        self.row_address = self.display_start();
    }
}

#[cfg(test)]
#[path = "crtc_tests.rs"]
mod tests;
