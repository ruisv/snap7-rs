//! Error types for the snap7-rs library.
//!
//! This module defines all error types used throughout the library,
//! following the error handling patterns established by thiserror.

use thiserror::Error;

/// Result type alias using Snap7Error.
pub type Result<T> = std::result::Result<T, Snap7Error>;

/// Main error type for snap7-rs library.
#[derive(Error, Debug)]
pub enum Snap7Error {
    // =========================================================================
    // ISO/TCP Layer Errors (0x000X0000)
    // =========================================================================
    /// Connection error during ISO/TCP handshake.
    #[error("ISO/TCP connection error: {0}")]
    IsoConnect(String),

    /// Disconnection error.
    #[error("ISO/TCP disconnection error: {0}")]
    IsoDisconnect(String),

    /// Invalid PDU format received.
    #[error("Invalid PDU format: {0}")]
    IsoInvalidPdu(String),

    /// Invalid data size for send/receive.
    #[error("Invalid data size: expected {expected}, got {actual}")]
    IsoInvalidDataSize { expected: usize, actual: usize },

    /// Null pointer passed to function.
    #[error("Null pointer error")]
    IsoNullPointer,

    /// Short packet received (incomplete data).
    #[error("Short packet received: expected {expected} bytes, got {actual}")]
    IsoShortPacket { expected: usize, actual: usize },

    /// Too many fragments without EoT flag.
    #[error("Too many ISO fragments: maximum {0} allowed")]
    IsoTooManyFragments(usize),

    /// PDU overflow - sum of fragments exceeded maximum.
    #[error("PDU overflow: data size {0} exceeds maximum")]
    IsoPduOverflow(usize),

    /// Error during send operation.
    #[error("ISO send error: {0}")]
    IsoSendPacket(String),

    /// Error during receive operation.
    #[error("ISO receive error: {0}")]
    IsoRecvPacket(String),

    /// Invalid TSAP parameters.
    #[error("Invalid TSAP parameters")]
    IsoInvalidParams,

    // =========================================================================
    // S7 Protocol Layer Errors (0x00X00000)
    // =========================================================================
    /// Client not connected to PLC.
    #[error("Client not connected")]
    NotConnected,

    /// Invalid connection mode.
    #[error("Invalid connection mode: {0}")]
    InvalidMode(String),

    /// Malformed input PDU.
    #[error("Malformed input PDU")]
    InvalidPduIn,

    /// Negotiation failed.
    #[error("PDU negotiation failed: {0}")]
    NegotiationFailed(String),

    /// Address out of range.
    #[error("Address out of range")]
    AddressOutOfRange,

    /// Invalid transport size.
    #[error("Invalid transport size")]
    InvalidTransportSize,

    /// Write data size mismatch.
    #[error("Write data size mismatch")]
    WriteDataSizeMismatch,

    /// Requested item not available.
    #[error("Item not available: {0}")]
    ItemNotAvailable(String),

    /// Invalid value.
    #[error("Invalid value")]
    InvalidValue,

    /// Password required.
    #[error("Password required")]
    NeedPassword,

    /// Invalid password.
    #[error("Invalid password")]
    InvalidPassword,

    /// No password to clear.
    #[error("No password to clear")]
    NoPasswordToClear,

    /// No password to set.
    #[error("No password to set")]
    NoPasswordToSet,

    /// Function not available.
    #[error("Function not available")]
    FunctionNotAvailable,

    /// Data exceeds PDU size.
    #[error("Data exceeds PDU size")]
    DataOverPdu,

    // =========================================================================
    // Client Errors
    // =========================================================================
    /// Job pending.
    #[error("Job pending")]
    JobPending,

    /// Job timeout.
    #[error("Job timeout after {0}ms")]
    JobTimeout(u64),

    /// Invalid block type.
    #[error("Invalid block type: {0}")]
    InvalidBlockType(i32),

    /// Invalid area.
    #[error("Invalid area: {0}")]
    InvalidArea(i32),

    /// Block not found.
    #[error("Block not found: {block_type:?} {block_number}")]
    BlockNotFound { block_type: i32, block_number: i32 },

    // =========================================================================
    // Server Errors
    // =========================================================================
    /// Server already running.
    #[error("Server already running")]
    ServerAlreadyRunning,

    /// Server not running.
    #[error("Server not running")]
    ServerNotRunning,

    /// Area not registered.
    #[error("Area not registered: {area:?} index {index}")]
    AreaNotRegistered { area: i32, index: i32 },

    /// Area already registered.
    #[error("Area already registered: {area:?} index {index}")]
    AreaAlreadyRegistered { area: i32, index: i32 },

    // =========================================================================
    // I/O Errors
    // =========================================================================
    /// Standard I/O error wrapper.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// Socket timeout.
    #[error("Socket timeout")]
    Timeout,

    /// Connection refused.
    #[error("Connection refused: {0}")]
    ConnectionRefused(String),

    /// Connection reset.
    #[error("Connection reset by peer")]
    ConnectionReset,

    // =========================================================================
    // Data Conversion Errors
    // =========================================================================
    /// Invalid UTF-8 string.
    #[error("Invalid UTF-8 string: {0}")]
    InvalidUtf8(#[from] std::string::FromUtf8Error),

    /// Invalid datetime format.
    #[error("Invalid datetime: {0}")]
    InvalidDateTime(String),

    /// Value out of range.
    #[error("Value out of range: {value} (expected {min}..{max})")]
    ValueOutOfRange {
        value: String,
        min: String,
        max: String,
    },

    /// Buffer too small.
    #[error("Buffer too small: need {needed} bytes, have {available}")]
    BufferTooSmall { needed: usize, available: usize },

    // =========================================================================
    // S7 Protocol Specific Error Codes
    // =========================================================================
    /// Raw S7 error code from PLC response.
    #[error("S7 error code 0x{code:04X}: {message}")]
    S7Protocol { code: u16, message: String },

    // =========================================================================
    // Other Errors
    // =========================================================================
    /// Generic error with custom message.
    #[error("{0}")]
    Other(String),
}

impl Snap7Error {
    /// Creates a new S7 protocol error from a raw error code.
    ///
    /// # Arguments
    ///
    /// * `code` - The raw S7 error code from PLC response.
    ///
    /// # Returns
    ///
    /// A `Snap7Error::S7Protocol` variant with the appropriate message.
    pub fn from_s7_code(code: u16) -> Self {
        let message = match code {
            0x0000 => "OK".to_string(),
            0x0005 => "Address out of range".to_string(),
            0x0006 => "Invalid transport size".to_string(),
            0x0007 => "Write data size mismatch".to_string(),
            0x000A => "Item not available".to_string(),
            0x8104 => "Function not available".to_string(),
            0x8500 => "Data over PDU".to_string(),
            0xD209 => "Item not available (1)".to_string(),
            0xD241 => "Need password".to_string(),
            0xD602 => "Invalid password".to_string(),
            0xD604 => "No password to clear".to_string(),
            0xD605 => "No password to set".to_string(),
            0xDC01 => "Invalid value".to_string(),
            _ => format!("Unknown error code 0x{:04X}", code),
        };
        Snap7Error::S7Protocol { code, message }
    }

    /// Checks if the error indicates a connection issue.
    pub fn is_connection_error(&self) -> bool {
        matches!(
            self,
            Snap7Error::IsoConnect(_)
                | Snap7Error::IsoDisconnect(_)
                | Snap7Error::NotConnected
                | Snap7Error::ConnectionRefused(_)
                | Snap7Error::ConnectionReset
                | Snap7Error::Timeout
        )
    }

    /// Checks if the error is a timeout.
    pub fn is_timeout(&self) -> bool {
        matches!(self, Snap7Error::Timeout | Snap7Error::JobTimeout(_))
    }
}

/// Error codes for ISO layer (matching C library).
pub mod iso_error_codes {
    /// Connection error mask.
    pub const ERR_ISO_CONNECT: u32 = 0x00010000;
    /// Disconnection error mask.
    pub const ERR_ISO_DISCONNECT: u32 = 0x00020000;
    /// Invalid PDU error mask.
    pub const ERR_ISO_INVALID_PDU: u32 = 0x00030000;
    /// Invalid data size error mask.
    pub const ERR_ISO_INVALID_DATA_SIZE: u32 = 0x00040000;
    /// Null pointer error mask.
    pub const ERR_ISO_NULL_POINTER: u32 = 0x00050000;
    /// Short packet error mask.
    pub const ERR_ISO_SHORT_PACKET: u32 = 0x00060000;
    /// Too many fragments error mask.
    pub const ERR_ISO_TOO_MANY_FRAGMENTS: u32 = 0x00070000;
    /// PDU overflow error mask.
    pub const ERR_ISO_PDU_OVERFLOW: u32 = 0x00080000;
    /// Send packet error mask.
    pub const ERR_ISO_SEND_PACKET: u32 = 0x00090000;
    /// Receive packet error mask.
    pub const ERR_ISO_RECV_PACKET: u32 = 0x000A0000;
    /// Invalid parameters error mask.
    pub const ERR_ISO_INVALID_PARAMS: u32 = 0x000B0000;
}

/// S7-specific return codes.
pub mod s7_return_codes {
    /// Success.
    pub const CODE_OK: u16 = 0x0000;
    /// Address out of range.
    pub const CODE_ADDRESS_OUT_OF_RANGE: u16 = 0x0005;
    /// Invalid transport size.
    pub const CODE_INVALID_TRANSPORT_SIZE: u16 = 0x0006;
    /// Write data size mismatch.
    pub const CODE_WRITE_DATA_SIZE_MISMATCH: u16 = 0x0007;
    /// Item not available.
    pub const CODE_RES_ITEM_NOT_AVAILABLE: u16 = 0x000A;
    /// Item not available (alternate).
    pub const CODE_RES_ITEM_NOT_AVAILABLE_1: u16 = 0xD209;
    /// Invalid value.
    pub const CODE_INVALID_VALUE: u16 = 0xDC01;
    /// Need password.
    pub const CODE_NEED_PASSWORD: u16 = 0xD241;
    /// Invalid password.
    pub const CODE_INVALID_PASSWORD: u16 = 0xD602;
    /// No password to clear.
    pub const CODE_NO_PASSWORD_TO_CLEAR: u16 = 0xD604;
    /// No password to set.
    pub const CODE_NO_PASSWORD_TO_SET: u16 = 0xD605;
    /// Function not available.
    pub const CODE_FUN_NOT_AVAILABLE: u16 = 0x8104;
    /// Data over PDU.
    pub const CODE_DATA_OVER_PDU: u16 = 0x8500;
}

/// Check if an S7 return code indicates success.
pub fn is_s7_ok(code: u16) -> bool {
    code == s7_return_codes::CODE_OK
}

/// Convert S7 return code to Result.
pub fn check_s7_code(code: u16) -> Result<()> {
    if is_s7_ok(code) {
        Ok(())
    } else {
        Err(Snap7Error::from_s7_code(code))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_display() {
        let err = Snap7Error::NotConnected;
        assert_eq!(err.to_string(), "Client not connected");
    }

    #[test]
    fn test_s7_error_code() {
        let err = Snap7Error::from_s7_code(0x0005);
        assert!(matches!(err, Snap7Error::S7Protocol { code: 0x0005, .. }));
    }

    #[test]
    fn test_is_connection_error() {
        assert!(Snap7Error::NotConnected.is_connection_error());
        assert!(Snap7Error::Timeout.is_connection_error());
        assert!(!Snap7Error::InvalidValue.is_connection_error());
    }

    #[test]
    fn test_check_s7_code() {
        assert!(check_s7_code(0x0000).is_ok());
        assert!(check_s7_code(0x0005).is_err());
    }
}
