//! The TVC's active `LOAD`/`SAVE` device.
//!
//! BASIC's file statements call class 5 (the cassette) through `RST 30H`. The
//! ROM reads the class 5 selector at `0B05H` for input and `0B0DH` for output:
//! `05H` is the built-in cassette, `80H|slot` sends every function to the card
//! in that expansion slot. VT-DOS and the host file card install themselves
//! there when they initialize. BASIC 1.2 and 2.2 use the same addresses.

use crate::machine_type::{ExpansionCard, MachineType};

/// U0 offset of the class 5 input selector.
pub const INPUT_SELECTOR: usize = 0x0B05;
/// U0 offset of the class 5 output selector.
pub const OUTPUT_SELECTOR: usize = 0x0B0D;
/// Selector value of the built-in cassette.
pub const CASSETTE_SELECTOR: u8 = 0x05;

/// A device that BASIC's file statements can use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    Tape,
    /// The expansion card in this slot (0-3).
    Card(usize),
}

impl Device {
    /// The selector byte that makes this device active.
    pub fn selector(self) -> u8 {
        match self {
            Device::Tape => CASSETTE_SELECTOR,
            Device::Card(slot) => 0x80 | slot as u8,
        }
    }

    /// The device a selector byte names, if `machine` has it.
    pub fn from_selector(value: u8, machine: &MachineType) -> Option<Device> {
        if value == CASSETTE_SELECTOR {
            return Some(Device::Tape);
        }
        if value & 0xFC != 0x80 {
            return None;
        }
        let slot = (value & 0x03) as usize;
        machine.slots[slot].map(|_| Device::Card(slot))
    }

    /// Short name for settings and the TCP debugger: `tape` or `ex<slot>`.
    pub fn id(self) -> String {
        match self {
            Device::Tape => "tape".to_string(),
            Device::Card(slot) => format!("ex{slot}"),
        }
    }

    /// Parses [`Device::id`], case-insensitively.
    pub fn parse_id(text: &str) -> Option<Device> {
        let text = text.trim().to_ascii_lowercase();
        if text == "tape" {
            return Some(Device::Tape);
        }
        match text.strip_prefix("ex")?.parse::<usize>() {
            Ok(slot) if slot < 4 => Some(Device::Card(slot)),
            _ => None,
        }
    }

    /// Menu and status-bar name, such as `Tape` or `ex1: VT-DOS`.
    pub fn label(self, machine: &MachineType) -> String {
        match self {
            Device::Tape => "Tape".to_string(),
            Device::Card(slot) => match machine.slots[slot] {
                Some(card) => format!("ex{slot}: {}", card_device_name(card)),
                None => format!("ex{slot}: (none)"),
            },
        }
    }
}

/// Short device name of a card, as the Devices menu shows it.
pub fn card_device_name(card: ExpansionCard) -> &'static str {
    match card {
        ExpansionCard::VtDos12 => "VT-DOS",
        ExpansionCard::HostFile => "Host folder",
    }
}

/// What the two class 5 selectors say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveDevice {
    /// A selector is not a device of this machine, such as before the OS has
    /// set up its table during boot.
    Unknown,
    /// Input and output use the same device.
    Single(Device),
    /// Input and output differ, after a `POKE` of one byte.
    Mixed { input: Device, output: Device },
}

impl ActiveDevice {
    /// Reads the selector bytes against the fitted cards.
    pub fn from_selectors(input: u8, output: u8, machine: &MachineType) -> ActiveDevice {
        match (
            Device::from_selector(input, machine),
            Device::from_selector(output, machine),
        ) {
            (Some(input), Some(output)) if input == output => ActiveDevice::Single(input),
            (Some(input), Some(output)) => ActiveDevice::Mixed { input, output },
            _ => ActiveDevice::Unknown,
        }
    }

    /// Whether `device` is used for input, output, or both.
    pub fn uses(self, device: Device) -> bool {
        match self {
            ActiveDevice::Unknown => false,
            ActiveDevice::Single(active) => active == device,
            ActiveDevice::Mixed { input, output } => input == device || output == device,
        }
    }
}

/// The devices of a machine: Tape, then each fitted card in slot order.
pub fn devices(machine: &MachineType) -> Vec<Device> {
    std::iter::once(Device::Tape)
        .chain(
            (0..machine.slots.len())
                .filter(|&slot| machine.slots[slot].is_some())
                .map(Device::Card),
        )
        .collect()
}

#[cfg(test)]
#[path = "devices_tests.rs"]
mod tests;
