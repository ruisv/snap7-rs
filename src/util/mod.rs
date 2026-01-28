//! Utility Functions for Data Manipulation
//!
//! This module provides utility functions for reading and writing S7 data types
//! from/to byte arrays. These functions are essential for interpreting PLC data.

mod getters;
mod setters;

pub use getters::*;
pub use setters::*;



/// Converts a BCD byte to integer.
#[inline]
pub fn bcd_to_int(bcd: u8) -> u8 {
    ((bcd >> 4) * 10) + (bcd & 0x0F)
}

/// Converts an integer to BCD byte.
#[inline]
pub fn int_to_bcd(value: u8) -> u8 {
    ((value / 10) << 4) | (value % 10)
}

/// Calculates the CRC for a block.
pub fn calculate_crc(data: &[u8]) -> u16 {
    let mut crc: u16 = 0;
    for byte in data {
        crc = crc.wrapping_add(*byte as u16);
    }
    crc
}

/// Swaps bytes in a 16-bit word (big-endian to little-endian).
#[inline]
pub fn swap_u16(value: u16) -> u16 {
    ((value & 0xFF) << 8) | ((value >> 8) & 0xFF)
}

/// Swaps bytes in a 32-bit dword.
#[inline]
pub fn swap_u32(value: u32) -> u32 {
    ((value & 0x000000FF) << 24)
        | ((value & 0x0000FF00) << 8)
        | ((value & 0x00FF0000) >> 8)
        | ((value & 0xFF000000) >> 24)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bcd_conversion() {
        assert_eq!(bcd_to_int(0x12), 12);
        assert_eq!(bcd_to_int(0x59), 59);
        assert_eq!(int_to_bcd(12), 0x12);
        assert_eq!(int_to_bcd(59), 0x59);
    }

    #[test]
    fn test_swap_bytes() {
        assert_eq!(swap_u16(0x1234), 0x3412);
        assert_eq!(swap_u32(0x12345678), 0x78563412);
    }
}
