//! JSON whose floats `serde_json` reads back unchanged.
//!
//! `serde_json` writes the shortest digits that name a float, but without its
//! `float_roundtrip` feature it reads up to one in three of them as a
//! neighbouring float. That feature would slow every parse of the application,
//! so a float that would change is written with other digits here: the reader
//! rounds those to the right one.

use serde_json::ser::{CompactFormatter, Formatter};
use std::io::{self, Write};

/// Writes compact JSON; fails on a float for which it finds no such digits.
pub(super) struct ReadableFloats;

impl Formatter for ReadableFloats {
    fn write_f32<W: ?Sized + Write>(&mut self, writer: &mut W, value: f32) -> io::Result<()> {
        let mut shortest = Vec::with_capacity(16);
        CompactFormatter.write_f32(&mut shortest, value)?;
        match serde_json::from_slice::<f32>(&shortest) {
            Ok(read) if read.to_bits() == value.to_bits() => writer.write_all(&shortest),
            _ => self.write_f64(writer, value.into()),
        }
    }

    fn write_f64<W: ?Sized + Write>(&mut self, writer: &mut W, value: f64) -> io::Result<()> {
        let mut shortest = Vec::with_capacity(24);
        CompactFormatter.write_f64(&mut shortest, value)?;
        if reads_as(&shortest, value) {
            return writer.write_all(&shortest);
        }
        let digits = other_digits(value)
            .ok_or_else(|| io::Error::other("serde_json reads no text as this float"))?;
        writer.write_all(digits.as_bytes())
    }
}

fn reads_as(text: &[u8], value: f64) -> bool {
    serde_json::from_slice::<f64>(text).is_ok_and(|read| read.to_bits() == value.to_bits())
}

/// Other digits that are read as `value`: more of its own, which change what
/// the reader divides by, or those of the floats next to it.
fn other_digits(value: f64) -> Option<String> {
    let bits = value.to_bits();
    [bits, bits.wrapping_add(1), bits.wrapping_sub(1)]
        .into_iter()
        .map(f64::from_bits)
        .flat_map(|near| (16..20).map(move |digits| format!("{near:.digits$e}")))
        .find(|text| reads_as(text.as_bytes(), value))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use serde::Serialize;

    fn written<T: Serialize>(value: &T) -> Option<String> {
        let mut text = Vec::new();
        let mut serializer = serde_json::Serializer::with_formatter(&mut text, ReadableFloats);
        value.serialize(&mut serializer).ok()?;
        Some(String::from_utf8(text).unwrap())
    }

    /// Finite floats of every size, from a fixed sequence.
    fn floats() -> impl Iterator<Item = f64> {
        let mut state = 0x9E37_79B9_7F4A_7C15_u64;
        std::iter::repeat_with(move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            f64::from_bits(state)
        })
        .filter(|value| value.is_finite())
    }

    #[test]
    fn a_written_float_is_read_back_and_few_cannot_be_written() {
        let (mut changed, mut refused) = (0, 0);
        for value in floats().take(20_000) {
            let shortest = serde_json::to_string(&value).unwrap();
            changed += usize::from(!reads_as(shortest.as_bytes(), value));
            match written(&value) {
                Some(text) => assert!(reads_as(text.as_bytes(), value), "{text}"),
                None => refused += 1,
            }
        }
        // With `float_roundtrip` on, both are 0.
        assert!(refused <= changed / 20, "{refused} of {changed}");
    }

    #[test]
    fn a_float_that_is_read_back_keeps_its_shortest_digits() {
        assert_eq!(
            written(&(0.1_f64, -0.0_f64, 1e300_f64, 0.1_f32, 7)).unwrap(),
            "[0.1,-0.0,1e+300,0.1,7]"
        );
    }

    #[test]
    fn a_written_f32_is_read_back() {
        for value in floats().take(20_000) {
            #[allow(clippy::cast_possible_truncation)]
            let value = value as f32;
            if value.is_finite() {
                let text = written(&value).unwrap();
                let read: f32 = serde_json::from_str(&text).unwrap();
                assert_eq!(read.to_bits(), value.to_bits(), "{text}");
            }
        }
    }
}
