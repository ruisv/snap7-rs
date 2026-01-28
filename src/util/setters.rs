//! Setter Functions for Writing S7 Data Types
//!
//! This module provides functions to write various data types to byte arrays
//! for PLC communication.

use byteorder::{BigEndian, ByteOrder};
use chrono::NaiveDate;

use super::int_to_bcd;

// =============================================================================
// Boolean and Bit Operations
// =============================================================================

/// Sets a boolean value in a byte array at the specified bit position.
///
/// # Arguments
///
/// * `data` - The byte array to modify.
/// * `byte_index` - Byte offset within the array.
/// * `bit_index` - Bit position within the byte (0-7).
/// * `value` - The boolean value to set.
///
/// # Returns
///
/// A reference to the modified data.
///
/// # Example
///
/// ```
/// use snap7_rs::util::set_bool;
///
/// let mut data = vec![0x00];
/// set_bool(&mut data, 0, 2, true);
/// assert_eq!(data[0], 0b00000100);
/// ```
pub fn set_bool(data: &mut [u8], byte_index: usize, bit_index: u8, value: bool) -> &mut [u8] {
    if byte_index >= data.len() || bit_index > 7 {
        return data;
    }

    if value {
        data[byte_index] |= 1 << bit_index;
    } else {
        data[byte_index] &= !(1 << bit_index);
    }

    data
}

// =============================================================================
// Integer Types
// =============================================================================

/// Sets an unsigned 8-bit integer (USINT) in the byte array.
pub fn set_usint(data: &mut [u8], byte_index: usize, value: u8) -> &mut [u8] {
    if byte_index < data.len() {
        data[byte_index] = value;
    }
    data
}

/// Sets a signed 8-bit integer (SINT) in the byte array.
pub fn set_sint(data: &mut [u8], byte_index: usize, value: i8) -> &mut [u8] {
    if byte_index < data.len() {
        data[byte_index] = value as u8;
    }
    data
}

/// Sets an unsigned 8-bit byte in the byte array.
pub fn set_byte(data: &mut [u8], byte_index: usize, value: u8) -> &mut [u8] {
    set_usint(data, byte_index, value)
}

/// Sets an unsigned 16-bit integer (UINT) in the byte array (big-endian).
pub fn set_uint(data: &mut [u8], byte_index: usize, value: u16) -> &mut [u8] {
    if byte_index + 2 <= data.len() {
        BigEndian::write_u16(&mut data[byte_index..byte_index + 2], value);
    }
    data
}

/// Sets a signed 16-bit integer (INT) in the byte array (big-endian).
pub fn set_int(data: &mut [u8], byte_index: usize, value: i16) -> &mut [u8] {
    if byte_index + 2 <= data.len() {
        BigEndian::write_i16(&mut data[byte_index..byte_index + 2], value);
    }
    data
}

/// Sets an unsigned 16-bit word in the byte array (big-endian).
pub fn set_word(data: &mut [u8], byte_index: usize, value: u16) -> &mut [u8] {
    set_uint(data, byte_index, value)
}

/// Sets an unsigned 32-bit integer (UDINT) in the byte array (big-endian).
pub fn set_udint(data: &mut [u8], byte_index: usize, value: u32) -> &mut [u8] {
    if byte_index + 4 <= data.len() {
        BigEndian::write_u32(&mut data[byte_index..byte_index + 4], value);
    }
    data
}

/// Sets a signed 32-bit integer (DINT) in the byte array (big-endian).
pub fn set_dint(data: &mut [u8], byte_index: usize, value: i32) -> &mut [u8] {
    if byte_index + 4 <= data.len() {
        BigEndian::write_i32(&mut data[byte_index..byte_index + 4], value);
    }
    data
}

/// Sets an unsigned 32-bit double word in the byte array (big-endian).
pub fn set_dword(data: &mut [u8], byte_index: usize, value: u32) -> &mut [u8] {
    set_udint(data, byte_index, value)
}

/// Sets an unsigned 64-bit integer (ULINT) in the byte array (big-endian).
pub fn set_ulint(data: &mut [u8], byte_index: usize, value: u64) -> &mut [u8] {
    if byte_index + 8 <= data.len() {
        BigEndian::write_u64(&mut data[byte_index..byte_index + 8], value);
    }
    data
}

/// Sets a signed 64-bit integer (LINT) in the byte array (big-endian).
pub fn set_lint(data: &mut [u8], byte_index: usize, value: i64) -> &mut [u8] {
    if byte_index + 8 <= data.len() {
        BigEndian::write_i64(&mut data[byte_index..byte_index + 8], value);
    }
    data
}

// =============================================================================
// Floating Point Types
// =============================================================================

/// Sets a 32-bit floating point (REAL) in the byte array (big-endian).
///
/// # Example
///
/// ```
/// use snap7_rs::util::set_real;
///
/// let mut data = vec![0u8; 4];
/// set_real(&mut data, 0, 42.0);
/// assert_eq!(data, vec![0x42, 0x28, 0x00, 0x00]);
/// ```
pub fn set_real(data: &mut [u8], byte_index: usize, value: f32) -> &mut [u8] {
    if byte_index + 4 <= data.len() {
        BigEndian::write_f32(&mut data[byte_index..byte_index + 4], value);
    }
    data
}

/// Sets a 64-bit floating point (LREAL) in the byte array (big-endian).
pub fn set_lreal(data: &mut [u8], byte_index: usize, value: f64) -> &mut [u8] {
    if byte_index + 8 <= data.len() {
        BigEndian::write_f64(&mut data[byte_index..byte_index + 8], value);
    }
    data
}

// =============================================================================
// Character and String Types
// =============================================================================

/// Sets a single character in the byte array.
pub fn set_char(data: &mut [u8], byte_index: usize, value: char) -> &mut [u8] {
    if byte_index < data.len() && value.is_ascii() {
        data[byte_index] = value as u8;
    }
    data
}

/// Sets a wide character (2 bytes) in the byte array.
pub fn set_wchar(data: &mut [u8], byte_index: usize, value: char) -> &mut [u8] {
    if byte_index + 2 <= data.len() {
        BigEndian::write_u16(&mut data[byte_index..byte_index + 2], value as u16);
    }
    data
}

/// Sets a fixed-length string in the byte array.
///
/// # Arguments
///
/// * `data` - The byte array to modify.
/// * `byte_index` - Byte offset.
/// * `value` - The string value.
/// * `max_length` - Maximum length of the string.
///
/// # Example
///
/// ```
/// use snap7_rs::util::set_fstring;
///
/// let mut data = vec![0u8; 10];
/// set_fstring(&mut data, 0, "Hello", 10);
/// assert_eq!(&data[..5], b"Hello");
/// ```
pub fn set_fstring(data: &mut [u8], byte_index: usize, value: &str, max_length: usize) {
    if byte_index >= data.len() {
        return;
    }

    let bytes = value.as_bytes();
    let copy_len = std::cmp::min(bytes.len(), max_length);
    let copy_len = std::cmp::min(copy_len, data.len() - byte_index);

    data[byte_index..byte_index + copy_len].copy_from_slice(&bytes[..copy_len]);

    // Pad with spaces or nulls
    for i in copy_len..std::cmp::min(max_length, data.len() - byte_index) {
        data[byte_index + i] = 0;
    }
}

/// Sets an S7 string in the byte array.
///
/// S7 strings have the format:
/// - Byte 0: Maximum length
/// - Byte 1: Actual length
/// - Bytes 2+: String data
///
/// # Example
///
/// ```
/// use snap7_rs::util::set_string;
///
/// let mut data = vec![0u8; 12];
/// set_string(&mut data, 0, "Hello", 10);
/// assert_eq!(data[0], 10);  // Max length
/// assert_eq!(data[1], 5);   // Actual length
/// assert_eq!(&data[2..7], b"Hello");
/// ```
pub fn set_string(data: &mut [u8], byte_index: usize, value: &str, max_length: usize) {
    if byte_index + 2 > data.len() {
        return;
    }

    let max_len = std::cmp::min(max_length, 254) as u8;
    let bytes = value.as_bytes();
    let actual_len = std::cmp::min(bytes.len(), max_len as usize);
    let actual_len = std::cmp::min(actual_len, data.len() - byte_index - 2);

    data[byte_index] = max_len;
    data[byte_index + 1] = actual_len as u8;

    if actual_len > 0 {
        data[byte_index + 2..byte_index + 2 + actual_len].copy_from_slice(&bytes[..actual_len]);
    }
}

/// Sets an S7 wide string (WSTRING) in the byte array.
///
/// WSTRINGs use 2 bytes per character plus a 4-byte header.
pub fn set_wstring(data: &mut [u8], byte_index: usize, value: &str, max_length: usize) {
    if byte_index + 4 > data.len() {
        return;
    }

    let chars: Vec<char> = value.chars().collect();
    let max_chars = std::cmp::min(max_length, (data.len() - byte_index - 4) / 2);
    let actual_chars = std::cmp::min(chars.len(), max_chars);

    BigEndian::write_u16(&mut data[byte_index..byte_index + 2], max_chars as u16);
    BigEndian::write_u16(
        &mut data[byte_index + 2..byte_index + 4],
        actual_chars as u16,
    );

    for (i, &c) in chars.iter().take(actual_chars).enumerate() {
        let offset = byte_index + 4 + i * 2;
        if offset + 2 <= data.len() {
            BigEndian::write_u16(&mut data[offset..offset + 2], c as u16);
        }
    }
}

// =============================================================================
// Time and Date Types
// =============================================================================

/// Sets a TIME value in the byte array.
///
/// TIME is stored as a 32-bit signed integer in milliseconds.
pub fn set_time<'a>(data: &'a mut [u8], byte_index: usize, value_str: &str) -> &'a mut [u8] {
    // Parse time string like "T#5m30s" or milliseconds
    let ms = parse_time_string(value_str);
    set_dint(data, byte_index, ms)
}

/// Parses a time string to milliseconds.
fn parse_time_string(value: &str) -> i32 {
    // Simple parser for time values
    // Supports formats like: "T#5m30s", "5000", etc.
    if let Ok(ms) = value.parse::<i32>() {
        return ms;
    }

    let mut total_ms = 0i32;
    let cleaned = value.trim().to_uppercase().replace("T#", "");

    let mut num_str = String::new();
    for c in cleaned.chars() {
        if c.is_ascii_digit() {
            num_str.push(c);
        } else if !num_str.is_empty() {
            if let Ok(num) = num_str.parse::<i32>() {
                match c {
                    'D' => total_ms += num * 86400000, // Days
                    'H' => total_ms += num * 3600000,  // Hours
                    'M' => total_ms += num * 60000,    // Minutes
                    'S' => total_ms += num * 1000,     // Seconds
                    _ => total_ms += num,              // Assume milliseconds
                }
            }
            num_str.clear();
        }
    }

    // Handle trailing number (assumed milliseconds)
    if !num_str.is_empty() {
        if let Ok(num) = num_str.parse::<i32>() {
            total_ms += num;
        }
    }

    total_ms
}

/// Sets a DATE value in the byte array.
///
/// DATE is stored as days since 1990-01-01.
pub fn set_date(data: &mut [u8], byte_index: usize, date: NaiveDate) -> &mut [u8] {
    if let Some(base) = NaiveDate::from_ymd_opt(1990, 1, 1) {
        let days = (date - base).num_days() as u16;
        set_uint(data, byte_index, days)
    } else {
        data
    }
}

/// Sets a TIME_OF_DAY value in the byte array.
///
/// TIME_OF_DAY is stored as milliseconds since midnight.
pub fn set_tod(data: &mut [u8], byte_index: usize, hours: u32, minutes: u32, seconds: u32, ms: u32) -> &mut [u8] {
    let total_ms = hours * 3600000 + minutes * 60000 + seconds * 1000 + ms;
    set_dword(data, byte_index, total_ms)
}

/// Sets a DATE_AND_TIME value in the byte array.
///
/// Writes BCD-encoded datetime.
pub fn set_dt(
    data: &mut [u8],
    byte_index: usize,
    year: i32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
    ms: u32,
    weekday: u8,
) -> &mut [u8] {
    if byte_index + 8 > data.len() {
        return data;
    }

    let year_short = if year >= 2000 {
        (year - 2000) as u8
    } else {
        (year - 1900) as u8
    };

    data[byte_index] = int_to_bcd(year_short);
    data[byte_index + 1] = int_to_bcd(month as u8);
    data[byte_index + 2] = int_to_bcd(day as u8);
    data[byte_index + 3] = int_to_bcd(hour as u8);
    data[byte_index + 4] = int_to_bcd(minute as u8);
    data[byte_index + 5] = int_to_bcd(second as u8);

    // Milliseconds: BCD in high byte, weekday in low nibble of low byte
    let ms_hundreds = (ms / 10) as u8;
    let ms_tens = (((ms % 10) as u8) << 4) | (weekday & 0x0F);
    data[byte_index + 6] = int_to_bcd(ms_hundreds);
    data[byte_index + 7] = ms_tens;

    data
}

/// Sets a DTL (Date and Time Long) value in the byte array.
pub fn set_dtl(
    data: &mut [u8],
    byte_index: usize,
    year: u16,
    month: u8,
    day: u8,
    weekday: u8,
    hour: u8,
    minute: u8,
    second: u8,
    nanoseconds: u32,
) -> &mut [u8] {
    if byte_index + 12 > data.len() {
        return data;
    }

    BigEndian::write_u16(&mut data[byte_index..byte_index + 2], year);
    data[byte_index + 2] = month;
    data[byte_index + 3] = day;
    data[byte_index + 4] = weekday;
    data[byte_index + 5] = hour;
    data[byte_index + 6] = minute;
    data[byte_index + 7] = second;
    BigEndian::write_u32(&mut data[byte_index + 8..byte_index + 12], nanoseconds);

    data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_set_bool() {
        let mut data = vec![0x00];
        set_bool(&mut data, 0, 2, true);
        assert_eq!(data[0], 0b00000100);

        set_bool(&mut data, 0, 2, false);
        assert_eq!(data[0], 0b00000000);
    }

    #[test]
    fn test_set_integers() {
        let mut data = vec![0u8; 4];
        set_byte(&mut data, 0, 0x12);
        assert_eq!(data[0], 0x12);

        set_uint(&mut data, 0, 0x1234);
        assert_eq!(&data[0..2], &[0x12, 0x34]);

        set_dword(&mut data, 0, 0x12345678);
        assert_eq!(data, vec![0x12, 0x34, 0x56, 0x78]);
    }

    #[test]
    fn test_set_real() {
        let mut data = vec![0u8; 4];
        set_real(&mut data, 0, 42.0);
        assert_eq!(data, vec![0x42, 0x28, 0x00, 0x00]);
    }

    #[test]
    fn test_set_string() {
        let mut data = vec![0u8; 12];
        set_string(&mut data, 0, "Hello", 10);
        assert_eq!(data[0], 10);
        assert_eq!(data[1], 5);
        assert_eq!(&data[2..7], b"Hello");
    }

    #[test]
    fn test_parse_time_string() {
        assert_eq!(parse_time_string("1000"), 1000);
        assert_eq!(parse_time_string("T#5S"), 5000);
        assert_eq!(parse_time_string("T#1M30S"), 90000);
    }

    #[test]
    fn test_set_date() {
        let mut data = vec![0u8; 2];
        let date = NaiveDate::from_ymd_opt(1990, 1, 1).unwrap();
        set_date(&mut data, 0, date);
        assert_eq!(data, vec![0x00, 0x00]);
    }
}
