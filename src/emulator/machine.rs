use crate::bus::CpuBus;
use crate::cpc::Cpc;
use crate::cpc_vid::{FRAMEBUFFER_HEIGHT as CPC_HEIGHT, FRAMEBUFFER_WIDTH as CPC_WIDTH};
use crate::disasm::{DisassembledInstruction, disassemble_block};
use crate::instruction_trace::InstructionTrace;
use crate::tvc::{DEBUG_RUN_TO_IRQ_MAX_CYCLES, Tvc};
use crate::tzx::{Tape, TapePlayer};
use crate::z80::{Z80, Z80State};
use crate::zx82::{FRAMEBUFFER_HEIGHT as ZX82_HEIGHT, FRAMEBUFFER_WIDTH as ZX82_WIDTH, Zx82};

/// Video timing model selected in the UI. Machines without a raster-accurate
/// renderer record the choice and ignore it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VidModel {
    FastFrame,
    Interleaved,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum System {
    Tvc,
    Zx82,
    Cpc,
}

impl System {
    pub fn label(self) -> &'static str {
        match self {
            Self::Tvc => "TVC",
            Self::Zx82 => "Zx82 (Spectrum 48K)",
            Self::Cpc => "CPC 464",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DebugRunToIrqResult {
    pub elapsed_cycles: u32,
    pub interrupt_accepted: bool,
}

pub struct FramebufferRef<'a> {
    pub pixels: &'a [u32],
    pub width: usize,
    pub height: usize,
}

pub enum Machine {
    Tvc(Tvc),
    Zx82(Zx82),
    Cpc(Cpc),
}

impl Machine {
    pub fn system(&self) -> System {
        match self {
            Self::Tvc(_) => System::Tvc,
            Self::Zx82(_) => System::Zx82,
            Self::Cpc(_) => System::Cpc,
        }
    }

    pub fn tvc(&self) -> Option<&Tvc> {
        match self {
            Self::Tvc(tvc) => Some(tvc),
            Self::Zx82(_) | Self::Cpc(_) => None,
        }
    }

    pub fn tvc_mut(&mut self) -> Option<&mut Tvc> {
        match self {
            Self::Tvc(tvc) => Some(tvc),
            Self::Zx82(_) | Self::Cpc(_) => None,
        }
    }

    pub fn zx82(&self) -> Option<&Zx82> {
        match self {
            Self::Tvc(_) | Self::Cpc(_) => None,
            Self::Zx82(zx82) => Some(zx82),
        }
    }

    pub fn zx82_mut(&mut self) -> Option<&mut Zx82> {
        match self {
            Self::Tvc(_) | Self::Cpc(_) => None,
            Self::Zx82(zx82) => Some(zx82),
        }
    }

    /// The inserted tape's player.
    pub fn tape_player(&self) -> Option<&TapePlayer> {
        match self {
            Self::Tvc(tvc) => tvc.bus.tape_player(),
            Self::Zx82(zx82) => zx82.tape(),
            Self::Cpc(cpc) => cpc.bus.tape(),
        }
    }

    pub fn tape_player_mut(&mut self) -> Option<&mut TapePlayer> {
        match self {
            Self::Tvc(tvc) => tvc.bus.tape_player_mut(),
            Self::Zx82(zx82) => zx82.tape_mut(),
            Self::Cpc(cpc) => cpc.bus.tape_mut(),
        }
    }

    /// Whether a tape is being loaded: a running TVC or CPC tape motor, or a
    /// Spectrum loader reading the tape.
    pub fn tape_loading(&self) -> bool {
        match self {
            Self::Tvc(tvc) => tvc.bus.tape_play_active() && tvc.bus.tape_motor_on(),
            Self::Zx82(zx82) => zx82.tape_loading(),
            Self::Cpc(cpc) => cpc.tape_loading(),
        }
    }

    /// Inserts a tape with PLAY pressed.
    pub fn insert_tape(&mut self, tape: Tape) {
        match self {
            Self::Tvc(tvc) => tvc.bus.insert_tape(tape),
            Self::Zx82(zx82) => zx82.insert_tape(tape),
            Self::Cpc(cpc) => cpc.bus.insert_tape(tape),
        }
    }

    pub fn eject_tape(&mut self) {
        match self {
            Self::Tvc(tvc) => tvc.bus.eject_tape(),
            Self::Zx82(zx82) => zx82.eject_tape(),
            Self::Cpc(cpc) => cpc.bus.eject_tape(),
        }
    }

    pub fn reset(&mut self) {
        match self {
            Self::Tvc(tvc) => tvc.reset(),
            Self::Zx82(zx82) => zx82.reset(),
            Self::Cpc(cpc) => cpc.reset(),
        }
    }

    pub fn run_frame(&mut self) -> bool {
        match self {
            Self::Tvc(tvc) => tvc.run_for_a_frame(),
            Self::Zx82(zx82) => zx82.run_for_a_frame(),
            Self::Cpc(cpc) => cpc.run_for_a_frame(),
        }
    }

    pub fn debug_step_instruction(&mut self) -> u32 {
        match self {
            Self::Tvc(tvc) => tvc.debug_step_instruction(),
            Self::Zx82(zx82) => zx82.debug_step_instruction(),
            Self::Cpc(cpc) => cpc.debug_step_instruction(),
        }
    }

    pub fn debug_run_to_interrupt(&mut self) -> DebugRunToIrqResult {
        match self {
            Self::Tvc(tvc) => {
                let result = tvc.debug_run_to_interrupt(DEBUG_RUN_TO_IRQ_MAX_CYCLES);
                DebugRunToIrqResult {
                    elapsed_cycles: result.elapsed_cycles,
                    interrupt_accepted: result.interrupt_accepted,
                }
            }
            Self::Zx82(zx82) => {
                let (elapsed_cycles, interrupt_accepted) =
                    zx82.debug_run_to_interrupt(DEBUG_RUN_TO_IRQ_MAX_CYCLES);
                DebugRunToIrqResult {
                    elapsed_cycles,
                    interrupt_accepted,
                }
            }
            Self::Cpc(cpc) => {
                let (elapsed_cycles, interrupt_accepted) =
                    cpc.debug_run_to_interrupt(DEBUG_RUN_TO_IRQ_MAX_CYCLES);
                DebugRunToIrqResult {
                    elapsed_cycles,
                    interrupt_accepted,
                }
            }
        }
    }

    pub fn z80_state(&self) -> &Z80State {
        match self {
            Self::Tvc(tvc) => &tvc.z80.state,
            Self::Zx82(zx82) => &zx82.z80.state,
            Self::Cpc(cpc) => &cpc.z80.state,
        }
    }

    pub fn z80_mut(&mut self) -> &mut Z80 {
        match self {
            Self::Tvc(tvc) => &mut tvc.z80,
            Self::Zx82(zx82) => &mut zx82.z80,
            Self::Cpc(cpc) => &mut cpc.z80,
        }
    }

    pub fn cpu_clock_hz(&self) -> u64 {
        match self {
            Self::Tvc(_) => crate::tvc::CPU_CLOCK_HZ,
            Self::Zx82(_) => crate::zx82::CPU_CLOCK_HZ,
            Self::Cpc(_) => crate::cpc::CPU_CLOCK_HZ,
        }
    }

    pub fn clock(&self) -> u64 {
        match self {
            Self::Tvc(tvc) => tvc.clock,
            Self::Zx82(zx82) => zx82.clock(),
            Self::Cpc(cpc) => cpc.clock(),
        }
    }

    pub fn instruction_trace(&self) -> &InstructionTrace {
        match self {
            Self::Tvc(tvc) => tvc.instruction_trace(),
            Self::Zx82(zx82) => zx82.instruction_trace(),
            Self::Cpc(cpc) => cpc.instruction_trace(),
        }
    }

    pub fn instruction_trace_mut(&mut self) -> &mut InstructionTrace {
        match self {
            Self::Tvc(tvc) => tvc.instruction_trace_mut(),
            Self::Zx82(zx82) => zx82.instruction_trace_mut(),
            Self::Cpc(cpc) => cpc.instruction_trace_mut(),
        }
    }

    pub fn framebuffer(&self) -> FramebufferRef<'_> {
        match self {
            Self::Tvc(tvc) => FramebufferRef {
                pixels: &tvc.framebuffer,
                width: 608,
                height: 288,
            },
            Self::Zx82(zx82) => FramebufferRef {
                pixels: &zx82.framebuffer,
                width: ZX82_WIDTH,
                height: ZX82_HEIGHT,
            },
            Self::Cpc(cpc) => FramebufferRef {
                pixels: cpc.framebuffer(),
                width: CPC_WIDTH,
                height: CPC_HEIGHT,
            },
        }
    }

    pub fn frame_complete(&self) -> bool {
        match self {
            Self::Tvc(tvc) => tvc.frame_complete,
            Self::Zx82(zx82) => zx82.frame_complete,
            Self::Cpc(cpc) => cpc.frame_complete,
        }
    }

    pub fn clear_frame_complete(&mut self) {
        match self {
            Self::Tvc(tvc) => tvc.frame_complete = false,
            Self::Zx82(zx82) => zx82.frame_complete = false,
            Self::Cpc(cpc) => cpc.frame_complete = false,
        }
    }

    pub fn vid_model(&self) -> VidModel {
        match self {
            Self::Tvc(tvc) => tvc.vid_model(),
            Self::Zx82(zx82) => zx82.vid_model(),
            Self::Cpc(cpc) => cpc.vid_model(),
        }
    }

    pub fn set_vid_model(&mut self, model: VidModel) {
        match self {
            Self::Tvc(tvc) => tvc.set_vid_model(model),
            Self::Zx82(zx82) => zx82.set_vid_model(model),
            Self::Cpc(cpc) => cpc.set_vid_model(model),
        }
    }

    pub fn set_breakpoint(&mut self, addr: u16) {
        match self {
            Self::Tvc(tvc) => tvc.set_breakpoint(addr),
            Self::Zx82(zx82) => zx82.set_breakpoint(addr),
            Self::Cpc(cpc) => cpc.set_breakpoint(addr),
        }
    }

    pub fn clear_breakpoint(&mut self, addr: u16) {
        match self {
            Self::Tvc(tvc) => tvc.clear_breakpoint(addr),
            Self::Zx82(zx82) => zx82.clear_breakpoint(addr),
            Self::Cpc(cpc) => cpc.clear_breakpoint(addr),
        }
    }

    pub fn clear_all_breakpoints(&mut self) {
        match self {
            Self::Tvc(tvc) => tvc.clear_all_breakpoints(),
            Self::Zx82(zx82) => zx82.clear_all_breakpoints(),
            Self::Cpc(cpc) => cpc.clear_all_breakpoints(),
        }
    }

    pub fn get_breakpoints(&self) -> Vec<u16> {
        match self {
            Self::Tvc(tvc) => tvc.get_breakpoints(),
            Self::Zx82(zx82) => zx82.get_breakpoints(),
            Self::Cpc(cpc) => cpc.get_breakpoints(),
        }
    }

    pub fn read_mapped(&mut self, addr: u16, len: usize) -> Vec<u8> {
        match self {
            Self::Tvc(tvc) => (0..len)
                .map(|offset| tvc.bus.r8(addr.wrapping_add(offset as u16)))
                .collect(),
            Self::Zx82(zx82) => (0..len)
                .map(|offset| zx82.bus.r8(addr.wrapping_add(offset as u16)))
                .collect(),
            Self::Cpc(cpc) => (0..len)
                .map(|offset| cpc.bus.r8(addr.wrapping_add(offset as u16)))
                .collect(),
        }
    }

    pub fn write_mapped(&mut self, addr: u16, bytes: &[u8]) {
        match self {
            Self::Tvc(tvc) => {
                for (offset, byte) in bytes.iter().copied().enumerate() {
                    tvc.bus.w8(addr.wrapping_add(offset as u16), byte);
                }
            }
            Self::Zx82(zx82) => {
                for (offset, byte) in bytes.iter().copied().enumerate() {
                    zx82.bus.w8(addr.wrapping_add(offset as u16), byte);
                }
                zx82.draw_full_frame();
                zx82.frame_complete = true;
            }
            Self::Cpc(cpc) => {
                for (offset, byte) in bytes.iter().copied().enumerate() {
                    cpc.bus.w8(addr.wrapping_add(offset as u16), byte);
                }
            }
        }
    }

    pub fn write_raw_bank(&mut self, bank: &str, addr: usize, bytes: &[u8]) -> Option<usize> {
        match self {
            Self::Tvc(tvc) => tvc.bus.mmu.write_raw_bank(bank, addr, bytes),
            Self::Zx82(_) | Self::Cpc(_) => None,
        }
    }

    pub fn disassemble(&mut self, addr: u16, len: usize) -> Vec<DisassembledInstruction> {
        match self {
            Self::Tvc(tvc) => disassemble_block(&mut tvc.bus, addr, len),
            Self::Zx82(zx82) => disassemble_block(&mut zx82.bus, addr, len),
            Self::Cpc(cpc) => disassemble_block(&mut cpc.bus, addr, len),
        }
    }

    pub fn key_down(&mut self, code: u32) -> bool {
        match self {
            Self::Tvc(tvc) => tvc.key_down(code),
            Self::Zx82(zx82) => zx82.key_down(code),
            Self::Cpc(cpc) => cpc.key_down(code),
        }
    }

    pub fn key_up(&mut self, code: u32) {
        match self {
            Self::Tvc(tvc) => tvc.key_up(code),
            Self::Zx82(zx82) => zx82.key_up(code),
            Self::Cpc(cpc) => cpc.key_up(code),
        }
    }

    pub fn key_press(&mut self, ch: char) {
        match self {
            Self::Tvc(tvc) => tvc.key_press(ch),
            Self::Zx82(zx82) => zx82.key_press(ch),
            Self::Cpc(cpc) => cpc.key_press(ch),
        }
    }

    /// Presses the key that types `ch` without a host key and returns the
    /// code that releases it through [`Machine::key_up`].
    pub fn press_char(&mut self, ch: char) -> u32 {
        if let Self::Tvc(tvc) = self {
            return tvc.press_char(ch);
        }
        let code = ch as u32;
        self.key_down(code);
        if ch != '\r' {
            self.key_press(ch);
        }
        code
    }

    /// Sets a TVC joystick port's pressed bits; other machines ignore it.
    pub fn set_joystick(&mut self, port: usize, mask: u8) {
        if let Self::Tvc(tvc) = self {
            tvc.set_joystick(port, mask);
        }
    }

    pub fn focus_change(&mut self, has_focus: bool) {
        match self {
            Self::Tvc(tvc) => tvc.focus_change(has_focus),
            Self::Zx82(zx82) => zx82.focus_change(has_focus),
            Self::Cpc(cpc) => cpc.focus_change(has_focus),
        }
    }

    pub fn sound_sample_rate(&self) -> u32 {
        match self {
            Self::Tvc(tvc) => tvc.sound_sample_rate(),
            Self::Zx82(_) | Self::Cpc(_) => 44_100,
        }
    }

    pub fn take_audio_samples(&mut self) -> Vec<f32> {
        match self {
            Self::Tvc(tvc) => tvc.take_audio_samples(),
            Self::Zx82(_) | Self::Cpc(_) => Vec::new(),
        }
    }
}
