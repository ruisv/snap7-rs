//! ISO/TCP Protocol Implementation (RFC 1006)
//!
//! This module implements the ISO/TCP protocol layer used by Siemens S7 PLCs.
//! It handles the TPKT header, COTP protocol, and PDU fragmentation.

pub mod packet;
mod socket;

pub use packet::{CotpConnect, CotpData, TpktHeader};
pub use socket::IsoTcpSocket;

/// Maximum length for Source and Destination TSAP.
pub const MAX_TSAP_LENGTH: usize = 16;

/// Maximum number of ISO fragments.
pub const MAX_ISO_FRAGMENTS: usize = 64;

/// ISO payload size.
pub const ISO_PAYLOAD_SIZE: usize = 4096;

/// ISO frame size (payload + header).
pub const ISO_FRAME_SIZE: usize = ISO_PAYLOAD_SIZE + 7; // TPKT(4) + COTP_DT(3)

/// TPKT version (always 3 for RFC 1006).
pub const TPKT_VERSION: u8 = 3;

/// PDU type codes.
pub mod pdu_type {
    /// Connection request.
    pub const CR: u8 = 0xE0;
    /// Connection confirm.
    pub const CC: u8 = 0xD0;
    /// Disconnect request.
    pub const DR: u8 = 0x80;
    /// Disconnect confirm.
    pub const DC: u8 = 0xC0;
    /// Data transfer.
    pub const DT: u8 = 0xF0;
}

/// End of transmission flag.
pub const PDU_EOT: u8 = 0x80;

/// COTP option codes.
pub mod cotp_option {
    /// PDU size option.
    pub const PDU_SIZE: u8 = 0xC0;
    /// Source TSAP option.
    pub const SRC_TSAP: u8 = 0xC1;
    /// Destination TSAP option.
    pub const DST_TSAP: u8 = 0xC2;
}
