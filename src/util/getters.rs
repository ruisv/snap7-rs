//! Getter Functions for Reading S7 Data Types
//!
//! This module provides functions to read various data types from byte arrays
//! containing PLC data.

use byteorder::{BigEndian, ByteOrder};
use chrono::{NaiveDate, NaiveDateTime, NaiveTime};

use super::bcd_to_int;

// =============================================================================
// Boolean and Bit Operations
// =============================================================================

/// Gets a boolean value from a byte array at the specified bit position.
///
/// # Arguments
///
/// * `data` - The byte array.
/// * `byte_index` - Byte offset within the array.
/// * `bit_index` - Bit position within the byte (0-7).
///
/// # Returns
///
/// `true` if the bit is set, `false` otherwise.
///
/// # Panics
///
/// Panics if byte_index is out of bounds.
///
/// # Example
///
/// ```
/// use snap7_rs::util::get_bool;
///
/// let data = vec![0b00000101, 0x00];
/// assert!(get_bool(&data, 0, 0));  // Bit 0 is set
/// assert!(!get_bool(&data, 0, 1)); // Bit 1 is not set
/// assert!(get_bool(&data, 0, 2));  // Bit 2 is set
/// ```
pub fn get_bool(data: &[u8], byte_index: usize, bit_index: u8) -> bool {
    if byte_index >= data.len() {
        return false;
    }
    (data[byte_index] >> bit_index) & 1 == 1
}

// =============================================================================
// Integer Types
// =============================================================================

/// Gets an unsigned 8-bit integer (USINT) from the byte array.
///
/// # Arguments
///
/// * `data` - The byte array.
/// * `byte_index` - Byte offset.
///
/// # Example
///
/// ```
/// use snap7_rs::util::get_usint;
///
/// let data = vec![0x42, 0x00];
/// assert_eq!(get_usint(&data, 0), 66);
/// ```
pub fn get_usint(data: &[u8], byte_index: usize) -> u8 {
    if byte_index >= data.len() {
        return 0;
    }
    data[byte_index]
}

/// Gets a signed 8-bit integer (SINT) from the byte array.
pub fn get_sint(data: &[u8], byte_index: usize) -> i8 {
    if byte_index >= data.len() {
        return 0;
    }
    data[byte_index] as i8
}

/// Gets an unsigned 8-bit byte from the byte array.
///
/// Alias for get_usint.
pub fn get_byte(data: &[u8], byte_index: usize) -> u8 {
    get_usint(data, byte_index)
}

/// Gets an unsigned 16-bit integer (UINT) from the byte array (big-endian).
///
/// # Arguments
///
/// * `data` - The byte array.
/// * `byte_index` - Byte offset.
pub fn get_uint(data: &[u8], byte_index: usize) -> u16 {
    if byte_index + 2 > data.len() {
        return 0;
    }
    BigEndian::read_u16(&data[byte_index..byte_index + 2])
}

/// Gets a signed 16-bit integer (INT) from the byte array (big-endian).
pub fn get_int(data: &[u8], byte_index: usize) -> i16 {
    if byte_index + 2 > data.len() {
        return 0;
    }
    BigEndian::read_i16(&data[byte_index..byte_index + 2])
}

/// Gets an unsigned 16-bit word from the byte array (big-endian).
///
/// Alias for get_uint.
pub fn get_word(data: &[u8], byte_index: usize) -> u16 {
    get_uint(data, byte_index)
}

/// Gets an unsigned 32-bit integer (UDINT) from the byte array (big-endian).
pub fn get_udint(data: &[u8], byte_index: usize) -> u32 {
    if byte_index + 4 > data.len() {
        return 0;
    }
    BigEndian::read_u32(&data[byte_index..byte_index + 4])
}

/// Gets a signed 32-bit integer (DINT) from the byte array (big-endian).
pub fn get_dint(data: &[u8], byte_index: usize) -> i32 {
    if byte_index + 4 > data.len() {
        return 0;
    }
    BigEndian::read_i32(&data[byte_index..byte_index + 4])
}

/// Gets an unsigned 32-bit double word from the byte array (big-endian).
///
/// Alias for get_udint.
pub fn get_dword(data: &[u8], byte_index: usize) -> u32 {
    get_udint(data, byte_index)
}

/// Gets an unsigned 64-bit integer (ULINT) from the byte array (big-endian).
pub fn get_ulint(data: &[u8], byte_index: usize) -> u64 {
    if byte_index + 8 > data.len() {
        return 0;
    }
    BigEndian::read_u64(&data[byte_index..byte_index + 8])
}

/// Gets a signed 64-bit integer (LINT) from the byte array (big-endian).
pub fn get_lint(data: &[u8], byte_index: usize) -> i64 {
    if byte_index + 8 > data.len() {
        return 0;
    }
    BigEndian::read_i64(&data[byte_index..byte_index + 8])
}

// =============================================================================
// Floating Point Types
// =============================================================================

/// Gets a 32-bit floating point (REAL) from the byte array (big-endian).
///
/// # Example
///
/// ```
/// use snap7_rs::util::get_real;
///
/// let data = vec![0x42, 0x28, 0x00, 0x00]; // 42.0 in IEEE 754
/// let value = get_real(&data, 0);
/// assert!((value - 42.0).abs() < 0.001);
/// ```
pub fn get_real(data: &[u8], byte_index: usize) -> f32 {
    if byte_index + 4 > data.len() {
        return 0.0;
    }
    BigEndian::read_f32(&data[byte_index..byte_index + 4])
}

/// Gets a 64-bit floating point (LREAL) from the byte array (big-endian).
pub fn get_lreal(data: &[u8], byte_index: usize) -> f64 {
    if byte_index + 8 > data.len() {
        return 0.0;
    }
    BigEndian::read_f64(&data[byte_index..byte_index + 8])
}

// =============================================================================
// Character and String Types
// =============================================================================

/// Gets a single character from the byte array.
pub fn get_char(data: &[u8], byte_index: usize) -> char {
    if byte_index >= data.len() {
        return '\0';
    }
    data[byte_index] as char
}

/// Gets a wide character (2 bytes) from the byte array.
pub fn get_wchar(data: &[u8], byte_index: usize) -> char {
    if byte_index + 2 > data.len() {
        return '\0';
    }
    let code = BigEndian::read_u16(&data[byte_index..byte_index + 2]);
    char::from_u32(code as u32).unwrap_or('\0')
}

/// Gets a fixed-length string from the byte array.
///
/// # Arguments
///
/// * `data` - The byte array.
/// * `byte_index` - Byte offset.
/// * `max_length` - Maximum length of the string.
///
/// # Example
///
/// ```
/// use snap7_rs::util::get_fstring;
///
/// let data = b"Hello\0\0\0World";
/// let s = get_fstring(data, 0, 5);
/// assert_eq!(s, "Hello");
/// ```
pub fn get_fstring(data: &[u8], byte_index: usize, max_length: usize) -> String {
    if byte_index >= data.len() {
        return String::new();
    }

    let end = std::cmp::min(byte_index + max_length, data.len());
    let slice = &data[byte_index..end];

    // Find null terminator or use full length
    let len = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());

    String::from_utf8_lossy(&slice[..len]).into_owned()
}

/// Gets an S7 string from the byte array.
///
/// S7 strings have the format:
/// - Byte 0: Maximum length
/// - Byte 1: Actual length
/// - Bytes 2+: String data
///
/// # Example
///
/// ```
/// use snap7_rs::util::get_string;
///
/// let data = vec![10, 5, b'H', b'e', b'l', b'l', b'o', 0, 0, 0, 0, 0];
/// let s = get_string(&data, 0);
/// assert_eq!(s, "Hello");
/// ```
pub fn get_string(data: &[u8], byte_index: usize) -> String {
    if byte_index + 2 > data.len() {
        return String::new();
    }

    let _max_len = data[byte_index];
    let actual_len = data[byte_index + 1] as usize;

    let start = byte_index + 2;
    let end = std::cmp::min(start + actual_len, data.len());

    if start >= data.len() {
        return String::new();
    }

    String::from_utf8_lossy(&data[start..end]).into_owned()
}

/// Gets an S7 wide string (WSTRING) from the byte array.
///
/// WSTRINGs use 2 bytes per character plus a 4-byte header:
/// - Bytes 0-1: Maximum length (in chars)
/// - Bytes 2-3: Actual length (in chars)
/// - Bytes 4+: String data (2 bytes per char)
pub fn get_wstring(data: &[u8], byte_index: usize) -> String {
    if byte_index + 4 > data.len() {
        return String::new();
    }

    let _max_len = BigEndian::read_u16(&data[byte_index..byte_index + 2]);
    let actual_len = BigEndian::read_u16(&data[byte_index + 2..byte_index + 4]) as usize;

    let start = byte_index + 4;
    let byte_len = actual_len * 2;
    let end = std::cmp::min(start + byte_len, data.len());

    if start >= data.len() || end <= start {
        return String::new();
    }

    let mut result = String::with_capacity(actual_len);
    let mut i = start;
    while i + 1 < end {
        let code = BigEndian::read_u16(&data[i..i + 2]);
        if let Some(c) = char::from_u32(code as u32) {
            if c == '\0' {
                break;
            }
            result.push(c);
        }
        i += 2;
    }

    result
}

// =============================================================================
// Time and Date Types
// =============================================================================

/// Gets a TIME value from the byte array.
///
/// TIME is stored as a 32-bit signed integer in milliseconds.
pub fn get_time(data: &[u8], byte_index: usize) -> i32 {
    get_dint(data, byte_index)
}

/// Gets a DATE value from the byte array.
///
/// DATE is stored as days since 1990-01-01.
pub fn get_date(data: &[u8], byte_index: usize) -> Option<NaiveDate> {
    if byte_index + 2 > data.len() {
        return None;
    }

    let days = BigEndian::read_u16(&data[byte_index..byte_index + 2]) as i64;
    let base = NaiveDate::from_ymd_opt(1990, 1, 1)?;
    base.checked_add_signed(chrono::Duration::try_days(days)?)
}

/// Gets a TIME_OF_DAY value from the byte array.
///
/// TIME_OF_DAY is stored as milliseconds since midnight.
pub fn get_tod(data: &[u8], byte_index: usize) -> Option<NaiveTime> {
    if byte_index + 4 > data.len() {
        return None;
    }

    let ms = BigEndian::read_u32(&data[byte_index..byte_index + 4]);
    let total_seconds = (ms / 1000) as u32;
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;
    let nanos = (ms % 1000) * 1_000_000;

    NaiveTime::from_hms_nano_opt(hours, minutes, seconds, nanos)
}

/// Gets a DATE_AND_TIME value from the byte array.
///
/// DATE_AND_TIME is stored as BCD-encoded:
/// - Byte 0: Year (00-99)
/// - Byte 1: Month (01-12)
/// - Byte 2: Day (01-31)
/// - Byte 3: Hour (00-23)
/// - Byte 4: Minute (00-59)
/// - Byte 5: Second (00-59)
/// - Bytes 6-7: Milliseconds (000-999) + day of week
pub fn get_dt(data: &[u8], byte_index: usize) -> Option<NaiveDateTime> {
    if byte_index + 8 > data.len() {
        return None;
    }

    let year_bcd = data[byte_index];
    let month_bcd = data[byte_index + 1];
    let day_bcd = data[byte_index + 2];
    let hour_bcd = data[byte_index + 3];
    let minute_bcd = data[byte_index + 4];
    let second_bcd = data[byte_index + 5];
    let ms_high = data[byte_index + 6];
    let ms_low = data[byte_index + 7];

    let year = bcd_to_int(year_bcd) as i32;
    let year = if year >= 90 { 1900 + year } else { 2000 + year };
    let month = bcd_to_int(month_bcd) as u32;
    let day = bcd_to_int(day_bcd) as u32;
    let hour = bcd_to_int(hour_bcd) as u32;
    let minute = bcd_to_int(minute_bcd) as u32;
    let second = bcd_to_int(second_bcd) as u32;

    // Milliseconds: high byte is BCD (0-9), low nibble of low byte is day of week
    let ms = (bcd_to_int(ms_high) as u32) * 10 + ((ms_low >> 4) as u32);

    let date = NaiveDate::from_ymd_opt(year, month, day)?;
    let time = NaiveTime::from_hms_milli_opt(hour, minute, second, ms)?;

    Some(NaiveDateTime::new(date, time))
}

/// Gets a DTL (Date and Time Long) value from the byte array.
///
/// DTL is a 12-byte structure:
/// - Bytes 0-1: Year (uint16)
/// - Byte 2: Month (1-12)
/// - Byte 3: Day (1-31)
/// - Byte 4: Weekday (1-7, Sunday=1)
/// - Byte 5: Hour (0-23)
/// - Byte 6: Minute (0-59)
/// - Byte 7: Second (0-59)
/// - Bytes 8-11: Nanoseconds (uint32)
pub fn get_dtl(data: &[u8], byte_index: usize) -> Option<NaiveDateTime> {
    if byte_index + 12 > data.len() {
        return None;
    }

    let year = BigEndian::read_u16(&data[byte_index..byte_index + 2]) as i32;
    let month = data[byte_index + 2] as u32;
    let day = data[byte_index + 3] as u32;
    // byte 4 is weekday, skip
    let hour = data[byte_index + 5] as u32;
    let minute = data[byte_index + 6] as u32;
    let second = data[byte_index + 7] as u32;
    let nanoseconds = BigEndian::read_u32(&data[byte_index + 8..byte_index + 12]);

    let date = NaiveDate::from_ymd_opt(year, month, day)?;
    let time = NaiveTime::from_hms_nano_opt(hour, minute, second, nanoseconds)?;

    Some(NaiveDateTime::new(date, time))
}

/// Gets an S5TIME value from the byte array.
///
/// S5TIME is a 16-bit value encoding time in a specific format:
/// - Bits 12-13: Time base (10ms, 100ms, 1s, 10s)
/// - Bits 0-11: BCD-encoded value
pub fn get_s5time(data: &[u8], byte_index: usize) -> i32 {
    if byte_index + 2 > data.len() {
        return 0;
    }

    let raw = BigEndian::read_u16(&data[byte_index..byte_index + 2]);
    let time_base = (raw >> 12) & 0x03;
    let bcd_value = raw & 0x0FFF;

    // Decode BCD value
    let hundreds = ((bcd_value >> 8) & 0x0F) as i32;
    let tens = ((bcd_value >> 4) & 0x0F) as i32;
    let ones = (bcd_value & 0x0F) as i32;
    let value = hundreds * 100 + tens * 10 + ones;

    // Apply time base multiplier (result in milliseconds)
    match time_base {
        0 => value * 10,    // 10ms
        1 => value * 100,   // 100ms
        2 => value * 1000,  // 1s
        3 => value * 10000, // 10s
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_bool() {
        let data = vec![0b10101010];
        assert!(!get_bool(&data, 0, 0));
        assert!(get_bool(&data, 0, 1));
        assert!(!get_bool(&data, 0, 2));
        assert!(get_bool(&data, 0, 3));
    }

    #[test]
    fn test_get_integers() {
        let data = vec![0x12, 0x34, 0x56, 0x78];
        assert_eq!(get_byte(&data, 0), 0x12);
        assert_eq!(get_uint(&data, 0), 0x1234);
        assert_eq!(get_dword(&data, 0), 0x12345678);
    }

    #[test]
    fn test_get_real() {
        let data = vec![0x42, 0x28, 0x00, 0x00]; // 42.0
        let value = get_real(&data, 0);
        assert!((value - 42.0).abs() < 0.001);
    }

    #[test]
    fn test_get_string() {
        let data = vec![10, 5, b'H', b'e', b'l', b'l', b'o', 0, 0, 0, 0, 0];
        assert_eq!(get_string(&data, 0), "Hello");
    }

    #[test]
    fn test_get_fstring() {
        let data = b"Hello World";
        assert_eq!(get_fstring(data, 0, 5), "Hello");
    }

    #[test]
    fn test_get_date() {
        // 1990-01-01 is day 0
        let data = vec![0x00, 0x00];
        let date = get_date(&data, 0).unwrap();
        assert_eq!(date, NaiveDate::from_ymd_opt(1990, 1, 1).unwrap());
    }
}
