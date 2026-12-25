//! Groups declared over several modules, from outside them.

use sc_error::{Error, error_group, standard};

mod device {
    sc_error::error_codes! {
        classes { DEVICE }
        LOST as lost() wire "DEVICE.LOST" => DEVICE, Error, "device lost", "Reconnect it.";
        TIMEOUT as timeout(status: i32) => DEVICE, Error, "status {status}", "Retry.";
        LOST_LATER as lost_later(phase: str) shares LOST => DEVICE, Warning, "lost in {phase}", "Reconnect it.";
    }
}

error_group! {
    /// Everything the device reports.
    #[derive(PartialOrd, Ord)]
    #[non_exhaustive]
    pub enum Device covers device::ALL {
        /// The cable, usually.
        Lost = device::LOST,
        Timeout = device::TIMEOUT,
    }
}

error_group! {
    enum Open { Lost = device::LOST, Unreadable = standard::ERR_IO }
}

const FIRST: sc_error::Code = Device::Lost.code();

fn action(error: &Error) -> &'static str {
    match Open::of(error) {
        Some(Open::Lost) => "reconnect",
        Some(Open::Unreadable) => "check the path",
        None => "pass on",
    }
}

#[test]
fn a_match_handles_codes_from_several_declarations() {
    assert_eq!(action(&device::lost()), "reconnect");
    let io = Error::io(std::path::Path::new("x"), std::io::Error::other("gone"));
    assert_eq!(action(&io), "check the path");
    assert_eq!(action(&device::timeout(1)), "pass on");
}

#[test]
fn a_shares_variant_is_the_member_of_its_base() {
    let later = device::lost_later("open");
    assert_eq!(Open::of(&later), Some(Open::Lost));
    assert_eq!(Device::of_code(device::LOST_LATER), Some(Device::Lost));
    assert_eq!(later.message(), "lost in open");
}

#[test]
fn members_map_to_codes_and_back() {
    assert_eq!(Device::ALL, [Device::Lost, Device::Timeout]);
    assert_eq!(FIRST, device::LOST, "`code` works in a constant");
    for member in Open::ALL {
        assert_eq!(Open::of_code(member.code()), Some(*member));
    }
    assert!(Device::Lost < Device::Timeout, "attributes pass through");
}

#[test]
fn text_from_elsewhere_finds_its_member() {
    assert_eq!(Device::of_wire("DEVICE.LOST"), Some(Device::Lost));
    assert_eq!(Device::of_wire("TIMEOUT"), Some(Device::Timeout));
    assert_eq!(
        Device::of_wire("LOST"),
        None,
        "the wire text counts, not the name"
    );
}

#[test]
fn a_lookup_never_allocates() {
    let (lost, busy) = (device::lost(), device::timeout(3));
    let count = allocation_counter::measure(|| {
        assert_eq!(Open::of(&lost), Some(Open::Lost));
        assert_eq!(Open::of(&busy), None);
        assert_eq!(Open::of_wire("ERR_IO"), Some(Open::Unreadable));
    });
    assert_eq!(count.count_total, 0);
}
