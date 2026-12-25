//! The one definition of a typed SHA-256 digest.

macro_rules! digest_type {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Copy, Clone, Eq, Hash, Ord, PartialEq, PartialOrd)]
        pub struct $name([u8; 32]);

        impl $name {
            /// Construct a digest from its canonical raw 32-byte representation.
            #[must_use]
            pub const fn from_bytes(bytes: [u8; 32]) -> Self {
                Self(bytes)
            }

            /// Borrow the raw 32-byte digest.
            #[must_use]
            pub const fn as_bytes(&self) -> &[u8; 32] {
                &self.0
            }

            /// Render the digest as lowercase hexadecimal.
            #[must_use]
            pub fn to_hex(self) -> String {
                self.to_string()
            }

            /// Parse a canonical 64-character hexadecimal SHA-256 digest.
            ///
            /// # Errors
            ///
            /// Returns [`ShaError::InvalidDigestHex`](crate::ShaError::InvalidDigestHex)
            /// when the input is not exactly 64 hexadecimal characters.
            pub fn from_hex(value: &str) -> Result<Self, crate::ShaError> {
                $crate::digest::parse_hex(value).map(Self)
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
            }
        }
    };
}
pub(crate) use digest_type;

use crate::ShaError;

pub(crate) fn parse_hex(value: &str) -> Result<[u8; 32], ShaError> {
    if value.len() != 64 {
        return Err(ShaError::InvalidDigestHex);
    }
    let mut bytes = [0; 32];
    for (byte, [high, low]) in bytes.iter_mut().zip(value.as_bytes().as_chunks::<2>().0) {
        let high = hex_nibble(*high).ok_or(ShaError::InvalidDigestHex)?;
        let low = hex_nibble(*low).ok_or(ShaError::InvalidDigestHex)?;
        *byte = (high << 4) | low;
    }
    Ok(bytes)
}

fn hex_nibble(value: u8) -> Option<u8> {
    match value {
        b'0'..=b'9' => Some(value - b'0'),
        b'a'..=b'f' => Some(value - b'a' + 10),
        b'A'..=b'F' => Some(value - b'A' + 10),
        _ => None,
    }
}
