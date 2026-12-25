//! The size and allocation promises, measured with a counting allocator.

use sc_error::{Error, Ulid};
use std::fmt::Write as _;

mod codes {
    sc_error::error_codes! {
        classes { DEVICE }
        LOST as lost() wire "DEVICE.LOST" => DEVICE, Error, "device lost", "Reconnect it.";
        TIMEOUT as timeout(status: i32, index: usize) => DEVICE, Error, "status {status} at {index}", "Retry {index}.";
        WIDE as wide(low: i64, high: u64) => DEVICE, Error, "{low} to {high}", "";
        PHASES as phases(from: str, to: str) => DEVICE, Error, "{from} to {to}", "";
        MIXED as mixed(phase: str, index: u32) => DEVICE, Error, "{phase} {index}", "";
        RANGE as range(low: f64, high: f64) => DEVICE, Error, "{low} to {high}", "";
        STAMPED as stamped(ready: bool, id: ulid) => DEVICE, Error, "{ready} (id {id})", "";
        THREE as three(a: i64, b: i64, c: i64) => DEVICE, Error, "{a} {b} {c}", "";
        NAMED as named(name, index: i64) => DEVICE, Error, "{name} {index}", "";
    }
}

struct Sink;
impl std::fmt::Write for Sink {
    fn write_str(&mut self, _: &str) -> std::fmt::Result {
        Ok(())
    }
}

fn allocations<T>(run: impl FnOnce() -> T) -> u64 {
    allocation_counter::measure(|| drop(run())).count_total
}

/// Creates, returns, clones, reads, writes and drops one error.
fn whole_life(make: impl FnOnce() -> Error) -> u64 {
    allocations(|| {
        let error = std::hint::black_box(make());
        let copy = error.clone();
        write!(Sink, "{error}").expect("the sink accepts everything");
        assert_eq!((copy.code(), copy.class()), (error.code(), codes::DEVICE));
        (error.severity(), copy)
    })
}

#[test]
fn an_error_without_parameters_never_allocates() {
    assert_eq!(whole_life(codes::lost), 0);
    let error = codes::lost();
    assert_eq!(
        allocations(|| assert_eq!(error.message(), "device lost")),
        0
    );
}

#[test]
fn up_to_two_typed_parameters_never_allocate() {
    let stamp = Ulid::from(u128::MAX);
    assert_eq!(whole_life(|| codes::timeout(-7, 3)), 0);
    assert_eq!(whole_life(|| codes::wide(i64::MIN, u64::MAX)), 0);
    assert_eq!(whole_life(|| codes::phases("open", "read")), 0);
    assert_eq!(whole_life(|| codes::mixed("open", 3)), 0);
    assert_eq!(whole_life(|| codes::range(0.1, 59.94)), 0);
    assert_eq!(whole_life(|| codes::stamped(true, stamp)), 0);
}

#[test]
fn text_a_third_parameter_or_an_attachment_allocates() {
    assert!(whole_life(|| codes::three(1, 2, 3)) > 0);
    assert!(whole_life(|| codes::named("x", 1)) > 0);
    assert!(whole_life(|| codes::lost().with_hint("now")) > 0);
}

#[test]
#[cfg(target_pointer_width = "64")]
fn an_error_and_its_result_are_at_most_64_bytes() {
    assert!(size_of::<Error>() <= 64);
    assert_eq!(size_of::<Result<(), Error>>(), size_of::<Error>());
}
