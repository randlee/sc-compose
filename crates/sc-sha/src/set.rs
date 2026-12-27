//! Order-independent identity for a set of items, updatable from one item.

use sha2::{Digest, Sha256};

use crate::digest::digest_type;
use crate::framing::{write_bytes, write_count};

const ITEM_DOMAIN: &[u8] = b"sc-sha/item/v1";
const SET_DOMAIN: &[u8] = b"sc-sha/set/v1";

digest_type! {
    /// A SHA-256 digest over the framed fields of one item.
    ItemSha256
}

digest_type! {
    /// A SHA-256 digest over framed header fields and a [`SetTotal`].
    SetSha256
}

/// The sum of item digests, modulo 2^256.
///
/// Digests and totals are read as big-endian unsigned integers. The order of
/// additions does not matter, and adding one item twice counts it twice.
///
/// This is an identity for honest data, such as cache and storage keys. A sum
/// of digests is weaker than SHA-256 against deliberately chosen items: do not
/// use it for security, or where an untrusted party chooses the items.
#[derive(Debug, Copy, Clone, Eq, Hash, PartialEq)]
pub struct SetTotal([u8; 32]);

impl SetTotal {
    /// The total of no items: zero.
    #[must_use]
    pub const fn empty() -> Self {
        Self([0; 32])
    }

    /// Restore a stored total.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Borrow the total as 32 big-endian bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Add one item.
    pub fn add(&mut self, item: &ItemSha256) {
        let mut carry = false;
        for (total, item) in self.0.iter_mut().zip(item.as_bytes()).rev() {
            (*total, carry) = total.carrying_add(*item, carry);
        }
    }

    /// Remove one item. The inverse of [`add`](Self::add).
    pub fn remove(&mut self, item: &ItemSha256) {
        let mut borrow = false;
        for (total, item) in self.0.iter_mut().zip(item.as_bytes()).rev() {
            (*total, borrow) = total.borrowing_sub(*item, borrow);
        }
    }
}

/// Hash one item from its fields, exactly as given.
///
/// Different field lists never share an encoding. The caller owns the
/// canonical form of each field.
#[must_use]
pub fn calculate_item_hash(fields: &[&[u8]]) -> ItemSha256 {
    ItemSha256::from_bytes(Sha256::digest(framed(ITEM_DOMAIN, fields)).into())
}

/// Hash header fields and a total into the identity of a set.
///
/// The number of items is not covered; a caller that needs it passes it as a
/// header field.
#[must_use]
pub fn calculate_set_hash(header: &[&[u8]], total: &SetTotal) -> SetSha256 {
    let mut encoded = framed(SET_DOMAIN, header);
    encoded.extend_from_slice(total.as_bytes());
    SetSha256::from_bytes(Sha256::digest(encoded).into())
}

fn framed(domain: &[u8], fields: &[&[u8]]) -> Vec<u8> {
    let mut encoded = Vec::new();
    write_bytes(&mut encoded, domain);
    encoded.push(1);
    write_count(&mut encoded, fields.len());
    for field in fields {
        write_bytes(&mut encoded, field);
    }
    encoded
}
