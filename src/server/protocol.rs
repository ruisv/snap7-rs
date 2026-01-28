//! S7 Server protocol handling.
//!
//! This module provides functions for parsing S7 requests and building responses.

use byteorder::{BigEndian, ByteOrder, WriteBytesExt};


use crate::types::CpuStatus;

/// S7 Protocol constants
const S7_PROTOCOL_ID: u8 = 0x32;
const PDU_TYPE_REQUEST: u8 = 0x01;
const PDU_TYPE_RESPONSE: u8 = 0x03;
const PDU_TYPE_USERDATA: u8 = 0x07;

// S7 Functions
const FUNC_NEGOTIATE: u8 = 0xF0;
const FUNC_READ_AREA: u8 = 0x04;
const FUNC_WRITE_AREA: u8 = 0x05;
const FUNC_PLC_CONTROL: u8 = 0x28;
const FUNC_PLC_STOP: u8 = 0x29;

// Return codes
const RETURN_CODE_SUCCESS: u8 = 0xFF;
const RETURN_CODE_ERROR: u8 = 0x00;

/// Represents a parsed S7 request
#[derive(Debug)]
pub enum S7Request {
    /// PDU size negotiation
    Negotiate {
        /// Requested max jobs calling
        max_jobs_calling: u16,
        /// Requested max jobs called
        max_jobs_called: u16,
        /// Requested PDU length
        pdu_length: u16,
    },
    /// Read area request
    ReadArea {
        /// Area identifier
        area: u8,
        /// DB number (for DB area)
        db_number: u16,
        /// Start address
        start: u32,
        /// Number of elements to read
        length: u16,
        /// Transport size
        transport_size: u8,
    },
    /// Write area request
    WriteArea {
        /// Area identifier
        area: u8,
        /// DB number
        db_number: u16,
        /// Start address
        start: u32,
        /// Data to write
        data: Vec<u8>,
        /// Transport size
        transport_size: u8,
    },
    /// Get CPU state request
    GetCpuState,
    /// PLC control (start/stop)
    PlcControl {
        /// Control type
        command: String,
    },
    /// PLC stop
    PlcStop,
    /// Unknown request
    Unknown {
        /// Function code
        function: u8,
    },
}

/// Parses an S7 request PDU
pub fn parse_s7_request(data: &[u8]) -> Option<S7Request> {
    if data.len() < 10 {
        return None;
    }

    // Validate S7 protocol ID
    if data[0] != S7_PROTOCOL_ID {
        return None;
    }

    let pdu_type = data[1];
    let param_len = BigEndian::read_u16(&data[6..8]) as usize;

    if data.len() < 10 + param_len {
        return None;
    }

    let params = &data[10..10 + param_len];
    
    match pdu_type {
        PDU_TYPE_REQUEST => parse_request(params, data),
        PDU_TYPE_USERDATA => parse_userdata_request(params, data),
        _ => None,
    }
}

fn parse_request(params: &[u8], full_data: &[u8]) -> Option<S7Request> {
    if params.is_empty() {
        return None;
    }

    let function = params[0];

    match function {
        FUNC_NEGOTIATE => parse_negotiate_request(params),
        FUNC_READ_AREA => parse_read_area_request(params),
        FUNC_WRITE_AREA => parse_write_area_request(params, full_data),
        FUNC_PLC_CONTROL => parse_plc_control_request(params),
        FUNC_PLC_STOP => Some(S7Request::PlcStop),
        _ => Some(S7Request::Unknown { function }),
    }
}

fn parse_negotiate_request(params: &[u8]) -> Option<S7Request> {
    if params.len() < 8 {
        return None;
    }

    Some(S7Request::Negotiate {
        max_jobs_calling: BigEndian::read_u16(&params[2..4]),
        max_jobs_called: BigEndian::read_u16(&params[4..6]),
        pdu_length: BigEndian::read_u16(&params[6..8]),
    })
}

fn parse_read_area_request(params: &[u8]) -> Option<S7Request> {
    if params.len() < 12 {
        return None;
    }

    // Skip function byte and item count
    let item_start = 2;
    
    // Parse first item (we only handle single item for now)
    if params.len() < item_start + 10 {
        return None;
    }

    let item = &params[item_start..];
    
    // Item structure: spec_type,addr_len,syntax_id,transport_size,length,db_num,area,addr
    let transport_size = item[3];
    let length = BigEndian::read_u16(&item[4..6]);
    let db_number = BigEndian::read_u16(&item[6..8]);
    let area = item[8];
    let start = (item[9] as u32) << 16 | (item[10] as u32) << 8 | item[11] as u32;

    Some(S7Request::ReadArea {
        area,
        db_number,
        start: start / 8, // Convert bit address to byte address
        length,
        transport_size,
    })
}

fn parse_write_area_request(params: &[u8], full_data: &[u8]) -> Option<S7Request> {
    if params.len() < 12 {
        return None;
    }

    let item_start = 2;
    let item = &params[item_start..];
    
    if item.len() < 10 {
        return None;
    }

    let transport_size = item[3];
    let _length = BigEndian::read_u16(&item[4..6]);
    let db_number = BigEndian::read_u16(&item[6..8]);
    let area = item[8];
    let start = (item[9] as u32) << 16 | (item[10] as u32) << 8 | item[11] as u32;

    // Get data from data portion of PDU
    let param_len = BigEndian::read_u16(&full_data[6..8]) as usize;
    let data_len = BigEndian::read_u16(&full_data[8..10]) as usize;
    let data_start = 10 + param_len;
    
    if full_data.len() < data_start + data_len || data_len < 4 {
        return None;
    }

    // Data format: return_code, transport_size, length (2 bytes), data...
    let actual_data = &full_data[data_start + 4..data_start + data_len];

    Some(S7Request::WriteArea {
        area,
        db_number,
        start: start / 8,
        data: actual_data.to_vec(),
        transport_size,
    })
}

fn parse_plc_control_request(params: &[u8]) -> Option<S7Request> {
    if params.len() < 4 {
        return None;
    }

    // Extract command string
    let command = if params.len() > 10 {
        String::from_utf8_lossy(&params[10..]).to_string()
    } else {
        "P_PROGRAM".to_string()
    };

    Some(S7Request::PlcControl { command })
}

fn parse_userdata_request(params: &[u8], _full_data: &[u8]) -> Option<S7Request> {
    if params.len() < 8 {
        return None;
    }

    // Userdata type/subtype
    let subfunction = params[5];

    match subfunction {
        0x01 => Some(S7Request::GetCpuState), // Read SZL
        _ => Some(S7Request::Unknown { function: 0x07 }),
    }
}

/// Builds a negotiate response PDU
pub fn build_negotiate_response(
    sequence: u16,
    max_jobs_calling: u16,
    max_jobs_called: u16,
    pdu_length: u16,
) -> Vec<u8> {
    let mut buf = Vec::with_capacity(25);

    buf.push(S7_PROTOCOL_ID);
    buf.push(PDU_TYPE_RESPONSE);
    buf.write_u16::<BigEndian>(0x0000).unwrap();
    buf.write_u16::<BigEndian>(sequence).unwrap();
    buf.write_u16::<BigEndian>(8).unwrap(); // Param length
    buf.write_u16::<BigEndian>(0).unwrap(); // Data length
    buf.write_u16::<BigEndian>(0).unwrap(); // Error code

    // Parameters
    buf.push(FUNC_NEGOTIATE);
    buf.push(0x00);
    buf.write_u16::<BigEndian>(max_jobs_calling).unwrap();
    buf.write_u16::<BigEndian>(max_jobs_called).unwrap();
    buf.write_u16::<BigEndian>(pdu_length).unwrap();

    buf
}

/// Builds a read area response PDU
pub fn build_read_area_response(sequence: u16, data: &[u8]) -> Vec<u8> {
    let mut buf = Vec::with_capacity(18 + data.len());

    buf.push(S7_PROTOCOL_ID);
    buf.push(PDU_TYPE_RESPONSE);
    buf.write_u16::<BigEndian>(0x0000).unwrap();
    buf.write_u16::<BigEndian>(sequence).unwrap();
    buf.write_u16::<BigEndian>(2).unwrap(); // Param length
    buf.write_u16::<BigEndian>((4 + data.len()) as u16).unwrap(); // Data length
    buf.write_u16::<BigEndian>(0).unwrap(); // Error code

    // Parameters
    buf.push(FUNC_READ_AREA);
    buf.push(0x01); // Item count

    // Data
    buf.push(RETURN_CODE_SUCCESS);
    buf.push(0x04); // Transport size: byte/word/dword
    buf.write_u16::<BigEndian>((data.len() * 8) as u16).unwrap(); // Length in bits
    buf.extend_from_slice(data);

    // Pad to even length
    if data.len() % 2 != 0 {
        buf.push(0x00);
    }

    buf
}

/// Builds a read area error response
pub fn build_read_area_error_response(sequence: u16, error_code: u8) -> Vec<u8> {
    let mut buf = Vec::with_capacity(15);

    buf.push(S7_PROTOCOL_ID);
    buf.push(PDU_TYPE_RESPONSE);
    buf.write_u16::<BigEndian>(0x0000).unwrap();
    buf.write_u16::<BigEndian>(sequence).unwrap();
    buf.write_u16::<BigEndian>(2).unwrap(); // Param length
    buf.write_u16::<BigEndian>(1).unwrap(); // Data length
    buf.write_u16::<BigEndian>(0).unwrap(); // Error code

    // Parameters
    buf.push(FUNC_READ_AREA);
    buf.push(0x01); // Item count

    // Data - error code
    buf.push(error_code);

    buf
}

/// Builds a write area response PDU
pub fn build_write_area_response(sequence: u16, success: bool) -> Vec<u8> {
    let mut buf = Vec::with_capacity(14);

    buf.push(S7_PROTOCOL_ID);
    buf.push(PDU_TYPE_RESPONSE);
    buf.write_u16::<BigEndian>(0x0000).unwrap();
    buf.write_u16::<BigEndian>(sequence).unwrap();
    buf.write_u16::<BigEndian>(2).unwrap(); // Param length
    buf.write_u16::<BigEndian>(1).unwrap(); // Data length
    buf.write_u16::<BigEndian>(0).unwrap(); // Error code

    // Parameters
    buf.push(FUNC_WRITE_AREA);
    buf.push(0x01); // Item count

    // Data - return code
    buf.push(if success { RETURN_CODE_SUCCESS } else { RETURN_CODE_ERROR });

    buf
}

/// Builds a CPU state response
pub fn build_cpu_state_response(sequence: u16, state: CpuStatus) -> Vec<u8> {
    let mut buf = Vec::with_capacity(40);

    buf.push(S7_PROTOCOL_ID);
    buf.push(PDU_TYPE_USERDATA);
    buf.write_u16::<BigEndian>(0x0000).unwrap();
    buf.write_u16::<BigEndian>(sequence).unwrap();
    buf.write_u16::<BigEndian>(8).unwrap(); // Param length
    buf.write_u16::<BigEndian>(16).unwrap(); // Data length

    // Parameters
    buf.extend_from_slice(&[0x00, 0x01, 0x12]);
    buf.push(0x04);
    buf.push(0x81); // Type response
    buf.push(0x04); // Subfunction: CPU
    buf.push(0x00);
    buf.push(0x00);

    // Data
    buf.push(RETURN_CODE_SUCCESS);
    buf.push(0x09); // Transport size
    buf.write_u16::<BigEndian>(12).unwrap();

    // SZL data for CPU state
    let state_byte = match state {
        CpuStatus::Run => 0x08,
        CpuStatus::Stop => 0x04,
        CpuStatus::Unknown => 0x00,
    };

    buf.extend_from_slice(&[0x00, 0x00]); // SZL ID
    buf.extend_from_slice(&[0x00, 0x01]); // Index
    buf.write_u16::<BigEndian>(4).unwrap(); // SZL length
    buf.write_u16::<BigEndian>(1).unwrap(); // Count
    buf.push(state_byte);
    buf.push(0x00);
    buf.push(0x00);
    buf.push(0x00);

    buf
}

/// Builds a PLC control response
pub fn build_plc_control_response(sequence: u16) -> Vec<u8> {
    let mut buf = Vec::with_capacity(14);

    buf.push(S7_PROTOCOL_ID);
    buf.push(PDU_TYPE_RESPONSE);
    buf.write_u16::<BigEndian>(0x0000).unwrap();
    buf.write_u16::<BigEndian>(sequence).unwrap();
    buf.write_u16::<BigEndian>(1).unwrap(); // Param length
    buf.write_u16::<BigEndian>(0).unwrap(); // Data length
    buf.write_u16::<BigEndian>(0).unwrap(); // Error code

    // Parameters
    buf.push(FUNC_PLC_CONTROL);

    buf
}

/// Builds an error response for unknown requests
pub fn build_error_response(sequence: u16, function: u8, error_code: u16) -> Vec<u8> {
    let mut buf = Vec::with_capacity(14);

    buf.push(S7_PROTOCOL_ID);
    buf.push(PDU_TYPE_RESPONSE);
    buf.write_u16::<BigEndian>(0x0000).unwrap();
    buf.write_u16::<BigEndian>(sequence).unwrap();
    buf.write_u16::<BigEndian>(1).unwrap(); // Param length
    buf.write_u16::<BigEndian>(0).unwrap(); // Data length
    buf.write_u16::<BigEndian>(error_code).unwrap(); // Error code

    // Parameters
    buf.push(function);

    buf
}



#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_negotiate_response() {
        let response = build_negotiate_response(1, 1, 1, 480);
        assert_eq!(response[0], S7_PROTOCOL_ID);
        assert_eq!(response[1], PDU_TYPE_RESPONSE);
    }

    #[test]
    fn test_build_read_area_response() {
        let data = vec![0x01, 0x02, 0x03, 0x04];
        let response = build_read_area_response(1, &data);
        assert_eq!(response[0], S7_PROTOCOL_ID);
        assert!(response.len() > 14);
    }

    #[test]
    fn test_build_write_area_response() {
        let response = build_write_area_response(1, true);
        assert_eq!(response[0], S7_PROTOCOL_ID);
        assert_eq!(response.last(), Some(&RETURN_CODE_SUCCESS));
    }
}
