use protobuf_guru::{Message, wire};

#[test]
fn varints_use_seven_bit_groups() {
    let mut out = Vec::new();
    wire::encode::varint(150, &mut out);
    assert_eq!(out, vec![0x96, 0x01]);
    wire::encode::varint(1, &mut out);
    assert_eq!(out[2], 0x01);
    let (value, rest) = wire::decode::varint(&out).unwrap();
    assert_eq!(value, 150);
    assert_eq!(rest.first(), Some(&0x01));
}

#[test]
fn zigzag_maps_negatives_to_odd_values() {
    let mut out = Vec::new();
    wire::encode::zigzag(0, &mut out);
    wire::encode::zigzag(-1, &mut out);
    wire::encode::zigzag(1, &mut out);
    wire::encode::zigzag(-2, &mut out);
    assert_eq!(out, vec![0x00, 0x01, 0x02, 0x03]);
    let (value, _) = wire::decode::zigzag(&[0x03]).unwrap();
    assert_eq!(value, -2);
    assert_eq!(protobuf_guru::zigzag_of(0x01), -1);
}

#[test]
fn round_trips_strings_numbers_and_nested() {
    let mut inner = Vec::new();
    wire::encode::uint64(42, 1, &mut inner);
    let mut buffer = Vec::new();
    wire::encode::string("guru", 1, &mut buffer);
    wire::encode::uint64(150, 2, &mut buffer);
    wire::encode::sint64(-2, 3, &mut buffer);
    wire::encode::bytes(&inner, 4, &mut buffer);

    let message = Message::decode(&buffer).unwrap();
    assert_eq!(
        message.get_first(1).unwrap().as_string().as_deref(),
        Some("guru")
    );
    assert_eq!(message.get_first(2).unwrap().as_uint64(), Some(150));
    let sint = wire::decode::sint64(&[0x03]).unwrap().0;
    assert_eq!(sint, -2);
    let nested = message.get_first(4).unwrap().as_message().unwrap();
    assert_eq!(nested.get_first(1).unwrap().as_uint64(), Some(42));
    assert_eq!(message.encode(), buffer);
}

#[test]
fn packed_varints_share_one_tag() {
    let mut buffer = Vec::new();
    wire::encode::packed_varints(&[1, 300, 70000], 4, &mut buffer);
    let message = Message::decode(&buffer).unwrap();
    assert_eq!(message.get(4).len(), 1, "one length-delimited record");
    assert_eq!(message.packed_varints(4), vec![1, 300, 70000]);
}

#[test]
fn fixed_fields_and_floats_round_trip() {
    let mut buffer = Vec::new();
    wire::encode::fixed64(u64::MAX, 1, &mut buffer);
    wire::encode::fixed32(u32::MAX, 2, &mut buffer);
    wire::encode::float(1.5, 3, &mut buffer);
    wire::encode::double(-2.5, 4, &mut buffer);

    let message = Message::decode(&buffer).unwrap();
    assert_eq!(message.get_first(1).unwrap().as_fixed64(), Some(u64::MAX));
    assert_eq!(message.get_first(2).unwrap().as_fixed32(), Some(u32::MAX));
    let float_bits = message.get_first(3).unwrap().as_fixed32().unwrap();
    assert_eq!(f32::from_bits(float_bits), 1.5);
    let double_bits = message.get_first(4).unwrap().as_fixed64().unwrap();
    assert_eq!(f64::from_bits(double_bits), -2.5);
}

#[test]
fn truncated_buffers_fail_cleanly() {
    assert!(matches!(
        wire::decode::varint(&[0x96]),
        Err(wire::decode::DecodeError::Truncated)
    ));
    assert!(matches!(
        wire::decode::bytes(&[0x04, 0x01]),
        Err(wire::decode::DecodeError::LengthOutOfRange)
    ));
    assert!(matches!(
        wire::decode::tag(&[0x0F]),
        Err(wire::decode::DecodeError::UnknownWireType(7))
    ));
    assert!(wire::WireType::from_value(3).is_none());
    let (field, wire_type, _) = wire::decode::tag(&[0x08]).unwrap();
    assert_eq!(field, 1);
    assert_eq!(wire_type.value(), 0);
}

#[test]
fn zigzag_encode_helper_matches_decode() {
    for value in [-2i64, -1, 0, 1, 2, 64, -65] {
        let encoded = protobuf_guru::wire::zigzag_encode(value);
        let (decoded, rest) = protobuf_guru::wire::decode::zigzag(&encoded).unwrap();
        assert_eq!(decoded, value);
        assert!(rest.is_empty());
    }
}
