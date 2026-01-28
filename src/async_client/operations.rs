//! Async client operations - PDU building and parsing.
//!
//! This module provides helper functions for building S7 PDUs
//! and parsing responses for the async client.

use byteorder::{BigEndian, ByteOrder, WriteBytesExt};

use crate::error::{Result, Snap7Error};
use crate::types::{Area, CpuStatus, WordLen};

/// S7 Protocol ID
const S7_PROTOCOL_ID: u8 = 0x32;
const PDU_TYPE_REQUEST: u8 = 0x01;
const PDU_TYPE_USERDATA: u8 = 0x07;

// Function codes
const FUNC_READ: u8 = 0x04;
const FUNC_WRITE: u8 = 0x05;
const FUNC_NEGOTIATE: u8 = 0xF0;
const FUNC_PLC_CONTROL: u8 = 0x28;
const FUNC_PLC_STOP: u8 = 0x29;

/// Wraps an S7 PDU in a COTP DT header.
pub fn wrap_cotp_dt(pdu: &[u8]) -> Vec<u8> {
    let mut result = Vec::with_capacity(3 + pdu.len());
    result.push(0x02); // COTP DT length
    result.push(0xF0); // PDU type: DT
    result.push(0x80); // Last data unit
    result.extend_from_slice(pdu);
    result
}

/// Builds a negotiate PDU request.
pub fn build_negotiate_request(sequence: u16, max_pdu: u16) -> Vec<u8> {
    let mut buf = Vec::with_capacity(25);

    // S7 header
    buf.push(S7_PROTOCOL_ID);
    buf.push(PDU_TYPE_REQUEST);
    buf.write_u16::<BigEndian>(0x0000).unwrap(); // Redundancy
    buf.write_u16::<BigEndian>(sequence).unwrap();
    buf.write_u16::<BigEndian>(8).unwrap(); // Parameter length
    buf.write_u16::<BigEndian>(0).unwrap(); // Data length

    // Parameters
    buf.push(FUNC_NEGOTIATE);
    buf.push(0x00);
    buf.write_u16::<BigEndian>(1).unwrap(); // Max jobs calling
    buf.write_u16::<BigEndian>(1).unwrap(); // Max jobs called
    buf.write_u16::<BigEndian>(max_pdu).unwrap(); // PDU length

    buf
}

/// Parses a negotiate response.
pub fn parse_negotiate_response(data: &[u8]) -> Result<u16> {
    if data.len() < 20 {
        return Err(Snap7Error::IsoInvalidPdu("Response too short".to_string()));
    }

    if data[0] != S7_PROTOCOL_ID {
        return Err(Snap7Error::IsoInvalidPdu("Invalid protocol ID".to_string()));
    }

    // Check for error
    let error_class = data[10];
    let error_code = data[11];
    if error_class != 0 || error_code != 0 {
        return Err(Snap7Error::S7Protocol {
            code: ((error_class as u16) << 8) | (error_code as u16),
            message: format!("Negotiate failed: class={}, code={}", error_class, error_code),
        });
    }

    // PDU length is at offset 18-19
    let pdu_length = BigEndian::read_u16(&data[18..20]);
    Ok(pdu_length)
}

/// Builds a read area request.
pub fn build_read_request(
    sequence: u16,
    area: Area,
    db_number: i32,
    start: i32,
    size: i32,
    word_len: WordLen,
) -> Vec<u8> {
    let mut buf = Vec::with_capacity(31);

    // Calculate bit address
    let bit_addr = start * 8;

    // S7 header
    buf.push(S7_PROTOCOL_ID);
    buf.push(PDU_TYPE_REQUEST);
    buf.write_u16::<BigEndian>(0x0000).unwrap();
    buf.write_u16::<BigEndian>(sequence).unwrap();
    buf.write_u16::<BigEndian>(14).unwrap(); // Parameter length
    buf.write_u16::<BigEndian>(0).unwrap(); // Data length

    // Read function
    buf.push(FUNC_READ);
    buf.push(0x01); // Item count

    // Item specification
    buf.push(0x12); // Var spec
    buf.push(0x0A); // Length of spec
    buf.push(0x10); // Syntax ID: S7ANY

    // Transport size
    let transport_size = match word_len {
        WordLen::Bit => 0x01,
        WordLen::Byte => 0x02,
        WordLen::Word => 0x04,
        WordLen::DWord => 0x06,
        WordLen::Real => 0x08,
        _ => 0x02,
    };
    buf.push(transport_size);

    buf.write_u16::<BigEndian>(size as u16).unwrap();
    buf.write_u16::<BigEndian>(db_number as u16).unwrap();
    buf.push(area as u8);

    // Address (3 bytes, big-endian)
    buf.push((bit_addr >> 16) as u8);
    buf.push((bit_addr >> 8) as u8);
    buf.push(bit_addr as u8);

    buf
}

/// Parses a read response.
pub fn parse_read_response(data: &[u8]) -> Result<Vec<u8>> {
    if data.len() < 15 {
        return Err(Snap7Error::IsoInvalidPdu("Response too short".to_string()));
    }

    if data[0] != S7_PROTOCOL_ID {
        return Err(Snap7Error::IsoInvalidPdu("Invalid protocol ID".to_string()));
    }

    // Check header error (bytes 10-11)
    let error_class = data[10];
    let error_code = data[11];
    if error_class != 0 || error_code != 0 {
        return Err(Snap7Error::S7Protocol {
            code: ((error_class as u16) << 8) | (error_code as u16),
            message: format!("Read failed: class={}, code={}", error_class, error_code),
        });
    }

    // Response structure:
    // [0-9]: S7 header (10 bytes)
    // [10-11]: Error class/code
    // [12..12+param_len]: Parameters
    // [12+param_len..]: Data (return_code, transport_size, length, data...)
    
    let param_len = BigEndian::read_u16(&data[6..8]) as usize;
    let data_start = 12 + param_len;

    if data.len() < data_start + 4 {
        return Err(Snap7Error::IsoInvalidPdu("Data section too short".to_string()));
    }

    // Check return code
    let return_code = data[data_start];
    if return_code != 0xFF {
        return Err(Snap7Error::S7Protocol {
            code: return_code as u16,
            message: format!("Read error: {}", return_code),
        });
    }

    // Get data length (in bits)
    let data_len_bits = BigEndian::read_u16(&data[data_start + 2..data_start + 4]);
    let data_len = (data_len_bits / 8) as usize;

    if data.len() < data_start + 4 + data_len {
        return Err(Snap7Error::IsoInvalidPdu("Incomplete data".to_string()));
    }

    Ok(data[data_start + 4..data_start + 4 + data_len].to_vec())
}

/// Builds a write area request.
pub fn build_write_request(
    sequence: u16,
    area: Area,
    db_number: i32,
    start: i32,
    word_len: WordLen,
    write_data: &[u8],
) -> Vec<u8> {
    let bit_addr = start * 8;
    let data_len = write_data.len();

    let mut buf = Vec::with_capacity(35 + data_len);

    // S7 header
    buf.push(S7_PROTOCOL_ID);
    buf.push(PDU_TYPE_REQUEST);
    buf.write_u16::<BigEndian>(0x0000).unwrap();
    buf.write_u16::<BigEndian>(sequence).unwrap();
    buf.write_u16::<BigEndian>(14).unwrap(); // Parameter length
    buf.write_u16::<BigEndian>((4 + data_len) as u16).unwrap(); // Data length

    // Write function
    buf.push(FUNC_WRITE);
    buf.push(0x01); // Item count

    // Item specification
    buf.push(0x12);
    buf.push(0x0A);
    buf.push(0x10);

    let transport_size = match word_len {
        WordLen::Bit => 0x01,
        WordLen::Byte => 0x02,
        WordLen::Word => 0x04,
        WordLen::DWord => 0x06,
        WordLen::Real => 0x08,
        _ => 0x02,
    };
    buf.push(transport_size);

    buf.write_u16::<BigEndian>(data_len as u16).unwrap();
    buf.write_u16::<BigEndian>(db_number as u16).unwrap();
    buf.push(area as u8);
    buf.push((bit_addr >> 16) as u8);
    buf.push((bit_addr >> 8) as u8);
    buf.push(bit_addr as u8);

    // Data section
    buf.push(0x00); // Return code (not used for request)
    buf.push(0x04); // Transport size: BYTE
    buf.write_u16::<BigEndian>((data_len * 8) as u16).unwrap(); // Length in bits
    buf.extend_from_slice(write_data);

    // Pad if odd length
    if data_len % 2 != 0 {
        buf.push(0x00);
    }

    buf
}

/// Parses a write response.
pub fn parse_write_response(data: &[u8]) -> Result<()> {
    if data.len() < 14 {
        return Err(Snap7Error::IsoInvalidPdu("Response too short".to_string()));
    }

    if data[0] != S7_PROTOCOL_ID {
        return Err(Snap7Error::IsoInvalidPdu("Invalid protocol ID".to_string()));
    }

    // Check header error (bytes 10-11 are error class and code)
    let error_class = data[10];
    let error_code = data[11];
    if error_class != 0 || error_code != 0 {
        return Err(Snap7Error::S7Protocol {
            code: ((error_class as u16) << 8) | (error_code as u16),
            message: format!("Write failed: class={}, code={}", error_class, error_code),
        });
    }

    // Response structure:
    // [0-9]: S7 header (10 bytes)
    // [10-11]: Error class/code (already checked above)
    // [12..12+param_len]: Parameters (function code, item count)
    // [12+param_len..]: Data (return code for each item)
    
    let param_len = BigEndian::read_u16(&data[6..8]) as usize;
    let data_start = 12 + param_len;  // Data section starts after header(12) + params

    if data.len() > data_start {
        let return_code = data[data_start];
        if return_code != 0xFF {
            return Err(Snap7Error::S7Protocol {
                code: return_code as u16,
                message: format!("Write error: {}", return_code),
            });
        }
    }

    Ok(())
}

/// Builds a PLC stop request.
pub fn build_plc_stop_request(sequence: u16) -> Vec<u8> {
    let mut buf = Vec::with_capacity(33);

    buf.push(S7_PROTOCOL_ID);
    buf.push(PDU_TYPE_REQUEST);
    buf.write_u16::<BigEndian>(0x0000).unwrap();
    buf.write_u16::<BigEndian>(sequence).unwrap();
    buf.write_u16::<BigEndian>(5).unwrap(); // Parameter length
    buf.write_u16::<BigEndian>(0).unwrap(); // Data length

    buf.push(FUNC_PLC_STOP);
    buf.push(0x00);
    buf.push(0x00);
    buf.push(0x00);
    buf.push(0x00);

    buf
}

/// Builds a PLC start request.
pub fn build_plc_start_request(sequence: u16, hot: bool) -> Vec<u8> {
    let param: &[u8] = if hot { b"P_PROGRAM" } else { b"_COLD" };

    let mut buf = Vec::with_capacity(30 + param.len());

    buf.push(S7_PROTOCOL_ID);
    buf.push(PDU_TYPE_REQUEST);
    buf.write_u16::<BigEndian>(0x0000).unwrap();
    buf.write_u16::<BigEndian>(sequence).unwrap();
    buf.write_u16::<BigEndian>((16 + param.len()) as u16).unwrap();
    buf.write_u16::<BigEndian>(0).unwrap();

    buf.push(FUNC_PLC_CONTROL);
    buf.push(0x00);
    buf.push(0x00);
    buf.push(0x00);
    buf.push(0x00);
    buf.push(0x00);
    buf.push(0xFD);
    buf.push(0x00);
    buf.push(0x00);
    buf.push(param.len() as u8);
    buf.extend_from_slice(param);

    buf
}

/// Parses a PLC control response.
pub fn parse_plc_control_response(data: &[u8]) -> Result<()> {
    if data.len() < 12 {
        return Err(Snap7Error::IsoInvalidPdu("Response too short".to_string()));
    }

    let error_class = data[10];
    let error_code = data[11];
    if error_class != 0 || error_code != 0 {
        return Err(Snap7Error::S7Protocol {
            code: ((error_class as u16) << 8) | (error_code as u16),
            message: format!("PLC control failed: class={}, code={}", error_class, error_code),
        });
    }

    Ok(())
}

/// Builds an SZL read request.
pub fn build_szl_request(sequence: u16, szl_id: u16, szl_index: u16) -> Vec<u8> {
    let mut buf = Vec::with_capacity(24);

    buf.push(S7_PROTOCOL_ID);
    buf.push(PDU_TYPE_USERDATA);
    buf.write_u16::<BigEndian>(0x0000).unwrap();
    buf.write_u16::<BigEndian>(sequence).unwrap();
    buf.write_u16::<BigEndian>(8).unwrap(); // Parameter length
    buf.write_u16::<BigEndian>(8).unwrap(); // Data length

    // Parameters
    buf.extend_from_slice(&[0x00, 0x01, 0x12]);
    buf.push(0x04);
    buf.push(0x11);
    buf.push(0x44);
    buf.push(0x01);
    buf.push(0x00);

    // Data
    buf.push(0xFF);
    buf.push(0x09);
    buf.write_u16::<BigEndian>(4).unwrap();
    buf.write_u16::<BigEndian>(szl_id).unwrap();
    buf.write_u16::<BigEndian>(szl_index).unwrap();

    buf
}

/// Parses a CPU state response.
pub fn parse_cpu_state_response(data: &[u8]) -> Result<CpuStatus> {
    if data.len() < 20 {
        return Err(Snap7Error::IsoInvalidPdu("Response too short".to_string()));
    }

    // Check for valid response
    if data[0] != S7_PROTOCOL_ID {
        return Err(Snap7Error::IsoInvalidPdu("Invalid protocol ID".to_string()));
    }

    // Find CPU status byte in SZL data
    // The status is usually in the SZL data portion
    let param_len = BigEndian::read_u16(&data[6..8]) as usize;
    let data_start = 10 + param_len;

    if data.len() > data_start + 10 {
        // Look for status byte
        for i in data_start..data.len().saturating_sub(4) {
            let val = data[i];
            if val == 0x08 {
                return Ok(CpuStatus::Run);
            } else if val == 0x04 {
                return Ok(CpuStatus::Stop);
            }
        }
    }

    Ok(CpuStatus::Unknown)
}
