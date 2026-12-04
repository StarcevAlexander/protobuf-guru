//! A dynamic message: fields collected by number, decoded generically.
use crate::wire::{self, WireType};

/// One decoded field value.
#[derive(Debug, Clone, PartialEq)]
pub enum FieldValue {
    /// A varint field.
    Varint(u64),
    /// A 64-bit field (fixed64/double bits).
    Fixed64(u64),
    /// A length-delimited payload (string/bytes/nested message).
    Bytes(Vec<u8>),
    /// A 32-bit field (fixed32/float bits).
    Fixed32(u32),
}

impl FieldValue {
    /// The varint value, when this field is a varint.
    pub fn as_uint64(&self) -> Option<u64> {
        match self {
            FieldValue::Varint(value) => Some(*value),
            _ => None,
        }
    }

    /// The payload bytes, when this field is length-delimited.
    pub fn as_bytes(&self) -> Option<&[u8]> {
        match self {
            FieldValue::Bytes(payload) => Some(payload),
            _ => None,
        }
    }

    /// The payload as UTF-8, for string fields.
    pub fn as_string(&self) -> Option<String> {
        self.as_bytes()
            .and_then(|payload| String::from_utf8(payload.to_vec()).ok())
    }

    /// The raw 64 bits, for fixed64/double fields.
    pub fn as_fixed64(&self) -> Option<u64> {
        match self {
            FieldValue::Fixed64(value) => Some(*value),
            _ => None,
        }
    }

    /// The raw 32 bits, for fixed32/float fields.
    pub fn as_fixed32(&self) -> Option<u32> {
        match self {
            FieldValue::Fixed32(value) => Some(*value),
            _ => None,
        }
    }

    /// Recursively decodes a length-delimited payload as a nested message.
    pub fn as_message(&self) -> Option<Message> {
        Message::decode(self.as_bytes()?)
    }
}

/// A dynamically decoded protobuf message: field number → values in order
/// of appearance (repeated fields accumulate).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Message {
    fields: Vec<(u32, FieldValue)>,
}

impl Message {
    /// An empty message.
    pub fn new() -> Self {
        Self::default()
    }

    /// Decodes a full wire buffer into a dynamic message.
    pub fn decode(buffer: &[u8]) -> Option<Self> {
        let mut fields = Vec::new();
        let mut rest = buffer;
        while !rest.is_empty() {
            let (field, wire_type, payload) = wire::decode::tag(rest).ok()?;
            let value = match wire_type {
                WireType::Varint => {
                    let (value, tail) = wire::decode::varint(payload).ok()?;
                    rest = tail;
                    FieldValue::Varint(value)
                }
                WireType::Fixed64 => {
                    let (value, tail) = wire::decode::fixed64(payload).ok()?;
                    rest = tail;
                    FieldValue::Fixed64(value)
                }
                WireType::LengthDelimited => {
                    let (bytes, tail) = wire::decode::bytes(payload).ok()?;
                    rest = tail;
                    FieldValue::Bytes(bytes.to_vec())
                }
                WireType::Fixed32 => {
                    let (value, tail) = wire::decode::fixed32(payload).ok()?;
                    rest = tail;
                    FieldValue::Fixed32(value)
                }
            };
            fields.push((field, value));
        }
        Some(Self { fields })
    }

    /// Encodes the message back to wire format.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for (field, value) in &self.fields {
            match value {
                FieldValue::Varint(value) => wire::encode::uint64(*value, *field, &mut out),
                FieldValue::Fixed64(value) => wire::encode::fixed64(*value, *field, &mut out),
                FieldValue::Bytes(payload) => wire::encode::bytes(payload, *field, &mut out),
                FieldValue::Fixed32(value) => wire::encode::fixed32(*value, *field, &mut out),
            }
        }
        out
    }

    /// All values of one field number, in order.
    pub fn get(&self, field: u32) -> Vec<&FieldValue> {
        self.fields
            .iter()
            .filter(|(number, _)| number == &field)
            .map(|(_, value)| value)
            .collect()
    }

    /// The first value of one field number.
    pub fn get_first(&self, field: u32) -> Option<&FieldValue> {
        self.fields
            .iter()
            .find(|(number, _)| *number == field)
            .map(|(_, value)| value)
    }

    /// Adds a field, preserving wire order.
    pub fn add(&mut self, field: u32, value: FieldValue) {
        self.fields.push((field, value));
    }

    /// The number of stored records.
    pub fn len(&self) -> usize {
        self.fields.len()
    }

    /// Whether the message carries no fields.
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }

    /// Packed varints of one field, decoded into numbers.
    pub fn packed_varints(&self, field: u32) -> Vec<u64> {
        let mut out = Vec::new();
        for value in self.get(field) {
            if let FieldValue::Bytes(payload) = value {
                let mut rest = payload.as_slice();
                while !rest.is_empty() {
                    if let Ok((value, tail)) = wire::decode::varint(rest) {
                        out.push(value);
                        rest = tail;
                    } else {
                        break;
                    }
                }
            }
        }
        out
    }
}

impl Message {
    /// Все записи полей в порядке следования.
    pub fn fields(&self) -> &[(u32, FieldValue)] {
        &self.fields
    }
}
