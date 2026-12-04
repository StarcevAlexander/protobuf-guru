# protobuf-guru

**Protobuf wire format for Rust** — varints, zigzag encoding, field tags, length-delimited payloads, fixed 32/64-bit fields, packed repeated varints and a dynamic `Message` that decodes any wire buffer by field number without a schema. Zero dependencies.

## Install

```toml
[dependencies]
protobuf-guru = "0.1"
```

## Encode and decode

```rust,ignore
use protobuf_guru::{wire, Message};

let mut buffer = Vec::new();
wire::encode::string("guru", 1, &mut buffer);
wire::encode::uint64(150, 2, &mut buffer);
wire::encode::sint64(-2, 3, &mut buffer);
wire::encode::packed_varints(&[1, 300, 70000], 4, &mut buffer);

let message = Message::decode(&buffer).unwrap();
assert_eq!(message.get_first(1).unwrap().as_string().as_deref(), Some("guru"));
assert_eq!(message.get_first(2).unwrap().as_uint64(), Some(150));
assert_eq!(message.packed_varints(4), vec![1, 300, 70000]);
assert_eq!(message.encode(), buffer);
```

## What is covered

- **Varints**: 7-bit little-endian groups with continuation bits, 10-byte cap, zigzag for signed sint32/sint64.
- **Tags**: `field << 3 | wire_type` with the four wire types (varint, 64-bit, length-delimited, 32-bit).
- **Payloads**: length-delimited strings/bytes/nested messages, little-endian fixed32/fixed64, IEEE-754 float/double via bits, packed varint fields.
- **Dynamic Message**: decode any buffer by field number, repeated fields accumulate in order, re-encode round-trips.
