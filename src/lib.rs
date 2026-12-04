//! Protobuf wire format for Rust: varints, zigzag encoding, field tags,
//! length-delimited payloads, fixed 32/64-bit fields, packed repeated
//! varints and a dynamic `Message` that decodes any wire buffer by field
//! number without a schema. Zero dependencies.
//!
//! ```rust,ignore
//! use protobuf_guru::{wire, Message};
//!
//! let mut buffer = Vec::new();
//! wire::encode::string("guru", 1, &mut buffer);
//! wire::encode::uint64(150, 2, &mut buffer);
//!
//! let message = Message::decode(&buffer).unwrap();
//! assert_eq!(message.get_first(1).unwrap().as_string().as_deref(), Some("guru"));
//! assert_eq!(message.get_first(2).unwrap().as_uint64(), Some(150));
//! assert_eq!(message.encode(), buffer);
//! ```

pub mod message;
pub mod wire;

pub use message::{FieldValue, Message};

/// Распаковывает zigzag-значение в знаковое; для тестов и отладки.
pub fn zigzag_of(value: u64) -> i64 {
    ((value >> 1) as i64) ^ -((value & 1) as i64)
}
