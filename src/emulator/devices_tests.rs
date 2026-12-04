use super::*;

fn machine(id: &str) -> MachineType {
    MachineType::from_id(id).expect("machine id")
}

#[test]
fn selectors_name_tape_and_fitted_cards() {
    let m = machine("64kplus,tvc12,ex1:vtdos12,ex2:hostfile");
    assert_eq!(Device::from_selector(0x05, &m), Some(Device::Tape));
    assert_eq!(Device::from_selector(0x81, &m), Some(Device::Card(1)));
    assert_eq!(Device::from_selector(0x82, &m), Some(Device::Card(2)));
    assert_eq!(Device::from_selector(0x80, &m), None, "empty slot");
    assert_eq!(Device::from_selector(0x00, &m), None, "cleared RAM");
    assert_eq!(Device::from_selector(0x85, &m), None);
    for device in devices(&m) {
        assert_eq!(Device::from_selector(device.selector(), &m), Some(device));
    }
}

#[test]
fn active_device_from_both_selectors() {
    let m = machine("64kplus,tvc12,ex1:vtdos12");
    assert_eq!(
        ActiveDevice::from_selectors(0x81, 0x81, &m),
        ActiveDevice::Single(Device::Card(1))
    );
    assert_eq!(
        ActiveDevice::from_selectors(0x05, 0x81, &m),
        ActiveDevice::Mixed {
            input: Device::Tape,
            output: Device::Card(1)
        }
    );
    assert_eq!(
        ActiveDevice::from_selectors(0x00, 0x81, &m),
        ActiveDevice::Unknown
    );
    assert!(ActiveDevice::from_selectors(0x05, 0x81, &m).uses(Device::Tape));
    assert!(!ActiveDevice::Unknown.uses(Device::Tape));
}

#[test]
fn devices_list_tape_then_cards_in_slot_order() {
    let m = machine("64kplus,tvc12,ex0:hostfile,ex2:vtdos12");
    assert_eq!(
        devices(&m),
        [Device::Tape, Device::Card(0), Device::Card(2)]
    );
    assert_eq!(Device::Card(0).label(&m), "ex0: Host folder");
    assert_eq!(Device::Card(2).label(&m), "ex2: VT-DOS");
    assert_eq!(devices(&machine("64kplus,tvc12")), [Device::Tape]);
}

#[test]
fn device_ids_round_trip() {
    for device in [Device::Tape, Device::Card(0), Device::Card(3)] {
        assert_eq!(Device::parse_id(&device.id()), Some(device));
    }
    assert_eq!(Device::parse_id(" EX1 "), Some(Device::Card(1)));
    assert_eq!(Device::parse_id("ex4"), None);
    assert_eq!(Device::parse_id("auto"), None);
}
