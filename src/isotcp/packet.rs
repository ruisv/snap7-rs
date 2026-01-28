//! ISO/TCP Packet Definitions
//!
//! This module defines the packet structures for TPKT and COTP protocols.

use crate::error::{Result, Snap7Error};
use byteorder::{BigEndian, ByteOrder, ReadBytesExt, WriteBytesExt};
use std::io::{Cursor, Read};

use super::{cotp_option, pdu_type, TPKT_VERSION};

// =============================================================================
// TPKT Header (RFC 1006)
// =============================================================================

/// TPKT Header - ISO on TCP (RFC 1006).
///
/// The TPKT header is 4 bytes:
/// - Byte 0: Version (always 3)
/// - Byte 1: Reserved (always 0)
/// - Bytes 2-3: Total packet length (big-endian)
#[derive(Debug, Clone, Copy, Default)]
pub struct TpktHeader {
    /// Protocol version (always 3).
    pub version: u8,
    /// Reserved byte (always 0).
    pub reserved: u8,
    /// Total packet length including this header.
    pub length: u16,
}

impl TpktHeader {
    /// Size of the TPKT header in bytes.
    pub const SIZE: usize = 4;

    /// Creates a new TPKT header with the given payload length.
    ///
    /// # Arguments
    ///
    /// * `payload_length` - Length of the payload (COTP + data).
    pub fn new(payload_length: u16) -> Self {
        Self {
            version: TPKT_VERSION,
            reserved: 0,
            length: Self::SIZE as u16 + payload_length,
        }
    }

    /// Parses a TPKT header from bytes.
    ///
    /// # Arguments
    ///
    /// * `data` - Byte slice containing at least 4 bytes.
    pub fn from_bytes(data: &[u8]) -> Result<Self> {
        if data.len() < Self::SIZE {
            return Err(Snap7Error::IsoShortPacket {
                expected: Self::SIZE,
                actual: data.len(),
            });
        }

        let version = data[0];
        if version != TPKT_VERSION {
            return Err(Snap7Error::IsoInvalidPdu(format!(
                "Invalid TPKT version: expected {}, got {}",
                TPKT_VERSION, version
            )));
        }

        Ok(Self {
            version,
            reserved: data[1],
            length: BigEndian::read_u16(&data[2..4]),
        })
    }

    /// Writes the TPKT header to a byte vector.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(Self::SIZE);
        buf.push(self.version);
        buf.push(self.reserved);
        buf.write_u16::<BigEndian>(self.length).unwrap();
        buf
    }

    /// Returns the payload length (total length minus header size).
    pub fn payload_length(&self) -> usize {
        (self.length as usize).saturating_sub(Self::SIZE)
    }
}

// =============================================================================
// COTP Connection PDU (CR/CC/DR/DC)
// =============================================================================

/// COTP Header for Connection Request/Confirm and Disconnect Request/Confirm.
#[derive(Debug, Clone)]
pub struct CotpConnect {
    /// Header length (length of data following this byte).
    pub header_length: u8,
    /// PDU type (CR=0xE0, CC=0xD0, DR=0x80, DC=0xC0).
    pub pdu_type: u8,
    /// Destination reference.
    pub dst_ref: u16,
    /// Source reference.
    pub src_ref: u16,
    /// Class and options (for CR/CC) or reason (for DR).
    pub class_option: u8,
    /// Source TSAP.
    pub src_tsap: Option<Vec<u8>>,
    /// Destination TSAP.
    pub dst_tsap: Option<Vec<u8>>,
    /// PDU size (as power of 2 exponent).
    pub pdu_size: Option<u8>,
}

impl Default for CotpConnect {
    fn default() -> Self {
        Self {
            header_length: 6, // Minimum header length without options
            pdu_type: pdu_type::CR,
            dst_ref: 0,
            src_ref: 0,
            class_option: 0,
            src_tsap: None,
            dst_tsap: None,
            pdu_size: None,
        }
    }
}

impl CotpConnect {
    /// Minimum header size (without options).
    pub const MIN_SIZE: usize = 7;

    /// Creates a new connection request.
    ///
    /// # Arguments
    ///
    /// * `src_tsap` - Source TSAP bytes.
    /// * `dst_tsap` - Destination TSAP bytes.
    /// * `pdu_size` - PDU size as power of 2 exponent (e.g., 10 for 1024).
    pub fn new_connect_request(src_tsap: &[u8], dst_tsap: &[u8], pdu_size: u8) -> Self {
        let mut cotp = Self::default();
        cotp.pdu_type = pdu_type::CR;
        cotp.src_tsap = Some(src_tsap.to_vec());
        cotp.dst_tsap = Some(dst_tsap.to_vec());
        cotp.pdu_size = Some(pdu_size);
        cotp.class_option = 0x00; // Class 0
        cotp.update_header_length();
        cotp
    }

    /// Creates a connection confirm from a connection request.
    pub fn create_confirm(&self) -> Self {
        let mut confirm = self.clone();
        confirm.pdu_type = pdu_type::CC;
        confirm
    }

    /// Updates the header length based on current options.
    fn update_header_length(&mut self) {
        let mut len = 6u8; // Base: dst_ref(2) + src_ref(2) + class_option(1) + len byte itself

        if let Some(ref tsap) = self.src_tsap {
            len += 2 + tsap.len() as u8; // code(1) + len(1) + data
        }
        if let Some(ref tsap) = self.dst_tsap {
            len += 2 + tsap.len() as u8;
        }
        if self.pdu_size.is_some() {
            len += 3; // code(1) + len(1) + value(1)
        }

        self.header_length = len;
    }

    /// Parses a COTP connection PDU from bytes.
    pub fn from_bytes(data: &[u8]) -> Result<Self> {
        if data.len() < Self::MIN_SIZE {
            return Err(Snap7Error::IsoShortPacket {
                expected: Self::MIN_SIZE,
                actual: data.len(),
            });
        }

        let mut cursor = Cursor::new(data);

        let header_length = cursor.read_u8()?;
        let pdu_type = cursor.read_u8()?;
        let dst_ref = cursor.read_u16::<BigEndian>()?;
        let src_ref = cursor.read_u16::<BigEndian>()?;
        let class_option = cursor.read_u8()?;

        let mut cotp = Self {
            header_length,
            pdu_type,
            dst_ref,
            src_ref,
            class_option,
            src_tsap: None,
            dst_tsap: None,
            pdu_size: None,
        };

        // Parse optional parameters
        let remaining = header_length.saturating_sub(6) as usize;
        let mut params = vec![0u8; remaining];
        cursor.read_exact(&mut params)?;

        let mut pos = 0;
        while pos + 2 <= params.len() {
            let code = params[pos];
            let len = params[pos + 1] as usize;
            pos += 2;

            if pos + len > params.len() {
                break;
            }

            match code {
                cotp_option::SRC_TSAP => {
                    cotp.src_tsap = Some(params[pos..pos + len].to_vec());
                }
                cotp_option::DST_TSAP => {
                    cotp.dst_tsap = Some(params[pos..pos + len].to_vec());
                }
                cotp_option::PDU_SIZE => {
                    if len >= 1 {
                        cotp.pdu_size = Some(params[pos]);
                    }
                }
                _ => {} // Ignore unknown options
            }

            pos += len;
        }

        Ok(cotp)
    }

    /// Writes the COTP connection PDU to bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(32);

        buf.push(self.header_length);
        buf.push(self.pdu_type);
        buf.write_u16::<BigEndian>(self.dst_ref).unwrap();
        buf.write_u16::<BigEndian>(self.src_ref).unwrap();
        buf.push(self.class_option);

        // PDU size option
        if let Some(pdu_size) = self.pdu_size {
            buf.push(cotp_option::PDU_SIZE);
            buf.push(1); // Length
            buf.push(pdu_size);
        }

        // Source TSAP option
        if let Some(ref tsap) = self.src_tsap {
            buf.push(cotp_option::SRC_TSAP);
            buf.push(tsap.len() as u8);
            buf.extend_from_slice(tsap);
        }

        // Destination TSAP option
        if let Some(ref tsap) = self.dst_tsap {
            buf.push(cotp_option::DST_TSAP);
            buf.push(tsap.len() as u8);
            buf.extend_from_slice(tsap);
        }

        buf
    }

    /// Returns the total size of this PDU.
    pub fn size(&self) -> usize {
        1 + self.header_length as usize
    }

    /// Check if this is a connection request.
    pub fn is_connect_request(&self) -> bool {
        self.pdu_type == pdu_type::CR
    }

    /// Check if this is a connection confirm.
    pub fn is_connect_confirm(&self) -> bool {
        self.pdu_type == pdu_type::CC
    }

    /// Check if this is a disconnect request.
    pub fn is_disconnect_request(&self) -> bool {
        self.pdu_type == pdu_type::DR
    }

    /// Returns the negotiated PDU size in bytes.
    pub fn negotiated_pdu_size(&self) -> usize {
        match self.pdu_size {
            Some(exp) => 1usize << exp,
            None => 1024, // Default
        }
    }
}

// =============================================================================
// COTP Data PDU (DT)
// =============================================================================

/// COTP Header for Data Transfer.
#[derive(Debug, Clone, Copy, Default)]
pub struct CotpData {
    /// Header length (always 2 for DT).
    pub header_length: u8,
    /// PDU type (always 0xF0 for DT).
    pub pdu_type: u8,
    /// EOT flag (bit 7) and PDU number (bits 0-6).
    pub eot_num: u8,
}

impl CotpData {
    /// Size of the COTP data header.
    pub const SIZE: usize = 3;

    /// Creates a new data header with End of Transmission set.
    pub fn new() -> Self {
        Self {
            header_length: 2,
            pdu_type: pdu_type::DT,
            eot_num: 0x80, // EOT = 1, PDU number = 0
        }
    }

    /// Creates a new data header with specified EOT flag.
    pub fn with_eot(eot: bool) -> Self {
        Self {
            header_length: 2,
            pdu_type: pdu_type::DT,
            eot_num: if eot { 0x80 } else { 0x00 },
        }
    }

    /// Check if End of Transmission flag is set.
    pub fn is_eot(&self) -> bool {
        (self.eot_num & 0x80) != 0
    }

    /// Get the PDU number (bits 0-6).
    pub fn pdu_number(&self) -> u8 {
        self.eot_num & 0x7F
    }

    /// Parses a COTP data header from bytes.
    pub fn from_bytes(data: &[u8]) -> Result<Self> {
        if data.len() < Self::SIZE {
            return Err(Snap7Error::IsoShortPacket {
                expected: Self::SIZE,
                actual: data.len(),
            });
        }

        let header_length = data[0];
        let pdu_type = data[1];
        let eot_num = data[2];

        if pdu_type != pdu_type::DT {
            return Err(Snap7Error::IsoInvalidPdu(format!(
                "Expected DT PDU type (0x{:02X}), got 0x{:02X}",
                pdu_type::DT,
                pdu_type
            )));
        }

        Ok(Self {
            header_length,
            pdu_type,
            eot_num,
        })
    }

    /// Writes the COTP data header to bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        vec![self.header_length, self.pdu_type, self.eot_num]
    }
}

// =============================================================================
// Complete ISO Data PDU
// =============================================================================

/// Complete ISO Data PDU (TPKT + COTP DT + Payload).
#[derive(Debug, Clone)]
pub struct IsoDataPdu {
    /// TPKT header.
    pub tpkt: TpktHeader,
    /// COTP data header.
    pub cotp: CotpData,
    /// Payload data.
    pub payload: Vec<u8>,
}

impl IsoDataPdu {
    /// Header size (TPKT + COTP DT).
    pub const HEADER_SIZE: usize = TpktHeader::SIZE + CotpData::SIZE;

    /// Creates a new ISO data PDU with the given payload.
    pub fn new(payload: Vec<u8>) -> Self {
        let cotp = CotpData::new();
        let tpkt = TpktHeader::new((CotpData::SIZE + payload.len()) as u16);

        Self {
            tpkt,
            cotp,
            payload,
        }
    }

    /// Parses an ISO data PDU from bytes.
    pub fn from_bytes(data: &[u8]) -> Result<Self> {
        if data.len() < Self::HEADER_SIZE {
            return Err(Snap7Error::IsoShortPacket {
                expected: Self::HEADER_SIZE,
                actual: data.len(),
            });
        }

        let tpkt = TpktHeader::from_bytes(data)?;
        let cotp = CotpData::from_bytes(&data[TpktHeader::SIZE..])?;

        let payload_start = Self::HEADER_SIZE;
        let payload_end = tpkt.length as usize;

        if data.len() < payload_end {
            return Err(Snap7Error::IsoShortPacket {
                expected: payload_end,
                actual: data.len(),
            });
        }

        let payload = data[payload_start..payload_end].to_vec();

        Ok(Self {
            tpkt,
            cotp,
            payload,
        })
    }

    /// Writes the complete ISO data PDU to bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(self.tpkt.length as usize);
        buf.extend_from_slice(&self.tpkt.to_bytes());
        buf.extend_from_slice(&self.cotp.to_bytes());
        buf.extend_from_slice(&self.payload);
        buf
    }

    /// Returns the total size of this PDU.
    pub fn size(&self) -> usize {
        self.tpkt.length as usize
    }

    /// Check if this is the end of transmission.
    pub fn is_eot(&self) -> bool {
        self.cotp.is_eot()
    }
}

// =============================================================================
// Complete ISO Control PDU
// =============================================================================

/// Complete ISO Control PDU (TPKT + COTP Connection).
#[derive(Debug, Clone)]
pub struct IsoControlPdu {
    /// TPKT header.
    pub tpkt: TpktHeader,
    /// COTP connection header.
    pub cotp: CotpConnect,
}

impl IsoControlPdu {
    /// Creates a new ISO control PDU.
    pub fn new(cotp: CotpConnect) -> Self {
        let tpkt = TpktHeader::new(cotp.size() as u16);
        Self { tpkt, cotp }
    }

    /// Parses an ISO control PDU from bytes.
    pub fn from_bytes(data: &[u8]) -> Result<Self> {
        let tpkt = TpktHeader::from_bytes(data)?;
        let cotp = CotpConnect::from_bytes(&data[TpktHeader::SIZE..])?;

        Ok(Self { tpkt, cotp })
    }

    /// Writes the complete ISO control PDU to bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(32);
        buf.extend_from_slice(&self.tpkt.to_bytes());
        buf.extend_from_slice(&self.cotp.to_bytes());
        buf
    }

    /// Returns the total size of this PDU.
    pub fn size(&self) -> usize {
        self.tpkt.length as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tpkt_header() {
        let header = TpktHeader::new(100);
        assert_eq!(header.version, 3);
        assert_eq!(header.length, 104);
        assert_eq!(header.payload_length(), 100);

        let bytes = header.to_bytes();
        assert_eq!(bytes.len(), 4);

        let parsed = TpktHeader::from_bytes(&bytes).unwrap();
        assert_eq!(parsed.length, header.length);
    }

    #[test]
    fn test_cotp_data() {
        let cotp = CotpData::new();
        assert!(cotp.is_eot());
        assert_eq!(cotp.pdu_number(), 0);

        let bytes = cotp.to_bytes();
        assert_eq!(bytes.len(), 3);

        let parsed = CotpData::from_bytes(&bytes).unwrap();
        assert!(parsed.is_eot());
    }

    #[test]
    fn test_cotp_connect() {
        let src_tsap = vec![0x01, 0x00];
        let dst_tsap = vec![0x01, 0x02];

        let cotp = CotpConnect::new_connect_request(&src_tsap, &dst_tsap, 10);
        assert!(cotp.is_connect_request());
        assert_eq!(cotp.negotiated_pdu_size(), 1024);

        let bytes = cotp.to_bytes();
        let parsed = CotpConnect::from_bytes(&bytes).unwrap();
        assert!(parsed.is_connect_request());
    }

    #[test]
    fn test_iso_data_pdu() {
        let payload = vec![0x32, 0x01, 0x00, 0x00];
        let pdu = IsoDataPdu::new(payload.clone());

        let bytes = pdu.to_bytes();
        let parsed = IsoDataPdu::from_bytes(&bytes).unwrap();

        assert_eq!(parsed.payload, payload);
        assert!(parsed.is_eot());
    }
}
