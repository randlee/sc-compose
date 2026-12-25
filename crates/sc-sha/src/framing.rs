//! Injective, length-delimited, big-endian framing shared by every operation.

pub(crate) fn write_count(output: &mut Vec<u8>, count: usize) {
    output.extend_from_slice(&(count as u64).to_be_bytes());
}

pub(crate) fn write_bytes(output: &mut Vec<u8>, value: &[u8]) {
    write_count(output, value.len());
    output.extend_from_slice(value);
}
