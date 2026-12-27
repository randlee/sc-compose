//! Set identities retain their framing and support incremental totals.
use sc_sha::{ItemSha256, SetSha256, SetTotal, calculate_item_hash, calculate_set_hash};

#[test]
fn total_is_order_independent_and_supports_replacement_and_duplicates() {
    let a = calculate_item_hash(&[b"a"]);
    let b = calculate_item_hash(&[b"b"]);
    let c = calculate_item_hash(&[b"c"]);
    let mut expected = SetTotal::empty();
    for item in [&a, &b, &c] {
        expected.add(item);
    }
    for order in [
        [&a, &b, &c],
        [&a, &c, &b],
        [&b, &a, &c],
        [&b, &c, &a],
        [&c, &a, &b],
        [&c, &b, &a],
    ] {
        let mut actual = SetTotal::empty();
        for item in order {
            actual.add(item);
        }
        assert_eq!(actual, expected);
    }
    let mut total = SetTotal::empty();
    total.add(&a);
    total.add(&b);
    let mut reverse = SetTotal::empty();
    reverse.add(&b);
    reverse.add(&a);
    assert_eq!(total, reverse);
    total.add(&c);
    total.remove(&c);
    assert_eq!(total, reverse);
    total.remove(&b);
    total.add(&c);
    let mut rebuilt = SetTotal::empty();
    rebuilt.add(&a);
    rebuilt.add(&c);
    assert_eq!(total, rebuilt);
    let once = rebuilt;
    rebuilt.add(&c);
    assert_ne!(rebuilt, once);
    rebuilt.remove(&c);
    assert_eq!(rebuilt, once);
}

#[test]
fn totals_wrap_at_256_bits() {
    let mut bytes = [0; 32];
    bytes[31] = 1;
    let one = ItemSha256::from_bytes(bytes);
    let mut total = SetTotal::from_bytes([0xff; 32]);
    total.add(&one);
    assert_eq!(*total.as_bytes(), [0; 32]);
    total.remove(&one);
    assert_eq!(*total.as_bytes(), [0xff; 32]);
}

#[test]
fn item_framing_preserves_field_boundaries_and_bytes() {
    let ab_c = calculate_item_hash(&[b"ab", b"c"]);
    let a_bc = calculate_item_hash(&[b"a", b"bc"]);
    let single_field = calculate_item_hash(&[b"abc"]);
    assert_ne!(ab_c, a_bc);
    assert_ne!(ab_c, single_field);
    assert_ne!(a_bc, single_field);
    assert_ne!(
        calculate_item_hash(&[b"x\r\n"]),
        calculate_item_hash(&[b"x\n"])
    );
    assert_ne!(
        calculate_item_hash(&[]).as_bytes(),
        calculate_set_hash(&[], &SetTotal::empty()).as_bytes()
    );
    assert_eq!(
        calculate_item_hash(&[]).to_hex(),
        "f6203c1ee32b5072c4607f101df9cd45affcd37dcc16bcd4154884cc48b1ec85"
    );
    assert_eq!(
        calculate_set_hash(&[], &SetTotal::empty()).to_hex(),
        "e7804b9992dafe16019fb292416267f52fee1494cc5e12922bad49f6d8bb8059"
    );
}

#[test]
fn digest_hex_round_trips_and_rejects_invalid_input() {
    let item = calculate_item_hash(&[b"value"]);
    let set = calculate_set_hash(&[b"header"], &SetTotal::empty());
    assert_eq!(ItemSha256::from_hex(&item.to_hex()).unwrap(), item);
    assert_eq!(SetSha256::from_hex(&set.to_hex()).unwrap(), set);
    for invalid in [
        "0".repeat(63),
        "0".repeat(65),
        format!("{}z", "0".repeat(63)),
    ] {
        ItemSha256::from_hex(&invalid).unwrap_err();
        SetSha256::from_hex(&invalid).unwrap_err();
    }
}
