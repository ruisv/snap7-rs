//! Core type definitions for snap7-rs.
//!
//! This module contains all the S7-specific types, enums, and structures
//! used for PLC communication. These types mirror the C library types
//! and provide safe Rust abstractions.

use num_derive::{FromPrimitive, ToPrimitive};
use std::fmt;

// =============================================================================
// Constants
// =============================================================================

/// Maximum number of variables in multi-read/write operations.
pub const MAX_VARS: usize = 20;

/// Default ISO/TCP port.
pub const ISO_TCP_PORT: u16 = 102;

/// Maximum buffer size.
pub const BUFFER_SIZE: usize = 65536;

/// ISO payload size.
pub const ISO_PAYLOAD_SIZE: usize = 4096;

// =============================================================================
// Area Types
// =============================================================================

/// S7 memory area identifiers.
///
/// These values are used to specify which memory area of the PLC to access.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, FromPrimitive, ToPrimitive)]
#[repr(u8)]
pub enum Area {
    /// Process inputs.
    PE = 0x81,
    /// Process outputs.
    PA = 0x82,
    /// Merkers (flags/markers).
    MK = 0x83,
    /// Data blocks.
    DB = 0x84,
    /// Counters.
    CT = 0x1C,
    /// Timers.
    TM = 0x1D,
}

impl Area {
    /// Returns the appropriate word length for this area.
    pub fn word_len(&self) -> WordLen {
        match self {
            Area::TM => WordLen::Timer,
            Area::CT => WordLen::Counter,
            _ => WordLen::Byte,
        }
    }

    /// Returns the area code as u8.
    pub fn as_u8(&self) -> u8 {
        *self as u8
    }
}

impl fmt::Display for Area {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Area::PE => write!(f, "PE (Inputs)"),
            Area::PA => write!(f, "PA (Outputs)"),
            Area::MK => write!(f, "MK (Markers)"),
            Area::DB => write!(f, "DB (Data Blocks)"),
            Area::CT => write!(f, "CT (Counters)"),
            Area::TM => write!(f, "TM (Timers)"),
        }
    }
}

/// Server area identifiers.
///
/// Note: These values are different from the normal Area IDs and are
/// used specifically for server operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, FromPrimitive, ToPrimitive)]
#[repr(u8)]
pub enum ServerArea {
    /// Process inputs.
    PE = 0,
    /// Process outputs.
    PA = 1,
    /// Merkers.
    MK = 2,
    /// Counters.
    CT = 3,
    /// Timers.
    TM = 4,
    /// Data blocks.
    DB = 5,
}

// =============================================================================
// Word Length Types
// =============================================================================

/// S7 word length specifiers.
///
/// Defines the data type/size for read/write operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, FromPrimitive, ToPrimitive)]
#[repr(u8)]
pub enum WordLen {
    /// Single bit.
    Bit = 0x01,
    /// 8-bit byte.
    Byte = 0x02,
    /// 8-bit character.
    Char = 0x03,
    /// 16-bit word.
    Word = 0x04,
    /// 16-bit signed integer.
    Int = 0x05,
    /// 32-bit double word.
    DWord = 0x06,
    /// 32-bit signed integer.
    DInt = 0x07,
    /// 32-bit floating point.
    Real = 0x08,
    /// Counter value.
    Counter = 0x1C,
    /// Timer value.
    Timer = 0x1D,
}

impl WordLen {
    /// Returns the size in bytes for this word length.
    pub fn size(&self) -> usize {
        match self {
            WordLen::Bit => 1,
            WordLen::Byte => 1,
            WordLen::Char => 1,
            WordLen::Word => 2,
            WordLen::Int => 2,
            WordLen::DWord => 4,
            WordLen::DInt => 4,
            WordLen::Real => 4,
            WordLen::Counter => 2,
            WordLen::Timer => 2,
        }
    }

    /// Returns the word length code as u8.
    pub fn as_u8(&self) -> u8 {
        *self as u8
    }
}

impl fmt::Display for WordLen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self)
    }
}

// =============================================================================
// Block Types
// =============================================================================

/// S7 block types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, FromPrimitive, ToPrimitive)]
#[repr(u8)]
pub enum Block {
    /// Organization block.
    OB = 0x38,
    /// Data block.
    DB = 0x41,
    /// System data block.
    SDB = 0x42,
    /// Function.
    FC = 0x43,
    /// System function.
    SFC = 0x44,
    /// Function block.
    FB = 0x45,
    /// System function block.
    SFB = 0x46,
}

impl Block {
    /// Returns the block type code as i32 for C compatibility.
    pub fn as_i32(&self) -> i32 {
        *self as i32
    }

    /// Returns the file character for this block type.
    ///
    /// Used in upload/download protocol messages.
    pub fn as_file_char(&self) -> u8 {
        match self {
            Block::OB => b'A',
            Block::DB => b'B',
            Block::SDB => b'C',
            Block::FC => b'D',
            Block::SFC => b'E',
            Block::FB => b'F',
            Block::SFB => b'G',
        }
    }

    /// Returns the SubBlock equivalent for upload/download operations.
    pub fn as_sub_block(&self) -> SubBlock {
        match self {
            Block::OB => SubBlock::OB,
            Block::DB => SubBlock::DB,
            Block::SDB => SubBlock::SDB,
            Block::FC => SubBlock::FC,
            Block::SFC => SubBlock::SFC,
            Block::FB => SubBlock::FB,
            Block::SFB => SubBlock::SFB,
        }
    }
}

impl fmt::Display for Block {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self)
    }
}

/// Sub-block types used in upload/download operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, FromPrimitive, ToPrimitive)]
#[repr(u8)]
pub enum SubBlock {
    /// Organization block.
    OB = 0x08,
    /// Data block.
    DB = 0x0A,
    /// System data block.
    SDB = 0x0B,
    /// Function.
    FC = 0x0C,
    /// System function.
    SFC = 0x0D,
    /// Function block.
    FB = 0x0E,
    /// System function block.
    SFB = 0x0F,
}

// =============================================================================
// Block Languages
// =============================================================================

/// Programming languages for blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, FromPrimitive, ToPrimitive)]
#[repr(u8)]
pub enum BlockLang {
    /// Instruction list (AWL/STL).
    Awl = 0x01,
    /// Ladder diagram.
    Kop = 0x02,
    /// Function block diagram.
    Fup = 0x03,
    /// Structured control language.
    Scl = 0x04,
    /// Data block.
    Db = 0x05,
    /// Graph.
    Graph = 0x06,
    /// System data block.
    Sdb = 0x11,
}

// =============================================================================
// CPU Status
// =============================================================================

/// PLC CPU status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, FromPrimitive, ToPrimitive)]
#[repr(u8)]
pub enum CpuStatus {
    /// Status unknown.
    Unknown = 0x00,
    /// CPU stopped.
    Stop = 0x04,
    /// CPU running.
    Run = 0x08,
}

impl CpuStatus {
    /// Returns a human-readable status name.
    pub fn name(&self) -> &'static str {
        match self {
            CpuStatus::Unknown => "S7CpuStatusUnknown",
            CpuStatus::Stop => "S7CpuStatusStop",
            CpuStatus::Run => "S7CpuStatusRun",
        }
    }
}

impl fmt::Display for CpuStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name())
    }
}

/// Server status values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, FromPrimitive, ToPrimitive)]
#[repr(u8)]
pub enum ServerStatus {
    /// Server stopped.
    Stopped = 0,
    /// Server running.
    Running = 1,
    /// Server error.
    Error = 2,
}

impl ServerStatus {
    /// Returns a human-readable status name.
    pub fn name(&self) -> &'static str {
        match self {
            ServerStatus::Stopped => "SrvStopped",
            ServerStatus::Running => "SrvRunning",
            ServerStatus::Error => "SrvError",
        }
    }
}

impl fmt::Display for ServerStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name())
    }
}

// =============================================================================
// Parameters
// =============================================================================

/// Client/Server parameters that can be set or retrieved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, FromPrimitive, ToPrimitive)]
#[repr(i32)]
pub enum Parameter {
    /// Local TCP port.
    LocalPort = 1,
    /// Remote TCP port.
    RemotePort = 2,
    /// Ping timeout in milliseconds.
    PingTimeout = 3,
    /// Send timeout in milliseconds.
    SendTimeout = 4,
    /// Receive timeout in milliseconds.
    RecvTimeout = 5,
    /// Work interval in milliseconds.
    WorkInterval = 6,
    /// Source reference.
    SrcRef = 7,
    /// Destination reference.
    DstRef = 8,
    /// Source TSAP.
    SrcTSap = 9,
    /// PDU request size.
    PduRequest = 10,
    /// Maximum number of clients (server only).
    MaxClients = 11,
    /// Binary send timeout.
    BSendTimeout = 12,
    /// Binary receive timeout.
    BRecvTimeout = 13,
    /// Recovery time.
    RecoveryTime = 14,
    /// Keep-alive time.
    KeepAliveTime = 15,
}

impl Parameter {
    /// Returns the parameter code as i32.
    pub fn as_i32(&self) -> i32 {
        *self as i32
    }

    /// Returns the size of the parameter value in bytes.
    pub fn value_size(&self) -> usize {
        match self {
            Parameter::LocalPort
            | Parameter::RemotePort
            | Parameter::SrcRef
            | Parameter::DstRef
            | Parameter::SrcTSap => 2, // u16
            Parameter::PingTimeout
            | Parameter::SendTimeout
            | Parameter::RecvTimeout
            | Parameter::WorkInterval
            | Parameter::PduRequest
            | Parameter::MaxClients
            | Parameter::BSendTimeout
            | Parameter::BRecvTimeout => 4, // i32
            Parameter::RecoveryTime | Parameter::KeepAliveTime => 4, // u32
        }
    }
}

// =============================================================================
// Data Structures
// =============================================================================

/// CPU information structure.
#[derive(Debug, Clone, Default)]
pub struct CpuInfo {
    /// Module type name (e.g., "CPU 315-2 PN/DP").
    pub module_type_name: String,
    /// Serial number.
    pub serial_number: String,
    /// AS name.
    pub as_name: String,
    /// Copyright string.
    pub copyright: String,
    /// Module name.
    pub module_name: String,
}

impl fmt::Display for CpuInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "<S7CpuInfo ModuleTypeName: {} SerialNumber: {} ASName: {} Copyright: {} ModuleName: {}>",
            self.module_type_name, self.serial_number, self.as_name, self.copyright, self.module_name
        )
    }
}

/// Communication processor information.
#[derive(Debug, Clone, Default)]
pub struct CpInfo {
    /// Maximum PDU length in bytes.
    pub max_pdu_length: u16,
    /// Maximum connections allowed.
    pub max_connections: u16,
    /// Maximum MPI rate (deprecated).
    pub max_mpi_rate: u16,
    /// Maximum bus rate.
    pub max_bus_rate: u16,
}

impl fmt::Display for CpInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "<S7CpInfo MaxPduLength: {} MaxConnections: {} MaxMpiRate: {} MaxBusRate: {}>",
            self.max_pdu_length, self.max_connections, self.max_mpi_rate, self.max_bus_rate
        )
    }
}

/// Order code structure.
#[derive(Debug, Clone, Default)]
pub struct OrderCode {
    /// Order code string.
    pub order_code: String,
    /// Version part 1.
    pub v1: u8,
    /// Version part 2.
    pub v2: u8,
    /// Version part 3.
    pub v3: u8,
}

impl fmt::Display for OrderCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "<S7OrderCode OrderCode: {} Version: {}.{}.{}>",
            self.order_code, self.v1, self.v2, self.v3
        )
    }
}

/// Block list structure showing counts of each block type.
#[derive(Debug, Clone, Default)]
pub struct BlocksList {
    /// Number of OB blocks.
    pub ob_count: i32,
    /// Number of FB blocks.
    pub fb_count: i32,
    /// Number of FC blocks.
    pub fc_count: i32,
    /// Number of SFB blocks.
    pub sfb_count: i32,
    /// Number of SFC blocks.
    pub sfc_count: i32,
    /// Number of DB blocks.
    pub db_count: i32,
    /// Number of SDB blocks.
    pub sdb_count: i32,
}

impl fmt::Display for BlocksList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "<block list count OB: {} FB: {} FC: {} SFB: {} SFC: 0x{:X} DB: {} SDB: {}>",
            self.ob_count,
            self.fb_count,
            self.fc_count,
            self.sfb_count,
            self.sfc_count,
            self.db_count,
            self.sdb_count
        )
    }
}

/// Detailed block information.
#[derive(Debug, Clone, Default)]
pub struct BlockInfo {
    /// Block type.
    pub blk_type: i32,
    /// Block number.
    pub blk_number: i32,
    /// Block language.
    pub blk_lang: i32,
    /// Block flags.
    pub blk_flags: i32,
    /// MC7 code size.
    pub mc7_size: i32,
    /// Load memory size.
    pub load_size: i32,
    /// Local data size.
    pub local_data: i32,
    /// SBB length.
    pub sbb_length: i32,
    /// Checksum.
    pub checksum: i32,
    /// Version.
    pub version: i32,
    /// Code date (YYYY/MM/DD).
    pub code_date: String,
    /// Interface date (YYYY/MM/DD).
    pub intf_date: String,
    /// Author name.
    pub author: String,
    /// Family name.
    pub family: String,
    /// Header name.
    pub header: String,
}

impl fmt::Display for BlockInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Block type: {}\n\
             Block number: {}\n\
             Block language: {}\n\
             Block flags: {}\n\
             MC7Size: {}\n\
             Load memory size: {}\n\
             Local data: {}\n\
             SBB Length: {}\n\
             Checksum: {}\n\
             Version: {}\n\
             Code date: {}\n\
             Interface date: {}\n\
             Author: {}\n\
             Family: {}\n\
             Header: {}",
            self.blk_type,
            self.blk_number,
            self.blk_lang,
            self.blk_flags,
            self.mc7_size,
            self.load_size,
            self.local_data,
            self.sbb_length,
            self.checksum,
            self.version,
            self.code_date,
            self.intf_date,
            self.author,
            self.family,
            self.header
        )
    }
}

/// Data item for multi-variable read/write operations.
#[derive(Debug, Clone)]
pub struct DataItem {
    /// Memory area.
    pub area: Area,
    /// Word length/type.
    pub word_len: WordLen,
    /// Result code.
    pub result: i32,
    /// DB number (only for Area::DB).
    pub db_number: i32,
    /// Start address.
    pub start: i32,
    /// Amount of items.
    pub amount: i32,
    /// Data buffer.
    pub data: Vec<u8>,
}

impl Default for DataItem {
    fn default() -> Self {
        Self {
            area: Area::DB,
            word_len: WordLen::Byte,
            result: 0,
            db_number: 0,
            start: 0,
            amount: 0,
            data: Vec::new(),
        }
    }
}

/// Protection information structure.
#[derive(Debug, Clone, Default)]
pub struct Protection {
    /// Key switch position.
    pub sch_schal: u16,
    /// Password level.
    pub sch_par: u16,
    /// Protection level.
    pub sch_rel: u16,
    /// Key switch mode.
    pub bart_sch: u16,
    /// Startup switch position.
    pub anl_sch: u16,
}

/// Server event structure.
#[derive(Debug, Clone, Default)]
pub struct ServerEvent {
    /// Event time (Unix timestamp).
    pub evt_time: u64,
    /// Event sender (client IP as integer).
    pub evt_sender: i32,
    /// Event code.
    pub evt_code: u32,
    /// Return code.
    pub evt_ret_code: u16,
    /// Parameter 1.
    pub evt_param1: u16,
    /// Parameter 2.
    pub evt_param2: u16,
    /// Parameter 3.
    pub evt_param3: u16,
    /// Parameter 4.
    pub evt_param4: u16,
}

impl fmt::Display for ServerEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "<event time: {} sender: {} code: {} return code: {} param1: {} param2: {} param3: {} param4: {}>",
            self.evt_time,
            self.evt_sender,
            self.evt_code,
            self.evt_ret_code,
            self.evt_param1,
            self.evt_param2,
            self.evt_param3,
            self.evt_param4
        )
    }
}

impl ServerEvent {
    /// Returns a human-readable description of the event.
    pub fn event_text(&self) -> String {
        let code_text = match self.evt_code {
            0x00000001 => "PDU incoming",
            0x00010000 => "Client connect request",
            0x00020000 => "Client disconnected",
            0x00040000 => "Read request",
            0x00080000 => "Write request",
            0x00100000 => "Negotiation request",
            0x00200000 => "Start request",
            0x00400000 => "Stop request",
            0x00800000 => "Upload request",
            0x01000000 => "Download request",
            0x02000000 => "Delete block request",
            0x04000000 => "List blocks request",
            0x08000000 => "Get block info request",
            0x10000000 => "CPU info request",
            0x20000000 => "SZL request",
            0x40000000 => "Clock read request",
            0x80000000 => "Clock write request",
            _ => "Unknown event",
        };
        format!("{} (code: 0x{:08X})", code_text, self.evt_code)
    }

    /// Returns the client IP address as a string.
    pub fn sender_ip(&self) -> String {
        let ip = self.evt_sender as u32;
        format!(
            "{}.{}.{}.{}",
            (ip >> 24) & 0xFF,
            (ip >> 16) & 0xFF,
            (ip >> 8) & 0xFF,
            ip & 0xFF
        )
    }
}

/// Server event codes.
pub mod event_codes {
    /// PDU incoming.
    pub const EV_PDU_INCOMING: u32 = 0x00000001;
    /// Client connect.
    pub const EV_CLIENT_CONNECT: u32 = 0x00010000;
    /// Client disconnect.
    pub const EV_CLIENT_DISCONNECT: u32 = 0x00020000;
    /// Read request.
    pub const EV_READ_REQUEST: u32 = 0x00040000;
    /// Write request.
    pub const EV_WRITE_REQUEST: u32 = 0x00080000;
    /// Negotiation request.
    pub const EV_NEGOTIATE: u32 = 0x00100000;
    /// Start request.
    pub const EV_START: u32 = 0x00200000;
    /// Stop request.
    pub const EV_STOP: u32 = 0x00400000;
    /// Upload request.
    pub const EV_UPLOAD: u32 = 0x00800000;
    /// Download request.
    pub const EV_DOWNLOAD: u32 = 0x01000000;
    /// Delete block request.
    pub const EV_DELETE_BLOCK: u32 = 0x02000000;
    /// List blocks request.
    pub const EV_LIST_BLOCKS: u32 = 0x04000000;
    /// Get block info request.
    pub const EV_BLOCK_INFO: u32 = 0x08000000;
    /// CPU info request.
    pub const EV_CPU_INFO: u32 = 0x10000000;
    /// SZL request.
    pub const EV_SZL: u32 = 0x20000000;
    /// Clock read request.
    pub const EV_CLOCK_READ: u32 = 0x40000000;
    /// Clock write request.
    pub const EV_CLOCK_WRITE: u32 = 0x80000000;

    /// All events mask.
    pub const EV_ALL: u32 = 0xFFFFFFFF;
    /// No events mask.
    pub const EV_NONE: u32 = 0x00000000;
}

// =============================================================================
// Connection Types
// =============================================================================

/// Connection type for client connections.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionType {
    /// Programming device connection.
    PG = 1,
    /// Operator panel connection.
    OP = 2,
    /// Basic S7 connection.
    Basic = 3,
}

impl Default for ConnectionType {
    fn default() -> Self {
        ConnectionType::PG
    }
}

// =============================================================================
// PDU Types
// =============================================================================

/// PDU type identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, FromPrimitive, ToPrimitive)]
#[repr(u8)]
pub enum PduType {
    /// Request.
    Request = 1,
    /// Response.
    Response = 3,
    /// User data.
    UserData = 7,
}

/// PDU function codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, FromPrimitive, ToPrimitive)]
#[repr(u8)]
pub enum PduFunction {
    /// Response (when error).
    Response = 0x02,
    /// Read area.
    Read = 0x04,
    /// Write area.
    Write = 0x05,
    /// Negotiate PDU length.
    Negotiate = 0xF0,
    /// CPU start.
    Start = 0x28,
    /// CPU stop.
    Stop = 0x29,
    /// Start upload.
    StartUpload = 0x1D,
    /// Upload.
    Upload = 0x1E,
    /// End upload.
    EndUpload = 0x1F,
    /// Request download.
    ReqDownload = 0x1A,
    /// Download.
    Download = 0x1B,
    /// Download ended.
    DownloadEnded = 0x1C,
    /// Control (insert/delete).
    Control = 0x2A,
}



// =============================================================================
// Transport Size for Result
// =============================================================================

/// Transport size codes for result data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, FromPrimitive, ToPrimitive)]
#[repr(u8)]
pub enum TransportSize {
    /// Bit result.
    Bit = 0x03,
    /// Byte result.
    Byte = 0x04,
    /// Integer result.
    Int = 0x05,
    /// Real result.
    Real = 0x07,
    /// Octet result.
    Octet = 0x09,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_area_word_len() {
        assert_eq!(Area::DB.word_len(), WordLen::Byte);
        assert_eq!(Area::TM.word_len(), WordLen::Timer);
        assert_eq!(Area::CT.word_len(), WordLen::Counter);
    }

    #[test]
    fn test_word_len_size() {
        assert_eq!(WordLen::Bit.size(), 1);
        assert_eq!(WordLen::Word.size(), 2);
        assert_eq!(WordLen::DWord.size(), 4);
    }

    #[test]
    fn test_cpu_status_name() {
        assert_eq!(CpuStatus::Run.name(), "S7CpuStatusRun");
        assert_eq!(CpuStatus::Stop.name(), "S7CpuStatusStop");
    }

    #[test]
    fn test_display_implementations() {
        assert!(!format!("{}", Area::DB).is_empty());
        assert!(!format!("{}", WordLen::Byte).is_empty());
        assert!(!format!("{}", CpuStatus::Run).is_empty());
    }
}
