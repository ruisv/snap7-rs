//! S7 Protocol Operations
//!
//! This module implements the low-level S7 protocol operations including
//! PDU building and parsing for all client operations.

use byteorder::{BigEndian, ByteOrder, WriteBytesExt};

use crate::error::{Result, Snap7Error};
use crate::types::{
    Area, Block, BlockInfo, BlocksList, CpuInfo, CpuStatus, OrderCode, Protection, WordLen,
};

use super::Client;

// =============================================================================
// S7 Protocol Constants
// =============================================================================

/// S7 protocol ID byte (always 0x32).
const S7_PROTOCOL_ID: u8 = 0x32;

/// PDU type: Request.
const PDU_TYPE_REQUEST: u8 = 0x01;
/// PDU type: Response.
const PDU_TYPE_RESPONSE: u8 = 0x03;
/// PDU type: User data.
const PDU_TYPE_USERDATA: u8 = 0x07;

/// Function code: Read.
const FUNC_READ: u8 = 0x04;
/// Function code: Write.
const FUNC_WRITE: u8 = 0x05;
/// Function code: Negotiate PDU.
const FUNC_NEGOTIATE: u8 = 0xF0;
/// Function code: PLC control.
const FUNC_CONTROL: u8 = 0x28;
/// Function code: PLC stop.
const FUNC_STOP: u8 = 0x29;

/// Return code: Success.
const RETURN_CODE_SUCCESS: u8 = 0xFF;

/// Transport size for byte data.
const TS_BYTE: u8 = 0x02;
/// Transport size for bit data.
const TS_BIT: u8 = 0x03;

// =============================================================================
// Client Implementation - PDU Building
// =============================================================================

impl Client {
    /// Negotiates PDU size with the PLC.
    pub(crate) fn negotiate_pdu_size(&mut self) -> Result<()> {
        let request = self.build_negotiate_request();
        let response = self.socket.iso_exchange_buffer(&request)?;
        self.parse_negotiate_response(&response)
    }

    /// Builds PDU negotiate request.
    pub(crate) fn build_negotiate_request(&mut self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(25);

        // S7 Header (10 bytes for request type 1)
        buf.push(S7_PROTOCOL_ID); // Protocol ID
        buf.push(PDU_TYPE_REQUEST); // PDU type = request
        buf.write_u16::<BigEndian>(0x0000).unwrap(); // Reserved
        buf.write_u16::<BigEndian>(self.next_sequence()).unwrap(); // Sequence
        buf.write_u16::<BigEndian>(8).unwrap(); // Parameter length
        buf.write_u16::<BigEndian>(0).unwrap(); // Data length

        // Parameters for negotiate
        buf.push(FUNC_NEGOTIATE); // Function
        buf.push(0x00); // Reserved
        buf.write_u16::<BigEndian>(1).unwrap(); // Parallel jobs calling
        buf.write_u16::<BigEndian>(1).unwrap(); // Parallel jobs called
        buf.write_u16::<BigEndian>(480).unwrap(); // Requested PDU size

        buf
    }

    /// Parses PDU negotiate response.
    pub(crate) fn parse_negotiate_response(&mut self, data: &[u8]) -> Result<()> {
        if data.len() < 20 {
            return Err(Snap7Error::IsoShortPacket {
                expected: 20,
                actual: data.len(),
            });
        }

        // Check protocol ID
        if data[0] != S7_PROTOCOL_ID {
            return Err(Snap7Error::InvalidPduIn);
        }

        // Check PDU type
        if data[1] != PDU_TYPE_RESPONSE {
            return Err(Snap7Error::InvalidPduIn);
        }

        // Check error
        let error_code = BigEndian::read_u16(&data[10..12]);
        if error_code != 0 {
            return Err(Snap7Error::NegotiationFailed(format!(
                "Error code: 0x{:04X}",
                error_code
            )));
        }

        // Read negotiated PDU size (offset 18 in response)
        self.pdu_size = BigEndian::read_u16(&data[18..20]) as usize;

        Ok(())
    }

    /// Builds read area request.
    pub(crate) fn build_read_area_request(
        &mut self,
        area: Area,
        db_number: i32,
        start: i32,
        size: i32,
        word_len: WordLen,
    ) -> Vec<u8> {
        let mut buf = Vec::with_capacity(31);

        // S7 Header (10 bytes)
        buf.push(S7_PROTOCOL_ID);
        buf.push(PDU_TYPE_REQUEST);
        buf.write_u16::<BigEndian>(0x0000).unwrap();
        buf.write_u16::<BigEndian>(self.next_sequence()).unwrap();
        buf.write_u16::<BigEndian>(14).unwrap(); // Parameter length
        buf.write_u16::<BigEndian>(0).unwrap(); // Data length

        // Parameters
        buf.push(FUNC_READ); // Function
        buf.push(1); // Item count

        // Item specification (12 bytes)
        buf.push(0x12); // Variable specification
        buf.push(0x0A); // Length of remaining address spec
        buf.push(0x10); // Syntax ID: S7Any

        // Transport size
        let ts = match word_len {
            WordLen::Bit => TS_BIT,
            _ => TS_BYTE,
        };
        buf.push(ts);

        // Amount
        buf.write_u16::<BigEndian>(size as u16).unwrap();

        // DB number
        buf.write_u16::<BigEndian>(db_number as u16).unwrap();

        // Area
        buf.push(area.as_u8());

        // Address (bit address as 3 bytes, big endian)
        let bit_address = (start * 8) as u32;
        buf.push(((bit_address >> 16) & 0xFF) as u8);
        buf.push(((bit_address >> 8) & 0xFF) as u8);
        buf.push((bit_address & 0xFF) as u8);

        buf
    }

    /// Parses read area response.
    pub(crate) fn parse_read_area_response(&self, data: &[u8]) -> Result<Vec<u8>> {
        if data.len() < 14 {
            return Err(Snap7Error::IsoShortPacket {
                expected: 14,
                actual: data.len(),
            });
        }

        // Check protocol ID and type
        if data[0] != S7_PROTOCOL_ID || data[1] != PDU_TYPE_RESPONSE {
            return Err(Snap7Error::InvalidPduIn);
        }

        // Check error code
        let error_code = BigEndian::read_u16(&data[10..12]);
        if error_code != 0 {
            return Err(Snap7Error::from_s7_code(error_code));
        }

        // Get data length
        let param_len = BigEndian::read_u16(&data[6..8]) as usize;
        let _data_len = BigEndian::read_u16(&data[8..10]) as usize;

        let data_start = 12 + param_len;

        if data.len() < data_start + 4 {
            return Err(Snap7Error::IsoShortPacket {
                expected: data_start + 4,
                actual: data.len(),
            });
        }

        // Check return code
        let return_code = data[data_start];
        if return_code != RETURN_CODE_SUCCESS {
            return Err(Snap7Error::from_s7_code(return_code as u16));
        }

        // Get actual data
        let data_size = (BigEndian::read_u16(&data[data_start + 2..data_start + 4]) / 8) as usize;
        let data_offset = data_start + 4;

        if data.len() < data_offset + data_size {
            return Err(Snap7Error::IsoShortPacket {
                expected: data_offset + data_size,
                actual: data.len(),
            });
        }

        Ok(data[data_offset..data_offset + data_size].to_vec())
    }

    /// Builds write area request.
    pub(crate) fn build_write_area_request(
        &mut self,
        area: Area,
        db_number: i32,
        start: i32,
        word_len: WordLen,
        write_data: &[u8],
    ) -> Vec<u8> {
        let size = write_data.len();
        let mut buf = Vec::with_capacity(35 + size);

        // Parameter length = 14
        // Data length = 4 (header) + size + padding
        let data_len = 4 + size + (size % 2); // Pad to even

        // S7 Header
        buf.push(S7_PROTOCOL_ID);
        buf.push(PDU_TYPE_REQUEST);
        buf.write_u16::<BigEndian>(0x0000).unwrap();
        buf.write_u16::<BigEndian>(self.next_sequence()).unwrap();
        buf.write_u16::<BigEndian>(14).unwrap();
        buf.write_u16::<BigEndian>(data_len as u16).unwrap();

        // Parameters
        buf.push(FUNC_WRITE);
        buf.push(1); // Item count

        // Item specification
        buf.push(0x12);
        buf.push(0x0A);
        buf.push(0x10);

        let ts = match word_len {
            WordLen::Bit => TS_BIT,
            _ => TS_BYTE,
        };
        buf.push(ts);

        buf.write_u16::<BigEndian>(size as u16).unwrap();
        buf.write_u16::<BigEndian>(db_number as u16).unwrap();
        buf.push(area.as_u8());

        let bit_address = (start * 8) as u32;
        buf.push(((bit_address >> 16) & 0xFF) as u8);
        buf.push(((bit_address >> 8) & 0xFF) as u8);
        buf.push((bit_address & 0xFF) as u8);

        // Data header
        buf.push(0x00); // Return code (ignored for write)
        buf.push(0x04); // Transport size = byte
        buf.write_u16::<BigEndian>((size * 8) as u16).unwrap(); // Length in bits

        // Actual data
        buf.extend_from_slice(write_data);

        // Padding to even length
        if size % 2 != 0 {
            buf.push(0x00);
        }

        buf
    }

    /// Parses write area response.
    pub(crate) fn parse_write_area_response(&self, data: &[u8]) -> Result<()> {
        if data.len() < 14 {
            return Err(Snap7Error::IsoShortPacket {
                expected: 14,
                actual: data.len(),
            });
        }

        if data[0] != S7_PROTOCOL_ID || data[1] != PDU_TYPE_RESPONSE {
            return Err(Snap7Error::InvalidPduIn);
        }

        let error_code = BigEndian::read_u16(&data[10..12]);
        if error_code != 0 {
            return Err(Snap7Error::from_s7_code(error_code));
        }

        // Check data area for write result
        let param_len = BigEndian::read_u16(&data[6..8]) as usize;
        let data_start = 12 + param_len;

        if data.len() > data_start {
            let return_code = data[data_start];
            if return_code != RETURN_CODE_SUCCESS {
                return Err(Snap7Error::from_s7_code(return_code as u16));
            }
        }

        Ok(())
    }

    /// Builds PLC stop request.
    pub(crate) fn build_plc_stop_request(&mut self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(33);

        // S7 Header
        buf.push(S7_PROTOCOL_ID);
        buf.push(PDU_TYPE_REQUEST);
        buf.write_u16::<BigEndian>(0x0000).unwrap();
        buf.write_u16::<BigEndian>(self.next_sequence()).unwrap();
        buf.write_u16::<BigEndian>(16).unwrap(); // Param length
        buf.write_u16::<BigEndian>(0).unwrap(); // Data length

        // Parameters
        buf.push(FUNC_STOP);
        buf.extend_from_slice(&[0x00; 5]); // Unknown
        buf.push(0x09); // Length of service name
        buf.extend_from_slice(b"P_PROGRAM");

        buf
    }

    /// Builds PLC start request.
    pub(crate) fn build_plc_start_request(&mut self, cold: bool) -> Vec<u8> {
        let param_len: u16 = if cold { 20 } else { 18 };
        let mut buf = Vec::with_capacity(30 + param_len as usize);

        // S7 Header
        buf.push(S7_PROTOCOL_ID);
        buf.push(PDU_TYPE_REQUEST);
        buf.write_u16::<BigEndian>(0x0000).unwrap();
        buf.write_u16::<BigEndian>(self.next_sequence()).unwrap();
        buf.write_u16::<BigEndian>(param_len).unwrap();
        buf.write_u16::<BigEndian>(0).unwrap();

        // Parameters
        buf.push(FUNC_CONTROL);
        buf.extend_from_slice(&[0x00; 7]); // Unknown

        if cold {
            buf.write_u16::<BigEndian>(0x0002).unwrap(); // Part 1 length
            buf.extend_from_slice(b"C "); // Cold indicator
        } else {
            buf.write_u16::<BigEndian>(0x0000).unwrap(); // Part 1 length = 0 for hot
        }

        buf.push(0x09); // Service name length
        buf.extend_from_slice(b"P_PROGRAM");

        buf
    }

    /// Parses PLC control response.
    pub(crate) fn parse_plc_control_response(&self, data: &[u8]) -> Result<()> {
        if data.len() < 12 {
            return Err(Snap7Error::IsoShortPacket {
                expected: 12,
                actual: data.len(),
            });
        }

        if data[0] != S7_PROTOCOL_ID || data[1] != PDU_TYPE_RESPONSE {
            return Err(Snap7Error::InvalidPduIn);
        }

        let error_code = BigEndian::read_u16(&data[10..12]);
        if error_code != 0 {
            return Err(Snap7Error::from_s7_code(error_code));
        }

        Ok(())
    }

    /// Builds get CPU state request.
    pub(crate) fn build_get_cpu_state_request(&mut self) -> Vec<u8> {
        // This uses SZL read (SZL ID 0x0424)
        self.build_read_szl_request(0x0424, 0x0000)
    }

    /// Parses get CPU state response.
    pub(crate) fn parse_get_cpu_state_response(&self, data: &[u8]) -> Result<CpuStatus> {
        // Parse SZL response and extract CPU status
        let szl_data = self.parse_read_szl_response(data)?;

        // The status is typically in the first data byte after SZL header
        if szl_data.len() >= 4 {
            let status = szl_data[3];
            match status {
                0x08 => Ok(CpuStatus::Run),
                0x04 => Ok(CpuStatus::Stop),
                _ => Ok(CpuStatus::Unknown),
            }
        } else {
            Ok(CpuStatus::Unknown)
        }
    }

    /// Builds read SZL request.
    pub(crate) fn build_read_szl_request(&mut self, id: u16, index: u16) -> Vec<u8> {
        let mut buf = Vec::with_capacity(24);

        // S7 Header (type 7 - userdata)
        buf.push(S7_PROTOCOL_ID);
        buf.push(PDU_TYPE_USERDATA);
        buf.write_u16::<BigEndian>(0x0000).unwrap();
        buf.write_u16::<BigEndian>(self.next_sequence()).unwrap();
        buf.write_u16::<BigEndian>(8).unwrap(); // Param length
        buf.write_u16::<BigEndian>(8).unwrap(); // Data length

        // Parameters
        buf.extend_from_slice(&[0x00, 0x01, 0x12]); // Constant
        buf.push(0x04); // Length
        buf.push(0x11); // Type + group (CPU functions, SZL read)
        buf.push(0x44); // Subfunction (type 4 group 4)
        buf.push(0x01); // Sequence
        buf.push(0x00); // Reserved

        // Data
        buf.push(RETURN_CODE_SUCCESS); // Return code
        buf.push(0x09); // Transport size (octet string)
        buf.write_u16::<BigEndian>(4).unwrap(); // Length
        buf.write_u16::<BigEndian>(id).unwrap(); // SZL ID
        buf.write_u16::<BigEndian>(index).unwrap(); // SZL index

        buf
    }

    /// Parses read SZL response.
    pub(crate) fn parse_read_szl_response(&self, data: &[u8]) -> Result<Vec<u8>> {
        if data.len() < 16 {
            return Err(Snap7Error::IsoShortPacket {
                expected: 16,
                actual: data.len(),
            });
        }

        if data[0] != S7_PROTOCOL_ID || data[1] != PDU_TYPE_USERDATA {
            return Err(Snap7Error::InvalidPduIn);
        }

        // Get data length
        let data_len = BigEndian::read_u16(&data[8..10]) as usize;
        let data_start = 12 + 8; // Header + params

        if data.len() < data_start + 4 {
            return Err(Snap7Error::IsoShortPacket {
                expected: data_start + 4,
                actual: data.len(),
            });
        }

        // Check return code
        let return_code = data[data_start];
        if return_code != RETURN_CODE_SUCCESS && return_code != 0x0A {
            // 0x0A = partial list
            return Err(Snap7Error::from_s7_code(return_code as u16));
        }

        // Extract SZL data
        let szl_start = data_start + 4; // Skip return code, transport size, length
        let szl_len = data_len.saturating_sub(4);

        if data.len() >= szl_start + szl_len {
            Ok(data[szl_start..szl_start + szl_len].to_vec())
        } else {
            Ok(data[szl_start..].to_vec())
        }
    }

    /// Parses CPU info from SZL data.
    pub(crate) fn parse_cpu_info(&self, data: &[u8]) -> Result<CpuInfo> {
        let mut info = CpuInfo::default();

        if data.len() >= 34 {
            // Skip SZL header (4 bytes)
            let offset = 4;

            // Module type name (up to 32 chars)
            if let Ok(s) = String::from_utf8(
                data[offset..offset + 32]
                    .iter()
                    .take_while(|&&b| b != 0)
                    .copied()
                    .collect(),
            ) {
                info.module_type_name = s.trim().to_string();
            }
        }

        if data.len() >= 68 {
            let offset = 36;
            if let Ok(s) = String::from_utf8(
                data[offset..offset + 24]
                    .iter()
                    .take_while(|&&b| b != 0)
                    .copied()
                    .collect(),
            ) {
                info.serial_number = s.trim().to_string();
            }
        }

        Ok(info)
    }

    /// Builds list blocks request.
    pub(crate) fn build_list_blocks_request(&mut self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(20);

        // S7 Header (userdata)
        buf.push(S7_PROTOCOL_ID);
        buf.push(PDU_TYPE_USERDATA);
        buf.write_u16::<BigEndian>(0x0000).unwrap();
        buf.write_u16::<BigEndian>(self.next_sequence()).unwrap();
        buf.write_u16::<BigEndian>(8).unwrap(); // Param length
        buf.write_u16::<BigEndian>(4).unwrap(); // Data length

        // Parameters for directory list
        buf.extend_from_slice(&[0x00, 0x01, 0x12]);
        buf.push(0x04); // Param length
        buf.push(0x43); // Method: directory
        buf.push(0x01); // Type/subfunction: block list
        buf.push(0x00); // Sequence
        buf.push(0x00); // Reserved

        // Data
        buf.push(0x0A); // Return code
        buf.push(0x00); // Transport size
        buf.write_u16::<BigEndian>(0).unwrap(); // Length

        buf
    }

    /// Parses list blocks response.
    pub(crate) fn parse_list_blocks_response(&self, data: &[u8]) -> Result<BlocksList> {
        if data.len() < 20 {
            return Err(Snap7Error::IsoShortPacket {
                expected: 20,
                actual: data.len(),
            });
        }

        let mut blocks = BlocksList::default();

        // Parse the response data for block counts
        // This is a simplified implementation
        let data_start = 20;
        let data_len = data.len() - data_start;

        // Each block type entry is 4 bytes
        let entries = data_len / 4;
        for i in 0..entries {
            let offset = data_start + i * 4;
            if offset + 4 > data.len() {
                break;
            }

            let block_type = data[offset];
            let count = BigEndian::read_u16(&data[offset + 2..offset + 4]) as i32;

            match block_type {
                0x38 => blocks.ob_count = count,  // OB
                0x41 => blocks.db_count = count,  // DB
                0x42 => blocks.sdb_count = count, // SDB
                0x43 => blocks.fc_count = count,  // FC
                0x44 => blocks.sfc_count = count, // SFC
                0x45 => blocks.fb_count = count,  // FB
                0x46 => blocks.sfb_count = count, // SFB
                _ => {}
            }
        }

        Ok(blocks)
    }

    /// Builds list blocks of type request.
    pub(crate) fn build_list_blocks_of_type_request(&mut self, block_type: Block) -> Vec<u8> {
        let mut buf = Vec::with_capacity(22);

        buf.push(S7_PROTOCOL_ID);
        buf.push(PDU_TYPE_USERDATA);
        buf.write_u16::<BigEndian>(0x0000).unwrap();
        buf.write_u16::<BigEndian>(self.next_sequence()).unwrap();
        buf.write_u16::<BigEndian>(8).unwrap();
        buf.write_u16::<BigEndian>(6).unwrap();

        buf.extend_from_slice(&[0x00, 0x01, 0x12]);
        buf.push(0x04);
        buf.push(0x43); // Directory
        buf.push(0x02); // List blocks of type
        buf.push(0x00);
        buf.push(0x00);

        buf.push(0x0A);
        buf.push(0x00);
        buf.write_u16::<BigEndian>(2).unwrap();
        buf.push(block_type as u8);
        buf.push(0x00); // ASCII block type

        buf
    }

    /// Parses list blocks of type response.
    pub(crate) fn parse_list_blocks_of_type_response(&self, data: &[u8]) -> Result<Vec<u16>> {
        if data.len() < 22 {
            return Err(Snap7Error::IsoShortPacket {
                expected: 22,
                actual: data.len(),
            });
        }

        let mut blocks = Vec::new();

        // Parse block numbers from response
        let data_start = 22;
        let data_len = data.len() - data_start;
        let entries = data_len / 4;

        for i in 0..entries {
            let offset = data_start + i * 4;
            if offset + 2 > data.len() {
                break;
            }
            let block_num = BigEndian::read_u16(&data[offset..offset + 2]);
            blocks.push(block_num);
        }

        Ok(blocks)
    }

    /// Builds get block info request.
    pub(crate) fn build_get_block_info_request(
        &mut self,
        block_type: Block,
        block_number: i32,
    ) -> Vec<u8> {
        let mut buf = Vec::with_capacity(30);

        buf.push(S7_PROTOCOL_ID);
        buf.push(PDU_TYPE_USERDATA);
        buf.write_u16::<BigEndian>(0x0000).unwrap();
        buf.write_u16::<BigEndian>(self.next_sequence()).unwrap();
        buf.write_u16::<BigEndian>(8).unwrap();
        buf.write_u16::<BigEndian>(10).unwrap();

        buf.extend_from_slice(&[0x00, 0x01, 0x12]);
        buf.push(0x04);
        buf.push(0x43); // Directory
        buf.push(0x03); // Get block info
        buf.push(0x00);
        buf.push(0x00);

        buf.push(0x0A);
        buf.push(0x00);
        buf.write_u16::<BigEndian>(6).unwrap();
        buf.push(0x30); // Block prefix
        buf.push(block_type as u8);

        // Block number as ASCII
        let block_str = format!("{:05}", block_number);
        buf.extend_from_slice(block_str.as_bytes());

        buf
    }

    /// Parses get block info response.
    pub(crate) fn parse_get_block_info_response(&self, data: &[u8]) -> Result<BlockInfo> {
        if data.len() < 40 {
            return Err(Snap7Error::IsoShortPacket {
                expected: 40,
                actual: data.len(),
            });
        }

        let mut info = BlockInfo::default();

        // Parse block info from response
        // This is a simplified implementation
        let data_start = 24;

        if data.len() > data_start + 16 {
            info.blk_type = data[data_start] as i32;
            info.blk_number =
                BigEndian::read_u16(&data[data_start + 2..data_start + 4]) as i32;
            info.blk_lang = data[data_start + 4] as i32;
            info.blk_flags = data[data_start + 5] as i32;
            info.mc7_size =
                BigEndian::read_u16(&data[data_start + 6..data_start + 8]) as i32;
            info.load_size =
                BigEndian::read_u32(&data[data_start + 8..data_start + 12]) as i32;
        }

        Ok(info)
    }

    // =========================================================================
    // Block Upload (Read from PLC)
    // =========================================================================

    /// Builds start upload request.
    pub(crate) fn build_start_upload_request(
        &mut self,
        block_type: Block,
        block_number: i32,
    ) -> Vec<u8> {
        let mut buf = Vec::with_capacity(32);

        // S7 Header
        buf.push(S7_PROTOCOL_ID);
        buf.push(PDU_TYPE_REQUEST);
        buf.write_u16::<BigEndian>(0x0000).unwrap();
        buf.write_u16::<BigEndian>(self.next_sequence()).unwrap();
        buf.write_u16::<BigEndian>(18).unwrap(); // Param length
        buf.write_u16::<BigEndian>(0).unwrap(); // Data length

        // Parameters for start upload
        buf.push(0x1D); // Function: start upload
        buf.push(0x00); // Reserved
        buf.push(0x00); // Reserved
        buf.push(0x00); // Reserved
        buf.push(0x00); // Reserved
        buf.push(0x00); // Reserved
        buf.push(0x01); // Upload ID (will be returned in response)
        buf.push(0x00); // Reserved

        // Block identifier (filename)
        buf.push(0x09); // Length of filename area
        buf.push(0x5F); // '_' - filename prefix
        buf.push(0x30); // '0' - destination filesystem (A=active, P=passive)
        buf.push(block_type.as_file_char()); // Block type character
        
        // Block number as 5-digit ASCII
        let block_str = format!("{:05}", block_number);
        buf.extend_from_slice(block_str.as_bytes());
        buf.push(0x41); // 'A' - active filesystem

        buf
    }

    /// Parses start upload response, returns upload ID and block length.
    pub(crate) fn parse_start_upload_response(&self, data: &[u8]) -> Result<(u32, usize)> {
        if data.len() < 18 {
            return Err(Snap7Error::IsoShortPacket {
                expected: 18,
                actual: data.len(),
            });
        }

        if data[0] != S7_PROTOCOL_ID || data[1] != PDU_TYPE_RESPONSE {
            return Err(Snap7Error::InvalidPduIn);
        }

        let error_code = BigEndian::read_u16(&data[10..12]);
        if error_code != 0 {
            return Err(Snap7Error::from_s7_code(error_code));
        }

        // Extract upload ID and block length
        let param_offset = 12;
        let upload_id = BigEndian::read_u32(&data[param_offset + 2..param_offset + 6]);
        
        // Block length is encoded as ASCII string
        let len_start = param_offset + 7;
        let len_len = data[param_offset + 6] as usize;
        
        let block_len = if data.len() >= len_start + len_len {
            let len_str = String::from_utf8_lossy(&data[len_start..len_start + len_len]);
            len_str.trim().parse::<usize>().unwrap_or(0)
        } else {
            0
        };

        Ok((upload_id, block_len))
    }

    /// Builds upload request (read block data).
    pub(crate) fn build_upload_request(&mut self, upload_id: u32) -> Vec<u8> {
        let mut buf = Vec::with_capacity(18);

        buf.push(S7_PROTOCOL_ID);
        buf.push(PDU_TYPE_REQUEST);
        buf.write_u16::<BigEndian>(0x0000).unwrap();
        buf.write_u16::<BigEndian>(self.next_sequence()).unwrap();
        buf.write_u16::<BigEndian>(8).unwrap(); // Param length
        buf.write_u16::<BigEndian>(0).unwrap(); // Data length

        // Parameters for upload
        buf.push(0x1E); // Function: upload
        buf.push(0x00); // Reserved
        buf.push(0x00); // Reserved
        buf.push(0x00); // Reserved
        buf.write_u32::<BigEndian>(upload_id).unwrap();

        buf
    }

    /// Parses upload response, returns (data, more_data_available).
    pub(crate) fn parse_upload_response(&self, data: &[u8]) -> Result<(Vec<u8>, bool)> {
        if data.len() < 14 {
            return Err(Snap7Error::IsoShortPacket {
                expected: 14,
                actual: data.len(),
            });
        }

        if data[0] != S7_PROTOCOL_ID || data[1] != PDU_TYPE_RESPONSE {
            return Err(Snap7Error::InvalidPduIn);
        }

        let error_code = BigEndian::read_u16(&data[10..12]);
        if error_code != 0 {
            return Err(Snap7Error::from_s7_code(error_code));
        }

        let param_len = BigEndian::read_u16(&data[6..8]) as usize;
        let data_len = BigEndian::read_u16(&data[8..10]) as usize;
        
        // Check if more data is available
        let more_data = data[12] == 0x01;
        
        // Extract block data
        let data_start = 12 + param_len + 4; // Skip param + data header
        let block_data = if data.len() >= data_start && data_len > 4 {
            data[data_start..data_start + data_len - 4].to_vec()
        } else {
            Vec::new()
        };

        Ok((block_data, more_data))
    }

    /// Builds end upload request.
    pub(crate) fn build_end_upload_request(&mut self, upload_id: u32) -> Vec<u8> {
        let mut buf = Vec::with_capacity(18);

        buf.push(S7_PROTOCOL_ID);
        buf.push(PDU_TYPE_REQUEST);
        buf.write_u16::<BigEndian>(0x0000).unwrap();
        buf.write_u16::<BigEndian>(self.next_sequence()).unwrap();
        buf.write_u16::<BigEndian>(8).unwrap();
        buf.write_u16::<BigEndian>(0).unwrap();

        buf.push(0x1F); // Function: end upload
        buf.push(0x00);
        buf.push(0x00);
        buf.push(0x00);
        buf.write_u32::<BigEndian>(upload_id).unwrap();

        buf
    }

    // =========================================================================
    // Block Download (Write to PLC)
    // =========================================================================

    /// Builds request download request.
    pub(crate) fn build_request_download_request(
        &mut self,
        block_type: Block,
        block_number: i32,
        mc7_code: &[u8],
        load_mem_size: usize,
    ) -> Vec<u8> {
        let mut buf = Vec::with_capacity(40);

        // S7 Header
        buf.push(S7_PROTOCOL_ID);
        buf.push(PDU_TYPE_REQUEST);
        buf.write_u16::<BigEndian>(0x0000).unwrap();
        buf.write_u16::<BigEndian>(self.next_sequence()).unwrap();
        buf.write_u16::<BigEndian>(32).unwrap(); // Param length
        buf.write_u16::<BigEndian>(0).unwrap(); // Data length

        // Parameters
        buf.push(0x1A); // Function: request download
        buf.push(0x00); // Reserved
        buf.push(0x00);
        buf.push(0x00);
        buf.push(0x00);
        buf.push(0x00);
        buf.push(0x01); // Download ID
        buf.push(0x00);

        // Block identifier
        buf.push(0x09); // Length
        buf.push(0x5F); // '_'
        buf.push(0x30); // '0' 
        buf.push(block_type.as_file_char());
        let block_str = format!("{:05}", block_number);
        buf.extend_from_slice(block_str.as_bytes());
        buf.push(0x50); // 'P' - passive filesystem

        // Load memory length (7-digit ASCII)
        buf.push(0x07); // Length of size string
        let load_str = format!("{:07}", load_mem_size);
        buf.extend_from_slice(load_str.as_bytes());

        // MC7 code length (7-digit ASCII)
        buf.push(0x07);
        let mc7_str = format!("{:07}", mc7_code.len());
        buf.extend_from_slice(mc7_str.as_bytes());

        buf
    }

    /// Parses request download response.
    pub(crate) fn parse_request_download_response(&self, data: &[u8]) -> Result<()> {
        if data.len() < 12 {
            return Err(Snap7Error::IsoShortPacket {
                expected: 12,
                actual: data.len(),
            });
        }

        if data[0] != S7_PROTOCOL_ID || data[1] != PDU_TYPE_RESPONSE {
            return Err(Snap7Error::InvalidPduIn);
        }

        let error_code = BigEndian::read_u16(&data[10..12]);
        if error_code != 0 {
            return Err(Snap7Error::from_s7_code(error_code));
        }

        Ok(())
    }

    /// Builds download block request.
    pub(crate) fn build_download_block_request(
        &mut self,
        download_id: u32,
        data_chunk: &[u8],
        is_last: bool,
    ) -> Vec<u8> {
        let mut buf = Vec::with_capacity(16 + data_chunk.len());

        buf.push(S7_PROTOCOL_ID);
        buf.push(PDU_TYPE_REQUEST);
        buf.write_u16::<BigEndian>(0x0000).unwrap();
        buf.write_u16::<BigEndian>(self.next_sequence()).unwrap();
        buf.write_u16::<BigEndian>(8).unwrap();
        buf.write_u16::<BigEndian>((4 + data_chunk.len()) as u16).unwrap();

        // Parameters
        buf.push(0x1B); // Function: download block
        buf.push(if is_last { 0x00 } else { 0x01 }); // More data
        buf.push(0x00);
        buf.push(0x00);
        buf.write_u32::<BigEndian>(download_id).unwrap();

        // Data header
        buf.push(0x00);
        buf.push(0x0b); // Transport size (octet string)
        buf.write_u16::<BigEndian>((data_chunk.len() * 8) as u16).unwrap();
        buf.extend_from_slice(data_chunk);

        buf
    }

    /// Parses download block response.
    pub(crate) fn parse_download_block_response(&self, data: &[u8]) -> Result<()> {
        if data.len() < 12 {
            return Err(Snap7Error::IsoShortPacket {
                expected: 12,
                actual: data.len(),
            });
        }

        if data[0] != S7_PROTOCOL_ID || data[1] != PDU_TYPE_RESPONSE {
            return Err(Snap7Error::InvalidPduIn);
        }

        let error_code = BigEndian::read_u16(&data[10..12]);
        if error_code != 0 {
            return Err(Snap7Error::from_s7_code(error_code));
        }

        Ok(())
    }

    /// Builds download end request.
    pub(crate) fn build_download_end_request(
        &mut self,
        block_type: Block,
        block_number: i32,
    ) -> Vec<u8> {
        let mut buf = Vec::with_capacity(24);

        buf.push(S7_PROTOCOL_ID);
        buf.push(PDU_TYPE_REQUEST);
        buf.write_u16::<BigEndian>(0x0000).unwrap();
        buf.write_u16::<BigEndian>(self.next_sequence()).unwrap();
        buf.write_u16::<BigEndian>(16).unwrap();
        buf.write_u16::<BigEndian>(0).unwrap();

        buf.push(0x1C); // Function: download ended
        buf.push(0x00);
        buf.push(0x00);
        buf.push(0x00);
        buf.push(0x00);
        buf.push(0x00);
        buf.push(0x01); // Download ID
        buf.push(0x00);

        // Block identifier
        buf.push(0x09); // Length
        buf.push(0x5F);
        buf.push(0x30);
        buf.push(block_type.as_file_char());
        let block_str = format!("{:05}", block_number);
        buf.extend_from_slice(block_str.as_bytes());
        buf.push(0x50); // 'P'

        buf
    }

    // =========================================================================
    // Block Delete
    // =========================================================================

    /// Builds delete block request.
    pub(crate) fn build_delete_block_request(
        &mut self,
        block_type: Block,
        block_number: i32,
    ) -> Vec<u8> {
        let mut buf = Vec::with_capacity(36);

        buf.push(S7_PROTOCOL_ID);
        buf.push(PDU_TYPE_USERDATA);
        buf.write_u16::<BigEndian>(0x0000).unwrap();
        buf.write_u16::<BigEndian>(self.next_sequence()).unwrap();
        buf.write_u16::<BigEndian>(8).unwrap(); // Param length
        buf.write_u16::<BigEndian>(12).unwrap(); // Data length

        // Parameters
        buf.extend_from_slice(&[0x00, 0x01, 0x12]);
        buf.push(0x04); // Length
        buf.push(0x41); // Type: PI service
        buf.push(0x05); // Subfunction: delete block
        buf.push(0x00);
        buf.push(0x00);

        // Data
        buf.push(RETURN_CODE_SUCCESS);
        buf.push(0x09); // Transport size
        buf.write_u16::<BigEndian>(8).unwrap(); // Length

        // Block type and number
        buf.push(0x0A); // String length
        buf.push(0x5F); // '_'
        buf.push(0x44); // 'D' - delete
        buf.push(0x45); // 'E'
        buf.push(0x4C); // 'L'
        buf.push(block_type.as_file_char());
        let block_str = format!("{:05}", block_number);
        buf.extend_from_slice(block_str.as_bytes());

        buf
    }

    /// Parses delete block response.
    pub(crate) fn parse_delete_block_response(&self, data: &[u8]) -> Result<()> {
        if data.len() < 18 {
            return Err(Snap7Error::IsoShortPacket {
                expected: 18,
                actual: data.len(),
            });
        }

        if data[0] != S7_PROTOCOL_ID || data[1] != PDU_TYPE_USERDATA {
            return Err(Snap7Error::InvalidPduIn);
        }

        // Check return code in data area
        let return_code = data[16];
        if return_code != RETURN_CODE_SUCCESS {
            return Err(Snap7Error::from_s7_code(return_code as u16));
        }

        Ok(())
    }

    // =========================================================================
    // DB Fill
    // =========================================================================

    /// Builds DB fill request (fills a DB with a byte value).
    pub(crate) fn build_db_fill_request(
        &mut self,
        db_number: i32,
        fill_byte: u8,
    ) -> Vec<u8> {
        // Use a write operation with the fill byte repeated
        // For a proper implementation, we'd need to know the DB size first
        let fill_data = vec![fill_byte; 1];
        self.build_write_area_request(Area::DB, db_number, 0, WordLen::Byte, &fill_data)
    }

    /// Builds set password request.
    pub(crate) fn build_set_password_request(&mut self, password: &str) -> Vec<u8> {
        let mut buf = Vec::with_capacity(32);

        buf.push(S7_PROTOCOL_ID);
        buf.push(PDU_TYPE_USERDATA);
        buf.write_u16::<BigEndian>(0x0000).unwrap();
        buf.write_u16::<BigEndian>(self.next_sequence()).unwrap();
        buf.write_u16::<BigEndian>(8).unwrap();
        buf.write_u16::<BigEndian>(12).unwrap();

        buf.extend_from_slice(&[0x00, 0x01, 0x12]);
        buf.push(0x04);
        buf.push(0x45); // Security
        buf.push(0x01); // Set password
        buf.push(0x00);
        buf.push(0x00);

        buf.push(RETURN_CODE_SUCCESS);
        buf.push(0x09);
        buf.write_u16::<BigEndian>(8).unwrap();

        // Encode password (8 bytes, padded with spaces, XOR encoded)
        let mut pwd_bytes = [0x20u8; 8];
        for (i, c) in password.bytes().enumerate() {
            if i < 8 {
                pwd_bytes[i] = c;
            }
        }

        // XOR encoding
        let key = [0x55u8, 0x55, 0x55, 0x55, 0x55, 0x55, 0x55, 0x55];
        for i in 0..8 {
            pwd_bytes[i] ^= key[i];
        }

        buf.extend_from_slice(&pwd_bytes);

        buf
    }

    /// Builds clear password request.
    pub(crate) fn build_clear_password_request(&mut self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(20);

        buf.push(S7_PROTOCOL_ID);
        buf.push(PDU_TYPE_USERDATA);
        buf.write_u16::<BigEndian>(0x0000).unwrap();
        buf.write_u16::<BigEndian>(self.next_sequence()).unwrap();
        buf.write_u16::<BigEndian>(8).unwrap();
        buf.write_u16::<BigEndian>(4).unwrap();

        buf.extend_from_slice(&[0x00, 0x01, 0x12]);
        buf.push(0x04);
        buf.push(0x45); // Security
        buf.push(0x02); // Clear password
        buf.push(0x00);
        buf.push(0x00);

        buf.push(RETURN_CODE_SUCCESS);
        buf.push(0x09);
        buf.write_u16::<BigEndian>(0).unwrap();

        buf
    }

    /// Parses password response.
    pub(crate) fn parse_password_response(&self, data: &[u8]) -> Result<()> {
        if data.len() < 18 {
            return Err(Snap7Error::IsoShortPacket {
                expected: 18,
                actual: data.len(),
            });
        }

        if data[0] != S7_PROTOCOL_ID || data[1] != PDU_TYPE_USERDATA {
            return Err(Snap7Error::InvalidPduIn);
        }

        // Check return code in data area
        let return_code = data[16];
        if return_code != RETURN_CODE_SUCCESS {
            return Err(Snap7Error::from_s7_code(return_code as u16));
        }

        Ok(())
    }

    /// Parses protection info from SZL data.
    pub(crate) fn parse_protection(&self, data: &[u8]) -> Result<Protection> {
        let mut protection = Protection::default();

        if data.len() >= 14 {
            let offset = 4; // Skip SZL header
            protection.sch_schal = BigEndian::read_u16(&data[offset..offset + 2]);
            protection.sch_par = BigEndian::read_u16(&data[offset + 2..offset + 4]);
            protection.sch_rel = BigEndian::read_u16(&data[offset + 4..offset + 6]);
            protection.bart_sch = BigEndian::read_u16(&data[offset + 6..offset + 8]);
            protection.anl_sch = BigEndian::read_u16(&data[offset + 8..offset + 10]);
        }

        Ok(protection)
    }

    /// Parses order code from SZL data.
    pub(crate) fn parse_order_code(&self, data: &[u8]) -> Result<OrderCode> {
        let mut order = OrderCode::default();

        if data.len() >= 28 {
            let offset = 4; // Skip SZL header

            // Order code (20 bytes)
            if let Ok(s) = String::from_utf8(
                data[offset..offset + 20]
                    .iter()
                    .take_while(|&&b| b != 0)
                    .copied()
                    .collect(),
            ) {
                order.order_code = s.trim().to_string();
            }

            // Version bytes
            order.v1 = data[offset + 20];
            order.v2 = data[offset + 21];
            order.v3 = data[offset + 22];
        }

        Ok(order)
    }

    // =========================================================================
    // Multi-Variable Read/Write Operations
    // =========================================================================

    /// Builds multi-variable read request.
    ///
    /// # Arguments
    /// * `items` - Vector of (area, db_number, start, size) tuples
    pub(crate) fn build_read_multi_vars_request(
        &mut self,
        items: &[(Area, i32, i32, i32)],
    ) -> Vec<u8> {
        let item_count = items.len();
        let param_len = 2 + item_count * 12;
        let mut buf = Vec::with_capacity(10 + param_len);

        // S7 Header
        buf.push(S7_PROTOCOL_ID);
        buf.push(PDU_TYPE_REQUEST);
        buf.write_u16::<BigEndian>(0x0000).unwrap();
        buf.write_u16::<BigEndian>(self.next_sequence()).unwrap();
        buf.write_u16::<BigEndian>(param_len as u16).unwrap();
        buf.write_u16::<BigEndian>(0).unwrap();

        // Parameters
        buf.push(FUNC_READ);
        buf.push(item_count as u8);

        // Item specifications
        for (area, db_number, start, size) in items {
            buf.push(0x12); // Variable specification
            buf.push(0x0A); // Length
            buf.push(0x10); // Syntax ID: S7Any
            buf.push(TS_BYTE); // Transport size

            buf.write_u16::<BigEndian>(*size as u16).unwrap();
            buf.write_u16::<BigEndian>(*db_number as u16).unwrap();
            buf.push(area.as_u8());

            let bit_address = (*start * 8) as u32;
            buf.push(((bit_address >> 16) & 0xFF) as u8);
            buf.push(((bit_address >> 8) & 0xFF) as u8);
            buf.push((bit_address & 0xFF) as u8);
        }

        buf
    }

    /// Parses multi-variable read response.
    pub(crate) fn parse_read_multi_vars_response(&self, data: &[u8]) -> Result<Vec<Vec<u8>>> {
        if data.len() < 14 {
            return Err(Snap7Error::IsoShortPacket {
                expected: 14,
                actual: data.len(),
            });
        }

        if data[0] != S7_PROTOCOL_ID || data[1] != PDU_TYPE_RESPONSE {
            return Err(Snap7Error::InvalidPduIn);
        }

        let error_code = BigEndian::read_u16(&data[10..12]);
        if error_code != 0 {
            return Err(Snap7Error::from_s7_code(error_code));
        }

        let param_len = BigEndian::read_u16(&data[6..8]) as usize;
        let item_count = data[12 + param_len - 1] as usize;

        let mut results = Vec::with_capacity(item_count);
        let mut offset = 12 + param_len;

        for _ in 0..item_count {
            if offset + 4 > data.len() {
                break;
            }

            let return_code = data[offset];
            if return_code != RETURN_CODE_SUCCESS {
                results.push(Vec::new());
                offset += 4;
                continue;
            }

            let data_size = (BigEndian::read_u16(&data[offset + 2..offset + 4]) / 8) as usize;
            offset += 4;

            if offset + data_size > data.len() {
                break;
            }

            results.push(data[offset..offset + data_size].to_vec());
            offset += data_size;

            // Align to even
            if data_size % 2 != 0 {
                offset += 1;
            }
        }

        Ok(results)
    }

    /// Builds multi-variable write request.
    pub(crate) fn build_write_multi_vars_request(
        &mut self,
        items: &[(Area, i32, i32, Vec<u8>)],
    ) -> Vec<u8> {
        let item_count = items.len();
        let param_len = 2 + item_count * 12;

        // Calculate data length
        let mut data_len = 0;
        for (_, _, _, write_data) in items {
            data_len += 4 + write_data.len() + (write_data.len() % 2);
        }

        let mut buf = Vec::with_capacity(10 + param_len + data_len);

        // S7 Header
        buf.push(S7_PROTOCOL_ID);
        buf.push(PDU_TYPE_REQUEST);
        buf.write_u16::<BigEndian>(0x0000).unwrap();
        buf.write_u16::<BigEndian>(self.next_sequence()).unwrap();
        buf.write_u16::<BigEndian>(param_len as u16).unwrap();
        buf.write_u16::<BigEndian>(data_len as u16).unwrap();

        // Parameters
        buf.push(FUNC_WRITE);
        buf.push(item_count as u8);

        // Item specifications
        for (area, db_number, start, write_data) in items {
            buf.push(0x12);
            buf.push(0x0A);
            buf.push(0x10);
            buf.push(TS_BYTE);

            buf.write_u16::<BigEndian>(write_data.len() as u16).unwrap();
            buf.write_u16::<BigEndian>(*db_number as u16).unwrap();
            buf.push(area.as_u8());

            let bit_address = (*start * 8) as u32;
            buf.push(((bit_address >> 16) & 0xFF) as u8);
            buf.push(((bit_address >> 8) & 0xFF) as u8);
            buf.push((bit_address & 0xFF) as u8);
        }

        // Data
        for (_, _, _, write_data) in items {
            buf.push(0x00);
            buf.push(0x04); // Transport size = byte
            buf.write_u16::<BigEndian>((write_data.len() * 8) as u16)
                .unwrap();
            buf.extend_from_slice(write_data);

            // Padding
            if write_data.len() % 2 != 0 {
                buf.push(0x00);
            }
        }

        buf
    }

    /// Parses multi-variable write response.
    pub(crate) fn parse_write_multi_vars_response(&self, data: &[u8]) -> Result<Vec<u8>> {
        if data.len() < 14 {
            return Err(Snap7Error::IsoShortPacket {
                expected: 14,
                actual: data.len(),
            });
        }

        if data[0] != S7_PROTOCOL_ID || data[1] != PDU_TYPE_RESPONSE {
            return Err(Snap7Error::InvalidPduIn);
        }

        let error_code = BigEndian::read_u16(&data[10..12]);
        if error_code != 0 {
            return Err(Snap7Error::from_s7_code(error_code));
        }

        let param_len = BigEndian::read_u16(&data[6..8]) as usize;
        let item_count = data[12 + param_len - 1] as usize;

        let mut results = Vec::with_capacity(item_count);
        let data_start = 12 + param_len;

        for i in 0..item_count {
            if data_start + i < data.len() {
                results.push(data[data_start + i]);
            }
        }

        Ok(results)
    }

    // =========================================================================
    // PLC Date/Time Operations
    // =========================================================================

    /// Builds get PLC date/time request.
    pub(crate) fn build_get_plc_datetime_request(&mut self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(20);

        buf.push(S7_PROTOCOL_ID);
        buf.push(PDU_TYPE_USERDATA);
        buf.write_u16::<BigEndian>(0x0000).unwrap();
        buf.write_u16::<BigEndian>(self.next_sequence()).unwrap();
        buf.write_u16::<BigEndian>(8).unwrap(); // Param length
        buf.write_u16::<BigEndian>(4).unwrap(); // Data length

        // Parameters for time/clock read
        buf.extend_from_slice(&[0x00, 0x01, 0x12]);
        buf.push(0x04); // Length
        buf.push(0x47); // Type: time functions
        buf.push(0x01); // Subfunction: read clock
        buf.push(0x00); // Sequence
        buf.push(0x00); // Reserved

        // Data
        buf.push(0x0A); // Return code
        buf.push(0x00); // Transport size
        buf.write_u16::<BigEndian>(0).unwrap(); // Length

        buf
    }

    /// Parses get PLC date/time response.
    /// Returns (year, month, day, hour, minute, second, millisecond)
    pub(crate) fn parse_get_plc_datetime_response(
        &self,
        data: &[u8],
    ) -> Result<(i32, u32, u32, u32, u32, u32, u32)> {
        if data.len() < 30 {
            return Err(Snap7Error::IsoShortPacket {
                expected: 30,
                actual: data.len(),
            });
        }

        if data[0] != S7_PROTOCOL_ID || data[1] != PDU_TYPE_USERDATA {
            return Err(Snap7Error::InvalidPduIn);
        }

        // Check return code
        let data_start = 20;
        let return_code = data[data_start];
        if return_code != RETURN_CODE_SUCCESS {
            return Err(Snap7Error::from_s7_code(return_code as u16));
        }

        // Parse BCD-encoded date/time
        let dt_start = data_start + 4;

        let year = bcd_to_int(data[dt_start + 1]) as i32;
        let year = if year >= 90 {
            1900 + year
        } else {
            2000 + year
        };
        let month = bcd_to_int(data[dt_start + 2]);
        let day = bcd_to_int(data[dt_start + 3]);
        let hour = bcd_to_int(data[dt_start + 4]);
        let minute = bcd_to_int(data[dt_start + 5]);
        let second = bcd_to_int(data[dt_start + 6]);
        let ms_high = bcd_to_int(data[dt_start + 7]) as u32;
        let ms_low = ((data[dt_start + 8] >> 4) & 0x0F) as u32;
        let millisecond = ms_high * 10 + ms_low;

        Ok((year, month, day, hour, minute, second, millisecond))
    }

    /// Builds set PLC date/time request.
    pub(crate) fn build_set_plc_datetime_request(
        &mut self,
        year: i32,
        month: u32,
        day: u32,
        hour: u32,
        minute: u32,
        second: u32,
    ) -> Vec<u8> {
        let mut buf = Vec::with_capacity(32);

        buf.push(S7_PROTOCOL_ID);
        buf.push(PDU_TYPE_USERDATA);
        buf.write_u16::<BigEndian>(0x0000).unwrap();
        buf.write_u16::<BigEndian>(self.next_sequence()).unwrap();
        buf.write_u16::<BigEndian>(8).unwrap(); // Param length
        buf.write_u16::<BigEndian>(14).unwrap(); // Data length

        // Parameters
        buf.extend_from_slice(&[0x00, 0x01, 0x12]);
        buf.push(0x04);
        buf.push(0x47); // Time functions
        buf.push(0x02); // Set clock
        buf.push(0x00);
        buf.push(0x00);

        // Data
        buf.push(RETURN_CODE_SUCCESS);
        buf.push(0x09); // Transport size
        buf.write_u16::<BigEndian>(10).unwrap(); // Length

        // Reserved
        buf.push(0x00);

        // Year (BCD, 2 digits)
        let year_2digit = (year % 100) as u8;
        buf.push(int_to_bcd(year_2digit));

        // Month, Day, Hour, Minute, Second (BCD)
        buf.push(int_to_bcd(month as u8));
        buf.push(int_to_bcd(day as u8));
        buf.push(int_to_bcd(hour as u8));
        buf.push(int_to_bcd(minute as u8));
        buf.push(int_to_bcd(second as u8));

        // Milliseconds (0) and day of week
        buf.push(0x00);
        buf.push(0x00);

        buf
    }

    /// Parses set PLC date/time response.
    pub(crate) fn parse_set_plc_datetime_response(&self, data: &[u8]) -> Result<()> {
        if data.len() < 18 {
            return Err(Snap7Error::IsoShortPacket {
                expected: 18,
                actual: data.len(),
            });
        }

        if data[0] != S7_PROTOCOL_ID || data[1] != PDU_TYPE_USERDATA {
            return Err(Snap7Error::InvalidPduIn);
        }

        let return_code = data[16];
        if return_code != RETURN_CODE_SUCCESS {
            return Err(Snap7Error::from_s7_code(return_code as u16));
        }

        Ok(())
    }

    // =========================================================================
    // Read SZL Public Interface
    // =========================================================================

    /// Builds read SZL list request.
    pub(crate) fn build_read_szl_list_request(&mut self) -> Vec<u8> {
        self.build_read_szl_request(0x0000, 0x0000)
    }

    /// Parses SZL list and returns available SZL IDs.
    pub(crate) fn parse_szl_list_response(&self, data: &[u8]) -> Result<Vec<u16>> {
        let szl_data = self.parse_read_szl_response(data)?;
        let mut ids = Vec::new();

        // Skip SZL header (4 bytes) and parse IDs
        if szl_data.len() >= 6 {
            let entry_len = BigEndian::read_u16(&szl_data[2..4]) as usize;
            let mut offset = 4;

            while offset + 2 <= szl_data.len() {
                let id = BigEndian::read_u16(&szl_data[offset..offset + 2]);
                ids.push(id);
                offset += entry_len.max(2);
            }
        }

        Ok(ids)
    }
}

// =============================================================================
// Helper Functions
// =============================================================================

/// Converts BCD byte to integer.
fn bcd_to_int(bcd: u8) -> u32 {
    ((bcd >> 4) * 10 + (bcd & 0x0F)) as u32
}

/// Converts integer to BCD byte.
fn int_to_bcd(value: u8) -> u8 {
    ((value / 10) << 4) | (value % 10)
}

// =============================================================================
// Standalone PLC Control PDU Builders
// =============================================================================

/// Builds a CopyRamToRom request PDU.
///
/// # Arguments
///
/// * `sequence` - PDU sequence number
/// * `timeout_ms` - Operation timeout in milliseconds
pub fn build_copy_ram_to_rom_request(sequence: u16, timeout_ms: u32) -> Vec<u8> {
    let mut buf = Vec::with_capacity(40);

    // S7 Header (10 bytes for request)
    buf.push(S7_PROTOCOL_ID);
    buf.push(PDU_TYPE_REQUEST);
    buf.extend_from_slice(&[0x00, 0x00]); // Reserved
    buf.extend_from_slice(&sequence.to_be_bytes()); // Sequence
    buf.extend_from_slice(&18u16.to_be_bytes()); // Param length
    buf.extend_from_slice(&2u16.to_be_bytes()); // Data length

    // Parameters (18 bytes)
    buf.push(FUNC_CONTROL); // Function = PLC control
    buf.extend_from_slice(&[0x00; 5]); // Unknown/reserved
    buf.extend_from_slice(&[0x00, 0x00]); // Part 1 length
    buf.push(0x0D); // Service name length
    buf.extend_from_slice(b"_MODU"); // Service name part
    
    // Extended parameters with timeout
    let timeout_param = timeout_ms / 100; // Convert to S7 time units
    buf.extend_from_slice(&(timeout_param as u16).to_be_bytes());

    buf
}

/// Builds a Compress request PDU.
///
/// # Arguments
///
/// * `sequence` - PDU sequence number
/// * `timeout_ms` - Operation timeout in milliseconds
pub fn build_compress_request(sequence: u16, timeout_ms: u32) -> Vec<u8> {
    let mut buf = Vec::with_capacity(40);

    // S7 Header (10 bytes for request)
    buf.push(S7_PROTOCOL_ID);
    buf.push(PDU_TYPE_REQUEST);
    buf.extend_from_slice(&[0x00, 0x00]); // Reserved
    buf.extend_from_slice(&sequence.to_be_bytes()); // Sequence
    buf.extend_from_slice(&18u16.to_be_bytes()); // Param length
    buf.extend_from_slice(&0u16.to_be_bytes()); // Data length

    // Parameters (18 bytes)
    buf.push(FUNC_CONTROL); // Function = PLC control
    buf.extend_from_slice(&[0x00; 5]); // Unknown/reserved
    buf.extend_from_slice(&[0x00, 0x00]); // Part 1 length
    buf.push(0x09); // Service name length
    buf.extend_from_slice(b"_GARB_LM"); // Garbage collect/compress service
    
    // Extended parameters with timeout (if needed)
    let _timeout_param = timeout_ms / 100;

    buf
}

/// Parses PLC control response (reusable standalone version).
///
/// # Arguments
///
/// * `data` - Response data bytes
pub fn parse_plc_control_response(data: &[u8]) -> Result<()> {
    if data.len() < 12 {
        return Err(Snap7Error::IsoShortPacket {
            expected: 12,
            actual: data.len(),
        });
    }

    if data[0] != S7_PROTOCOL_ID || data[1] != PDU_TYPE_RESPONSE {
        return Err(Snap7Error::InvalidPduIn);
    }

    let error_code = BigEndian::read_u16(&data[10..12]);
    if error_code != 0 {
        return Err(Snap7Error::from_s7_code(error_code));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_negotiate_request_format() {
        let mut client = Client::new();
        let request = client.build_negotiate_request();

        assert_eq!(request[0], S7_PROTOCOL_ID);
        assert_eq!(request[1], PDU_TYPE_REQUEST);
        assert_eq!(request[10], FUNC_NEGOTIATE);
    }

    #[test]
    fn test_read_area_request_format() {
        let mut client = Client::new();
        let request = client.build_read_area_request(Area::DB, 1, 0, 10, WordLen::Byte);

        assert_eq!(request[0], S7_PROTOCOL_ID);
        assert_eq!(request[1], PDU_TYPE_REQUEST);
        assert_eq!(request[10], FUNC_READ);
    }

    #[test]
    fn test_write_area_request_format() {
        let mut client = Client::new();
        let data = vec![0x01, 0x02, 0x03, 0x04];
        let request = client.build_write_area_request(Area::DB, 1, 0, WordLen::Byte, &data);

        assert_eq!(request[0], S7_PROTOCOL_ID);
        assert_eq!(request[1], PDU_TYPE_REQUEST);
        assert_eq!(request[10], FUNC_WRITE);
    }
}
