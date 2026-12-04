//! Protobuf wire format: varints, zigzag, tags, length-delimited payloads
//! and 64/32-bit fixed fields.

/// Wire types as defined by the protobuf encoding spec.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireType {
    /// Varint (int32, int64, uint32, uint64, sint, bool, enum).
    Varint,
    /// 64-bit fixed (fixed64, sfixed64, double).
    Fixed64,
    /// Length-delimited (string, bytes, embedded messages, packed).
    LengthDelimited,
    /// 32-bit fixed (fixed32, sfixed32, float).
    Fixed32,
}

impl WireType {
    /// The numeric tag value.
    pub fn value(&self) -> u8 {
        match self {
            WireType::Varint => 0,
            WireType::Fixed64 => 1,
            WireType::LengthDelimited => 2,
            WireType::Fixed32 => 5,
        }
    }

    /// Builds a wire type from the low three bits of a tag.
    pub fn from_value(value: u8) -> Option<Self> {
        match value {
            0 => Some(WireType::Varint),
            1 => Some(WireType::Fixed64),
            2 => Some(WireType::LengthDelimited),
            5 => Some(WireType::Fixed32),
            _ => None,
        }
    }
}

/// Encoding helpers.
pub mod encode {
    /// Appends an unsigned varint to `out`.
    pub fn varint(value: u64, out: &mut Vec<u8>) {
        let mut value = value;
        loop {
            let byte = (value & 0x7f) as u8;
            value >>= 7;
            if value == 0 {
                out.push(byte);
                break;
            }
            out.push(byte | 0x80);
        }
    }

    /// Appends a signed integer as zigzag varint (sint32/sint64).
    pub fn zigzag(value: i64, out: &mut Vec<u8>) {
        let zigzagged = ((value << 1) ^ (value >> 63)) as u64;
        varint(zigzagged, out);
    }

    /// Appends a tag: `field_number << 3 | wire_type`.
    pub fn tag(field: u32, wire_type: u8, out: &mut Vec<u8>) {
        varint(((field as u64) << 3) | wire_type as u64, out);
    }

    /// Appends a length-delimited payload.
    pub fn bytes(payload: &[u8], field: u32, out: &mut Vec<u8>) {
        tag(field, 2, out);
        varint(payload.len() as u64, out);
        out.extend_from_slice(payload);
    }

    /// Appends a string field.
    pub fn string(value: &str, field: u32, out: &mut Vec<u8>) {
        bytes(value.as_bytes(), field, out);
    }

    /// Appends a varint field.
    pub fn uint64(value: u64, field: u32, out: &mut Vec<u8>) {
        tag(field, 0, out);
        varint(value, out);
    }

    /// Appends a bool field.
    pub fn bool(value: bool, field: u32, out: &mut Vec<u8>) {
        uint64(value as u64, field, out);
    }

    /// Appends a sint field with zigzag.
    pub fn sint64(value: i64, field: u32, out: &mut Vec<u8>) {
        tag(field, 0, out);
        zigzag(value, out);
    }

    /// Appends a little-endian fixed64.
    pub fn fixed64(value: u64, field: u32, out: &mut Vec<u8>) {
        tag(field, 1, out);
        out.extend_from_slice(&value.to_le_bytes());
    }

    /// Appends a little-endian fixed32.
    pub fn fixed32(value: u32, field: u32, out: &mut Vec<u8>) {
        tag(field, 5, out);
        out.extend_from_slice(&value.to_le_bytes());
    }

    /// Appends an IEEE-754 float.
    pub fn float(value: f32, field: u32, out: &mut Vec<u8>) {
        fixed32(value.to_bits(), field, out);
    }

    /// Appends an IEEE-754 double.
    pub fn double(value: f64, field: u32, out: &mut Vec<u8>) {
        fixed64(value.to_bits(), field, out);
    }

    /// Appends packed varints under one length-delimited tag.
    pub fn packed_varints(values: &[u64], field: u32, out: &mut Vec<u8>) {
        let mut payload = Vec::new();
        for value in values {
            varint(*value, &mut payload);
        }
        bytes(&payload, field, out);
    }
}

/// Decoding helpers; every read advances the cursor.
pub mod decode {
    use super::WireType;

    /// A decode failure.
    #[derive(Debug, Clone, PartialEq)]
    pub enum DecodeError {
        /// The buffer ended mid-field.
        Truncated,
        /// A varint exceeded 10 bytes.
        VarintTooLong,
        /// A wire type is not one of the four defined values.
        UnknownWireType(u8),
        /// A length-delimited field claimed more bytes than remain.
        LengthOutOfRange,
        /// A fixed-width read ran past the buffer.
        NotEnoughBytes,
    }

    /// Reads an unsigned varint from the front of `buffer`.
    pub fn varint(buffer: &[u8]) -> Result<(u64, &[u8]), DecodeError> {
        let mut value = 0u64;
        let mut shift = 0u32;
        for (index, byte) in buffer.iter().enumerate() {
            if index >= 10 {
                return Err(DecodeError::VarintTooLong);
            }
            value |= ((byte & 0x7f) as u64) << shift;
            if byte & 0x80 == 0 {
                return Ok((value, &buffer[index + 1..]));
            }
            shift += 7;
        }
        Err(DecodeError::Truncated)
    }

    /// Reads a zigzag-encoded signed varint.
    pub fn zigzag(buffer: &[u8]) -> Result<(i64, &[u8]), DecodeError> {
        let (zigzagged, rest) = varint(buffer)?;
        let value = ((zigzagged >> 1) as i64) ^ -((zigzagged & 1) as i64);
        Ok((value, rest))
    }

    /// Splits one record into `(field, wire_type, payload_range_start)`,
    /// returning the tag pieces and the remaining buffer.
    pub fn tag(buffer: &[u8]) -> Result<(u32, WireType, &[u8]), DecodeError> {
        let (tag_value, rest) = varint(buffer)?;
        let field = (tag_value >> 3) as u32;
        let wire_bits = (tag_value & 0x07) as u8;
        let wire_type =
            WireType::from_value(wire_bits).ok_or(DecodeError::UnknownWireType(wire_bits))?;
        Ok((field, wire_type, rest))
    }

    /// Reads a length-delimited payload.
    pub fn bytes(buffer: &[u8]) -> Result<(&[u8], &[u8]), DecodeError> {
        let (length, rest) = varint(buffer)?;
        let length = length as usize;
        if rest.len() < length {
            return Err(DecodeError::LengthOutOfRange);
        }
        Ok((&rest[..length], &rest[length..]))
    }

    /// Reads a little-endian fixed64.
    pub fn fixed64(buffer: &[u8]) -> Result<(u64, &[u8]), DecodeError> {
        if buffer.len() < 8 {
            return Err(DecodeError::NotEnoughBytes);
        }
        let value = u64::from_le_bytes(buffer[..8].try_into().expect("8 bytes checked"));
        Ok((value, &buffer[8..]))
    }

    /// Reads a little-endian fixed32.
    pub fn fixed32(buffer: &[u8]) -> Result<(u32, &[u8]), DecodeError> {
        if buffer.len() < 4 {
            return Err(DecodeError::NotEnoughBytes);
        }
        let value = u32::from_le_bytes(buffer[..4].try_into().expect("4 bytes checked"));
        Ok((value, &buffer[4..]))
    }

    /// Reads a signed zigzag varint as i64; pairs with `encode::zigzag`.
    pub fn sint64(buffer: &[u8]) -> Result<(i64, &[u8]), DecodeError> {
        zigzag(buffer)
    }
}

/// Декодирует zigzag-значение без продвижения буфера; для тестов.
pub fn zigzag_of(value: u64) -> i64 {
    ((value >> 1) as i64) ^ -((value & 1) as i64)
}

/// Кодирует знаковое значение в zigzag varint-байты; публичная пара к
/// `decode::zigzag`.
pub fn zigzag_encode(value: i64) -> Vec<u8> {
    let mut out = Vec::new();
    encode::zigzag(value, &mut out);
    out
}
