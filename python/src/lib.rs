//! Python bindings for snap7-rs using PyO3.
//!
//! This module provides Python-compatible wrappers for the snap7-rs library,
//! exposing the Client, Server, and utility functions to Python.

use pyo3::exceptions::{PyConnectionError, PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyBytes;
use pyo3::IntoPyObjectExt;

use ::snap7_rs::async_client::AsyncClient as RustAsyncClient;
use ::snap7_rs::client::Client as RustClient;
use ::snap7_rs::error::Snap7Error;
use ::snap7_rs::server::Server as RustServer;
use ::snap7_rs::types::{
    Area as RustArea, Block as RustBlock, BlockInfo as RustBlockInfo,
    BlocksList as RustBlocksList, ConnectionType as RustConnectionType,
    CpuInfo as RustCpuInfo, CpuStatus as RustCpuStatus, OrderCode as RustOrderCode,
    Protection as RustProtection, ServerArea as RustServerArea, ServerStatus as RustServerStatus,
};
use ::snap7_rs::util;

use std::sync::Arc;
use tokio::sync::Mutex;

// =============================================================================
// Error Conversion
// =============================================================================

fn convert_error(e: Snap7Error) -> PyErr {
    match e {
        Snap7Error::NotConnected
        | Snap7Error::IsoConnect(_)
        | Snap7Error::IsoDisconnect(_)
        | Snap7Error::ConnectionReset => PyConnectionError::new_err(e.to_string()),
        Snap7Error::ValueOutOfRange { .. } | Snap7Error::InvalidDateTime(_) => {
            PyValueError::new_err(e.to_string())
        }
        _ => PyRuntimeError::new_err(e.to_string()),
    }
}

// =============================================================================
// Enums
// =============================================================================

/// Memory area types for S7 PLCs.
#[pyclass(eq, eq_int)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Area {
    /// Process input image.
    PE = 0x81,
    /// Process output image.
    PA = 0x82,
    /// Marker area (flags).
    MK = 0x83,
    /// Data block.
    DB = 0x84,
    /// Counter.
    CT = 0x1C,
    /// Timer.
    TM = 0x1D,
}

impl From<Area> for RustArea {
    fn from(area: Area) -> Self {
        match area {
            Area::PE => RustArea::PE,
            Area::PA => RustArea::PA,
            Area::MK => RustArea::MK,
            Area::DB => RustArea::DB,
            Area::CT => RustArea::CT,
            Area::TM => RustArea::TM,
        }
    }
}

/// Block types.
#[pyclass(eq, eq_int)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Block {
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

impl From<Block> for RustBlock {
    fn from(block: Block) -> Self {
        match block {
            Block::OB => RustBlock::OB,
            Block::DB => RustBlock::DB,
            Block::SDB => RustBlock::SDB,
            Block::FC => RustBlock::FC,
            Block::SFC => RustBlock::SFC,
            Block::FB => RustBlock::FB,
            Block::SFB => RustBlock::SFB,
        }
    }
}

/// Connection types for PLC communication.
#[pyclass(eq, eq_int)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ConnectionType {
    /// Programming device (default).
    PG = 1,
    /// Operator panel.
    OP = 2,
    /// Basic communication.
    Basic = 3,
}

impl From<ConnectionType> for RustConnectionType {
    fn from(ct: ConnectionType) -> Self {
        match ct {
            ConnectionType::PG => RustConnectionType::PG,
            ConnectionType::OP => RustConnectionType::OP,
            ConnectionType::Basic => RustConnectionType::Basic,
        }
    }
}

/// CPU status.
#[pyclass(eq, eq_int)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CpuStatus {
    /// Unknown status.
    Unknown = 0x00,
    /// CPU is running.
    Run = 0x08,
    /// CPU is stopped.
    Stop = 0x04,
}

impl From<RustCpuStatus> for CpuStatus {
    fn from(status: RustCpuStatus) -> Self {
        match status {
            RustCpuStatus::Run => CpuStatus::Run,
            RustCpuStatus::Stop => CpuStatus::Stop,
            RustCpuStatus::Unknown => CpuStatus::Unknown,
        }
    }
}

/// Server memory areas.
#[pyclass(eq, eq_int)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ServerArea {
    /// Process input.
    PE = 0,
    /// Process output.
    PA = 1,
    /// Marker.
    MK = 2,
    /// Counter.
    CT = 3,
    /// Timer.
    TM = 4,
    /// Data block.
    DB = 5,
}

impl From<ServerArea> for RustServerArea {
    fn from(area: ServerArea) -> Self {
        match area {
            ServerArea::PE => RustServerArea::PE,
            ServerArea::PA => RustServerArea::PA,
            ServerArea::MK => RustServerArea::MK,
            ServerArea::CT => RustServerArea::CT,
            ServerArea::TM => RustServerArea::TM,
            ServerArea::DB => RustServerArea::DB,
        }
    }
}

// =============================================================================
// Data Classes
// =============================================================================

/// CPU information.
#[pyclass]
#[derive(Clone)]
pub struct CpuInfo {
    #[pyo3(get)]
    pub module_type_name: String,
    #[pyo3(get)]
    pub serial_number: String,
    #[pyo3(get)]
    pub as_name: String,
    #[pyo3(get)]
    pub copyright: String,
    #[pyo3(get)]
    pub module_name: String,
}

impl From<RustCpuInfo> for CpuInfo {
    fn from(info: RustCpuInfo) -> Self {
        Self {
            module_type_name: info.module_type_name,
            serial_number: info.serial_number,
            as_name: info.as_name,
            copyright: info.copyright,
            module_name: info.module_name,
        }
    }
}

#[pymethods]
impl CpuInfo {
    fn __repr__(&self) -> String {
        format!(
            "CpuInfo(module_type_name='{}', serial_number='{}')",
            self.module_type_name, self.serial_number
        )
    }
}

/// Order code information.
#[pyclass]
#[derive(Clone)]
pub struct OrderCode {
    #[pyo3(get)]
    pub order_code: String,
    #[pyo3(get)]
    pub v1: u8,
    #[pyo3(get)]
    pub v2: u8,
    #[pyo3(get)]
    pub v3: u8,
}

impl From<RustOrderCode> for OrderCode {
    fn from(oc: RustOrderCode) -> Self {
        Self {
            order_code: oc.order_code,
            v1: oc.v1,
            v2: oc.v2,
            v3: oc.v3,
        }
    }
}

#[pymethods]
impl OrderCode {
    fn __repr__(&self) -> String {
        format!(
            "OrderCode(code='{}', version='{}.{}.{}')",
            self.order_code, self.v1, self.v2, self.v3
        )
    }
}

/// Block list counts.
#[pyclass]
#[derive(Clone)]
pub struct BlocksList {
    #[pyo3(get)]
    pub ob_count: i32,
    #[pyo3(get)]
    pub fb_count: i32,
    #[pyo3(get)]
    pub fc_count: i32,
    #[pyo3(get)]
    pub sfb_count: i32,
    #[pyo3(get)]
    pub sfc_count: i32,
    #[pyo3(get)]
    pub db_count: i32,
    #[pyo3(get)]
    pub sdb_count: i32,
}

impl From<RustBlocksList> for BlocksList {
    fn from(bl: RustBlocksList) -> Self {
        Self {
            ob_count: bl.ob_count,
            fb_count: bl.fb_count,
            fc_count: bl.fc_count,
            sfb_count: bl.sfb_count,
            sfc_count: bl.sfc_count,
            db_count: bl.db_count,
            sdb_count: bl.sdb_count,
        }
    }
}

#[pymethods]
impl BlocksList {
    fn __repr__(&self) -> String {
        format!(
            "BlocksList(ob={}, fb={}, fc={}, db={})",
            self.ob_count, self.fb_count, self.fc_count, self.db_count
        )
    }
}

/// Block information.
#[pyclass]
#[derive(Clone)]
pub struct BlockInfo {
    #[pyo3(get)]
    pub blk_type: i32,
    #[pyo3(get)]
    pub blk_number: i32,
    #[pyo3(get)]
    pub blk_lang: i32,
    #[pyo3(get)]
    pub blk_flags: i32,
    #[pyo3(get)]
    pub mc7_size: i32,
    #[pyo3(get)]
    pub load_size: i32,
    #[pyo3(get)]
    pub local_data: i32,
    #[pyo3(get)]
    pub sbb_length: i32,
    #[pyo3(get)]
    pub checksum: i32,
    #[pyo3(get)]
    pub version: i32,
    #[pyo3(get)]
    pub code_date: String,
    #[pyo3(get)]
    pub intf_date: String,
    #[pyo3(get)]
    pub author: String,
    #[pyo3(get)]
    pub family: String,
    #[pyo3(get)]
    pub header: String,
}

impl From<RustBlockInfo> for BlockInfo {
    fn from(bi: RustBlockInfo) -> Self {
        Self {
            blk_type: bi.blk_type,
            blk_number: bi.blk_number,
            blk_lang: bi.blk_lang,
            blk_flags: bi.blk_flags,
            mc7_size: bi.mc7_size,
            load_size: bi.load_size,
            local_data: bi.local_data,
            sbb_length: bi.sbb_length,
            checksum: bi.checksum,
            version: bi.version,
            code_date: bi.code_date,
            intf_date: bi.intf_date,
            author: bi.author,
            family: bi.family,
            header: bi.header,
        }
    }
}

#[pymethods]
impl BlockInfo {
    fn __repr__(&self) -> String {
        format!(
            "BlockInfo(type={}, number={}, size={})",
            self.blk_type, self.blk_number, self.mc7_size
        )
    }
}

/// Protection information.
#[pyclass]
#[derive(Clone)]
pub struct Protection {
    #[pyo3(get)]
    pub sch_schal: u16,
    #[pyo3(get)]
    pub sch_par: u16,
    #[pyo3(get)]
    pub sch_rel: u16,
    #[pyo3(get)]
    pub bart_sch: u16,
    #[pyo3(get)]
    pub anl_sch: u16,
}

impl From<RustProtection> for Protection {
    fn from(p: RustProtection) -> Self {
        Self {
            sch_schal: p.sch_schal,
            sch_par: p.sch_par,
            sch_rel: p.sch_rel,
            bart_sch: p.bart_sch,
            anl_sch: p.anl_sch,
        }
    }
}

// =============================================================================
// Client Class
// =============================================================================

/// S7 Client for PLC communication.
///
/// This class provides methods to connect to and communicate with Siemens
/// S7-300/400/1200/1500 PLCs.
///
/// Example:
///     >>> from snap7_rs import Client
///     >>> client = Client()
///     >>> client.connect("192.168.0.1", 0, 2)
///     >>> data = client.db_read(1, 0, 100)
///     >>> client.disconnect()
#[pyclass]
pub struct Client {
    inner: RustClient,
}

#[pymethods]
impl Client {
    /// Creates a new Client instance.
    #[new]
    pub fn new() -> Self {
        Self {
            inner: RustClient::new(),
        }
    }

    /// Connects to a PLC.
    ///
    /// Args:
    ///     address: IP address of the PLC
    ///     rack: Rack number where the PLC is located
    ///     slot: Slot number where the CPU is located
    ///
    /// Raises:
    ///     ConnectionError: If connection fails
    pub fn connect(&mut self, address: &str, rack: u8, slot: u8) -> PyResult<()> {
        self.inner
            .connect(address, rack, slot)
            .map(|_| ())
            .map_err(convert_error)
    }

    /// Connects to a PLC on a specific port.
    ///
    /// Args:
    ///     address: IP address of the PLC
    ///     rack: Rack number
    ///     slot: Slot number
    ///     tcp_port: TCP port (default 102)
    pub fn connect_to(
        &mut self,
        address: &str,
        rack: u8,
        slot: u8,
        tcp_port: u16,
    ) -> PyResult<()> {
        self.inner
            .connect_to(address, rack, slot, tcp_port)
            .map(|_| ())
            .map_err(convert_error)
    }

    /// Disconnects from the PLC.
    pub fn disconnect(&mut self) -> PyResult<()> {
        self.inner.disconnect().map_err(convert_error)
    }

    /// Returns whether the client is connected.
    #[getter]
    pub fn connected(&self) -> bool {
        self.inner.get_connected()
    }

    /// Sets the connection type.
    ///
    /// Args:
    ///     connection_type: Type of connection (PG, OP, or Basic)
    pub fn set_connection_type(&mut self, connection_type: ConnectionType) {
        self.inner.set_connection_type(connection_type.into());
    }

    /// Gets the PDU length.
    #[getter]
    pub fn pdu_length(&self) -> usize {
        self.inner.get_pdu_length()
    }

    /// Gets the last execution time in milliseconds.
    #[getter]
    pub fn exec_time(&self) -> u64 {
        self.inner.get_exec_time()
    }

    // =========================================================================
    // Read/Write Operations
    // =========================================================================

    /// Reads a part of a DB from the PLC.
    ///
    /// Args:
    ///     db_number: Number of the DB to read
    ///     start: Byte index to start reading from
    ///     size: Number of bytes to read
    ///
    /// Returns:
    ///     bytes: The read data
    pub fn db_read(&mut self, db_number: i32, start: i32, size: i32) -> PyResult<Py<PyBytes>> {
        Python::with_gil(|py| {
            let data = self
                .inner
                .db_read(db_number, start, size)
                .map_err(convert_error)?;
            Ok(PyBytes::new(py, &data).into())
        })
    }

    /// Writes a part of a DB to the PLC.
    ///
    /// Args:
    ///     db_number: Number of the DB to write
    ///     start: Byte index to start writing
    ///     data: Data to write
    pub fn db_write(&mut self, db_number: i32, start: i32, data: &[u8]) -> PyResult<()> {
        self.inner
            .db_write(db_number, start, data)
            .map_err(convert_error)
    }

    /// Reads from a memory area.
    ///
    /// Args:
    ///     area: Memory area type
    ///     db_number: DB number (only for Area.DB)
    ///     start: Start address
    ///     size: Number of bytes to read
    ///
    /// Returns:
    ///     bytes: The read data
    pub fn read_area(
        &mut self,
        area: Area,
        db_number: i32,
        start: i32,
        size: i32,
    ) -> PyResult<Py<PyBytes>> {
        Python::with_gil(|py| {
            let data = self
                .inner
                .read_area(area.into(), db_number, start, size)
                .map_err(convert_error)?;
            Ok(PyBytes::new(py, &data).into())
        })
    }

    /// Writes to a memory area.
    ///
    /// Args:
    ///     area: Memory area type
    ///     db_number: DB number (only for Area.DB)
    ///     start: Start address
    ///     data: Data to write
    pub fn write_area(
        &mut self,
        area: Area,
        db_number: i32,
        start: i32,
        data: &[u8],
    ) -> PyResult<()> {
        self.inner
            .write_area(area.into(), db_number, start, data)
            .map_err(convert_error)
    }

    /// Reads from markers.
    pub fn mb_read(&mut self, start: i32, size: i32) -> PyResult<Py<PyBytes>> {
        Python::with_gil(|py| {
            let data = self.inner.mb_read(start, size).map_err(convert_error)?;
            Ok(PyBytes::new(py, &data).into())
        })
    }

    /// Writes to markers.
    pub fn mb_write(&mut self, start: i32, data: &[u8]) -> PyResult<()> {
        self.inner.mb_write(start, data).map_err(convert_error)
    }

    /// Reads from outputs.
    pub fn ab_read(&mut self, start: i32, size: i32) -> PyResult<Py<PyBytes>> {
        Python::with_gil(|py| {
            let data = self.inner.ab_read(start, size).map_err(convert_error)?;
            Ok(PyBytes::new(py, &data).into())
        })
    }

    /// Writes to outputs.
    pub fn ab_write(&mut self, start: i32, data: &[u8]) -> PyResult<()> {
        self.inner.ab_write(start, data).map_err(convert_error)
    }

    /// Reads from inputs.
    pub fn eb_read(&mut self, start: i32, size: i32) -> PyResult<Py<PyBytes>> {
        Python::with_gil(|py| {
            let data = self.inner.eb_read(start, size).map_err(convert_error)?;
            Ok(PyBytes::new(py, &data).into())
        })
    }

    /// Writes to inputs.
    pub fn eb_write(&mut self, start: i32, data: &[u8]) -> PyResult<()> {
        self.inner.eb_write(start, data).map_err(convert_error)
    }

    // =========================================================================
    // PLC Control
    // =========================================================================

    /// Puts the PLC CPU in STOP mode.
    pub fn plc_stop(&mut self) -> PyResult<()> {
        self.inner.plc_stop().map_err(convert_error)
    }

    /// Puts the PLC CPU in RUN mode (cold start).
    pub fn plc_cold_start(&mut self) -> PyResult<()> {
        self.inner.plc_cold_start().map_err(convert_error)
    }

    /// Puts the PLC CPU in RUN mode (hot start).
    pub fn plc_hot_start(&mut self) -> PyResult<()> {
        self.inner.plc_hot_start().map_err(convert_error)
    }

    /// Gets the CPU state.
    pub fn get_cpu_state(&mut self) -> PyResult<CpuStatus> {
        self.inner
            .get_cpu_state()
            .map(CpuStatus::from)
            .map_err(convert_error)
    }

    /// Gets CPU information.
    pub fn get_cpu_info(&mut self) -> PyResult<CpuInfo> {
        self.inner
            .get_cpu_info()
            .map(CpuInfo::from)
            .map_err(convert_error)
    }

    // =========================================================================
    // Block Operations
    // =========================================================================

    /// Lists all blocks in the PLC.
    pub fn list_blocks(&mut self) -> PyResult<BlocksList> {
        self.inner
            .list_blocks()
            .map(BlocksList::from)
            .map_err(convert_error)
    }

    /// Lists blocks of a specific type.
    pub fn list_blocks_of_type(&mut self, block_type: Block) -> PyResult<Vec<u16>> {
        self.inner
            .list_blocks_of_type(block_type.into())
            .map_err(convert_error)
    }

    /// Gets information about a specific block.
    pub fn get_block_info(&mut self, block_type: Block, block_number: i32) -> PyResult<BlockInfo> {
        self.inner
            .get_block_info(block_type.into(), block_number)
            .map(BlockInfo::from)
            .map_err(convert_error)
    }

    // =========================================================================
    // Security
    // =========================================================================

    /// Sets the session password.
    pub fn set_session_password(&mut self, password: &str) -> PyResult<()> {
        self.inner
            .set_session_password(password)
            .map_err(convert_error)
    }

    /// Clears the session password.
    pub fn clear_session_password(&mut self) -> PyResult<()> {
        self.inner.clear_session_password().map_err(convert_error)
    }

    /// Gets protection information.
    pub fn get_protection(&mut self) -> PyResult<Protection> {
        self.inner
            .get_protection()
            .map(Protection::from)
            .map_err(convert_error)
    }

    /// Gets the order code.
    pub fn get_order_code(&mut self) -> PyResult<OrderCode> {
        self.inner
            .get_order_code()
            .map(OrderCode::from)
            .map_err(convert_error)
    }

    // =========================================================================
    // Block Upload/Download
    // =========================================================================

    /// Uploads (reads) a block from the PLC.
    ///
    /// Args:
    ///     block_type: Type of block (DB, OB, FC, FB, etc.)
    ///     block_number: Number of the block
    ///
    /// Returns:
    ///     bytes: The raw binary content of the block
    pub fn full_upload(&mut self, block_type: Block, block_number: i32) -> PyResult<Py<PyBytes>> {
        Python::with_gil(|py| {
            let data = self
                .inner
                .full_upload(block_type.into(), block_number)
                .map_err(convert_error)?;
            Ok(PyBytes::new(py, &data).into())
        })
    }

    /// Alias for full_upload.
    pub fn upload(&mut self, block_type: Block, block_number: i32) -> PyResult<Py<PyBytes>> {
        self.full_upload(block_type, block_number)
    }

    /// Downloads (writes) a block to the PLC.
    ///
    /// Args:
    ///     block_type: Type of block
    ///     block_number: Number of the block
    ///     data: The binary content to write
    ///
    /// Note: PLC must be in STOP mode for most block types.
    pub fn download(
        &mut self,
        block_type: Block,
        block_number: i32,
        data: &[u8],
    ) -> PyResult<()> {
        self.inner
            .download(block_type.into(), block_number, data)
            .map_err(convert_error)
    }

    /// Deletes a block from the PLC.
    ///
    /// Args:
    ///     block_type: Type of block to delete
    ///     block_number: Number of the block
    ///
    /// Note: PLC must be in STOP mode.
    pub fn delete(&mut self, block_type: Block, block_number: i32) -> PyResult<()> {
        self.inner
            .delete(block_type.into(), block_number)
            .map_err(convert_error)
    }

    /// Gets a DB's complete content using normal read operations.
    pub fn db_get(&mut self, db_number: i32) -> PyResult<Py<PyBytes>> {
        Python::with_gil(|py| {
            let data = self.inner.db_get(db_number).map_err(convert_error)?;
            Ok(PyBytes::new(py, &data).into())
        })
    }

    /// Fills a DB with a specified byte value.
    pub fn db_fill(&mut self, db_number: i32, fill_byte: u8) -> PyResult<()> {
        self.inner.db_fill(db_number, fill_byte).map_err(convert_error)
    }

    /// Parses block information from binary block data.
    ///
    /// This function extracts block metadata from a raw block image
    /// (typically obtained via full_upload()).
    ///
    /// Args:
    ///     block_data: Binary block data from full_upload()
    ///
    /// Returns:
    ///     dict: Block information with keys:
    ///         - blk_type: Block type
    ///         - blk_number: Block number
    ///         - blk_lang: Block language
    ///         - blk_flags: Block flags
    ///         - mc7_size: MC7 code size
    ///         - load_size: Load memory size
    ///         - local_data: Local data size
    ///         - sbb_length: SBB length
    ///         - code_date: Code date string
    ///         - intf_date: Interface date string
    ///         - author: Author name
    ///         - family: Family name
    ///         - header: Header name
    pub fn get_pg_block_info(&self, block_data: &[u8]) -> PyResult<PyObject> {
        let info = self.inner.get_pg_block_info(block_data).map_err(convert_error)?;
        
        Python::with_gil(|py| {
            let dict = pyo3::types::PyDict::new(py);
            dict.set_item("blk_type", info.blk_type)?;
            dict.set_item("blk_number", info.blk_number)?;
            dict.set_item("blk_lang", info.blk_lang)?;
            dict.set_item("blk_flags", info.blk_flags)?;
            dict.set_item("mc7_size", info.mc7_size)?;
            dict.set_item("load_size", info.load_size)?;
            dict.set_item("local_data", info.local_data)?;
            dict.set_item("sbb_length", info.sbb_length)?;
            dict.set_item("checksum", info.checksum)?;
            dict.set_item("version", info.version)?;
            dict.set_item("code_date", &info.code_date)?;
            dict.set_item("intf_date", &info.intf_date)?;
            dict.set_item("author", &info.author)?;
            dict.set_item("family", &info.family)?;
            dict.set_item("header", &info.header)?;
            Ok(dict.into())
        })
    }

    // =========================================================================
    // Multi-Variable Operations
    // =========================================================================

    /// Reads multiple variables in a single request.
    ///
    /// This is more efficient than multiple read_area calls.
    ///
    /// Args:
    ///     items: List of tuples (area, db_number, start, size)
    ///
    /// Returns:
    ///     List of bytes objects, one for each item
    pub fn read_multi_vars(
        &mut self,
        items: Vec<(Area, i32, i32, i32)>,
    ) -> PyResult<Vec<Py<PyBytes>>> {
        let rust_items: Vec<_> = items
            .into_iter()
            .map(|(area, db, start, size)| (area.into(), db, start, size))
            .collect();

        let results = self
            .inner
            .read_multi_vars(&rust_items)
            .map_err(convert_error)?;

        Python::with_gil(|py| {
            Ok(results
                .into_iter()
                .map(|data| PyBytes::new(py, &data).into())
                .collect())
        })
    }

    /// Writes multiple variables in a single request.
    ///
    /// Args:
    ///     items: List of tuples (area, db_number, start, data)
    ///
    /// Returns:
    ///     List of return codes for each item
    pub fn write_multi_vars(
        &mut self,
        items: Vec<(Area, i32, i32, Vec<u8>)>,
    ) -> PyResult<Vec<u8>> {
        let rust_items: Vec<_> = items
            .into_iter()
            .map(|(area, db, start, data)| (area.into(), db, start, data))
            .collect();

        self.inner
            .write_multi_vars(&rust_items)
            .map_err(convert_error)
    }

    // =========================================================================
    // Date/Time Operations
    // =========================================================================

    /// Gets the PLC date and time.
    ///
    /// Returns:
    ///     Tuple of (year, month, day, hour, minute, second, millisecond)
    pub fn get_plc_datetime(&mut self) -> PyResult<(i32, u32, u32, u32, u32, u32, u32)> {
        self.inner.get_plc_datetime().map_err(convert_error)
    }

    /// Sets the PLC date and time.
    ///
    /// Args:
    ///     year: Year (e.g., 2026)
    ///     month: Month (1-12)
    ///     day: Day (1-31)
    ///     hour: Hour (0-23)
    ///     minute: Minute (0-59)
    ///     second: Second (0-59)
    pub fn set_plc_datetime(
        &mut self,
        year: i32,
        month: u32,
        day: u32,
        hour: u32,
        minute: u32,
        second: u32,
    ) -> PyResult<()> {
        self.inner
            .set_plc_datetime(year, month, day, hour, minute, second)
            .map_err(convert_error)
    }

    // =========================================================================
    // SZL Operations
    // =========================================================================

    /// Reads SZL data from the PLC.
    ///
    /// Args:
    ///     id: SZL ID
    ///     index: SZL index
    ///
    /// Returns:
    ///     bytes: Raw SZL data
    pub fn read_szl(&mut self, id: u16, index: u16) -> PyResult<Py<PyBytes>> {
        Python::with_gil(|py| {
            let data = self.inner.read_szl(id, index).map_err(convert_error)?;
            Ok(PyBytes::new(py, &data).into())
        })
    }

    /// Gets the list of available SZL IDs.
    pub fn read_szl_list(&mut self) -> PyResult<Vec<u16>> {
        self.inner.read_szl_list().map_err(convert_error)
    }

    // =========================================================================
    // Advanced PLC Operations
    // =========================================================================

    /// Sets the PLC date and time using the current system time.
    pub fn set_plc_system_datetime(&mut self) -> PyResult<()> {
        self.inner.set_plc_system_datetime().map_err(convert_error)
    }

    /// Copies RAM to ROM.
    ///
    /// Args:
    ///     timeout_ms: Operation timeout in milliseconds
    ///
    /// Note: PLC must be in STOP mode.
    pub fn copy_ram_to_rom(&mut self, timeout_ms: u32) -> PyResult<()> {
        self.inner.copy_ram_to_rom(timeout_ms).map_err(convert_error)
    }

    /// Compresses PLC memory.
    ///
    /// Args:
    ///     timeout_ms: Operation timeout in milliseconds
    ///
    /// Note: PLC must be in STOP mode.
    pub fn compress(&mut self, timeout_ms: u32) -> PyResult<()> {
        self.inner.compress(timeout_ms).map_err(convert_error)
    }

    /// Resets the connection.
    ///
    /// Args:
    ///     reconnect: If True, attempt to reconnect after reset
    pub fn reset(&mut self, reconnect: bool) -> PyResult<()> {
        self.inner.reset(reconnect).map_err(convert_error)
    }

    /// Reads counters from the PLC.
    ///
    /// Args:
    ///     start: Starting counter number
    ///     amount: Number of counters to read
    ///
    /// Returns:
    ///     bytes: Counter values (2 bytes per counter)
    pub fn ct_read(&mut self, start: i32, amount: i32) -> PyResult<Py<PyBytes>> {
        Python::with_gil(|py| {
            let data = self.inner.ct_read(start, amount).map_err(convert_error)?;
            Ok(PyBytes::new(py, &data).into())
        })
    }

    /// Writes counters to the PLC.
    ///
    /// Args:
    ///     start: Starting counter number
    ///     data: Counter values to write (2 bytes per counter)
    pub fn ct_write(&mut self, start: i32, data: &[u8]) -> PyResult<()> {
        self.inner.ct_write(start, data).map_err(convert_error)
    }

    /// Reads timers from the PLC.
    ///
    /// Args:
    ///     start: Starting timer number
    ///     amount: Number of timers to read
    ///
    /// Returns:
    ///     bytes: Timer values (2 bytes per timer)
    pub fn tm_read(&mut self, start: i32, amount: i32) -> PyResult<Py<PyBytes>> {
        Python::with_gil(|py| {
            let data = self.inner.tm_read(start, amount).map_err(convert_error)?;
            Ok(PyBytes::new(py, &data).into())
        })
    }

    /// Writes timers to the PLC.
    ///
    /// Args:
    ///     start: Starting timer number
    ///     data: Timer values to write (2 bytes per timer)
    pub fn tm_write(&mut self, start: i32, data: &[u8]) -> PyResult<()> {
        self.inner.tm_write(start, data).map_err(convert_error)
    }

    // =========================================================================
    // Context Manager
    // =========================================================================

    fn __enter__(slf: Py<Self>) -> Py<Self> {
        slf
    }

    fn __exit__(
        &mut self,
        _exc_type: Option<&Bound<'_, PyAny>>,
        _exc_val: Option<&Bound<'_, PyAny>>,
        _exc_tb: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<bool> {
        let _ = self.disconnect();
        Ok(false)
    }
}

// =============================================================================
// Server Class
// =============================================================================

/// S7 Server for PLC simulation.
///
/// This class allows simulating a Siemens S7 PLC, useful for testing
/// without physical hardware.
#[pyclass]
pub struct Server {
    inner: RustServer,
}

#[pymethods]
impl Server {
    /// Creates a new Server instance.
    #[new]
    pub fn new() -> Self {
        Self {
            inner: RustServer::new(),
        }
    }

    /// Registers a memory area.
    ///
    /// Args:
    ///     area: Type of area to register
    ///     index: Area index (e.g., DB number for DB areas)
    ///     size: Size of the area in bytes
    pub fn register_area(&mut self, area: ServerArea, index: i32, size: usize) -> PyResult<()> {
        self.inner
            .register_area(area.into(), index, size)
            .map_err(convert_error)
    }

    /// Unregisters a memory area.
    pub fn unregister_area(&mut self, area: ServerArea, index: i32) -> PyResult<()> {
        self.inner
            .unregister_area(area.into(), index)
            .map_err(convert_error)
    }

    /// Gets area data.
    pub fn get_area(&self, area: ServerArea, index: i32) -> PyResult<Py<PyBytes>> {
        Python::with_gil(|py| {
            let data = self
                .inner
                .get_area(area.into(), index)
                .map_err(convert_error)?;
            Ok(PyBytes::new(py, &data).into())
        })
    }

    /// Sets area data.
    pub fn set_area(&self, area: ServerArea, index: i32, data: &[u8]) -> PyResult<()> {
        self.inner
            .set_area(area.into(), index, data)
            .map_err(convert_error)
    }

    /// Starts the server on the specified port.
    pub fn start(&mut self, tcp_port: u16) -> PyResult<()> {
        self.inner.start(tcp_port).map_err(convert_error)
    }

    /// Starts the server on a specific address and port.
    pub fn start_to(&mut self, address: &str, tcp_port: u16) -> PyResult<()> {
        self.inner
            .start_to(address, tcp_port)
            .map_err(convert_error)
    }

    /// Stops the server.
    pub fn stop(&mut self) -> PyResult<()> {
        self.inner.stop().map_err(convert_error)
    }

    /// Returns whether the server is running.
    #[getter]
    pub fn running(&self) -> bool {
        self.inner.get_status() == RustServerStatus::Running
    }

    /// Gets the number of connected clients.
    #[getter]
    pub fn clients_count(&self) -> usize {
        self.inner.get_clients_count()
    }

    /// Sets CPU status to report to clients.
    pub fn set_cpu_status(&self, status: CpuStatus) {
        let rust_status = match status {
            CpuStatus::Run => RustCpuStatus::Run,
            CpuStatus::Stop => RustCpuStatus::Stop,
            CpuStatus::Unknown => RustCpuStatus::Unknown,
        };
        self.inner.set_cpu_status(rust_status);
    }

    /// Gets the number of pending events.
    pub fn events_count(&self) -> usize {
        self.inner.events_count()
    }

    /// Sets the event mask.
    ///
    /// The mask determines which events are logged.
    /// Common event codes:
    /// - 0x00010000: Client connect
    /// - 0x00020000: Client disconnect  
    /// - 0x00040000: Read request
    /// - 0x00080000: Write request
    /// - 0xFFFFFFFF: All events
    pub fn set_events_mask(&self, mask: u32) {
        self.inner.set_events_mask(mask);
    }

    /// Gets the event mask.
    pub fn get_events_mask(&self) -> u32 {
        self.inner.get_events_mask()
    }

    /// Clears all events from the queue.
    pub fn clear_events(&self) {
        self.inner.clear_events();
    }

    /// Picks and removes an event from the queue.
    ///
    /// This is the replacement for C library's callback mechanism.
    /// Instead of callbacks, you poll events from this queue.
    ///
    /// Returns:
    ///     dict or None: Event dictionary with keys:
    ///         - evt_time: Unix timestamp
    ///         - evt_sender: Client IP as integer
    ///         - evt_code: Event code
    ///         - evt_ret_code: Return code
    ///         - evt_param1-4: Event parameters
    ///     Returns None if queue is empty.
    ///
    /// Example:
    ///     >>> event = server.pick_event()
    ///     >>> if event:
    ///     ...     print(f"Event code: {event['evt_code']:08X}")
    pub fn pick_event(&self) -> PyResult<Option<PyObject>> {
        match self.inner.pick_event() {
            Some(evt) => {
                Python::with_gil(|py| {
                    let dict = pyo3::types::PyDict::new(py);
                    dict.set_item("evt_time", evt.evt_time)?;
                    dict.set_item("evt_sender", evt.evt_sender)?;
                    dict.set_item("evt_code", evt.evt_code)?;
                    dict.set_item("evt_ret_code", evt.evt_ret_code)?;
                    dict.set_item("evt_param1", evt.evt_param1)?;
                    dict.set_item("evt_param2", evt.evt_param2)?;
                    dict.set_item("evt_param3", evt.evt_param3)?;
                    dict.set_item("evt_param4", evt.evt_param4)?;
                    Ok(Some(dict.into()))
                })
            }
            None => Ok(None),
        }
    }

    /// Gets all pending events and clears the queue.
    ///
    /// This is more efficient than calling pick_event() multiple times.
    ///
    /// Returns:
    ///     list: List of event dictionaries
    pub fn get_all_events(&self) -> PyResult<Vec<PyObject>> {
        let events = self.inner.get_all_events();
        
        Python::with_gil(|py| {
            events
                .into_iter()
                .map(|evt| {
                    let dict = pyo3::types::PyDict::new(py);
                    dict.set_item("evt_time", evt.evt_time)?;
                    dict.set_item("evt_sender", evt.evt_sender)?;
                    dict.set_item("evt_code", evt.evt_code)?;
                    dict.set_item("evt_ret_code", evt.evt_ret_code)?;
                    dict.set_item("evt_param1", evt.evt_param1)?;
                    dict.set_item("evt_param2", evt.evt_param2)?;
                    dict.set_item("evt_param3", evt.evt_param3)?;
                    dict.set_item("evt_param4", evt.evt_param4)?;
                    Ok(dict.into())
                })
                .collect()
        })
    }

    /// Sets the read events mask.
    pub fn set_read_events_mask(&self, mask: u32) {
        self.inner.set_read_events_mask(mask);
    }

    /// Gets the read events mask.
    pub fn get_read_events_mask(&self) -> u32 {
        self.inner.get_read_events_mask()
    }

    /// Locks an area for exclusive access.
    ///
    /// Args:
    ///     area: Server area type
    ///     index: Area index (e.g., DB number)
    pub fn lock_area(&self, area: ServerArea, index: i32) -> PyResult<()> {
        self.inner.lock_area(area.into(), index).map_err(convert_error)
    }

    /// Unlocks a previously locked area.
    ///
    /// Args:
    ///     area: Server area type
    ///     index: Area index (e.g., DB number)
    pub fn unlock_area(&self, area: ServerArea, index: i32) -> PyResult<()> {
        self.inner.unlock_area(area.into(), index).map_err(convert_error)
    }

    /// Sets a server parameter.
    ///
    /// Args:
    ///     parameter: Parameter to set (WorkInterval, MaxClients)
    ///     value: Parameter value
    pub fn set_param(&mut self, parameter: &str, value: i32) -> PyResult<()> {
        use snap7_rs::types::Parameter;
        let param = match parameter {
            "WorkInterval" => Parameter::WorkInterval,
            "MaxClients" => Parameter::MaxClients,
            "LocalPort" => Parameter::LocalPort,
            _ => return Err(pyo3::exceptions::PyValueError::new_err(
                format!("Unknown parameter: {}", parameter)
            )),
        };
        self.inner.set_param(param, value).map_err(convert_error)
    }

    /// Gets a server parameter.
    ///
    /// Args:
    ///     parameter: Parameter name (WorkInterval, MaxClients, LocalPort)
    ///
    /// Returns:
    ///     int: Parameter value
    pub fn get_param(&self, parameter: &str) -> PyResult<i32> {
        use snap7_rs::types::Parameter;
        let param = match parameter {
            "WorkInterval" => Parameter::WorkInterval,
            "MaxClients" => Parameter::MaxClients,
            "LocalPort" => Parameter::LocalPort,
            _ => return Err(pyo3::exceptions::PyValueError::new_err(
                format!("Unknown parameter: {}", parameter)
            )),
        };
        self.inner.get_param(param).map_err(convert_error)
    }
}

// =============================================================================
// Utility Functions
// =============================================================================

/// Gets a boolean value from a byte array.
///
/// Args:
///     data: The byte array
///     byte_index: Byte offset
///     bit_index: Bit position (0-7)
///
/// Returns:
///     bool: The boolean value
#[pyfunction]
pub fn get_bool(data: &[u8], byte_index: usize, bit_index: u8) -> bool {
    util::get_bool(data, byte_index, bit_index)
}

/// Sets a boolean value in a byte array.
#[pyfunction]
pub fn set_bool(data: Vec<u8>, byte_index: usize, bit_index: u8, value: bool) -> Py<PyBytes> {
    let mut buffer = data;
    util::set_bool(&mut buffer, byte_index, bit_index, value);
    Python::with_gil(|py| PyBytes::new(py, &buffer).into())
}

/// Gets a signed 16-bit integer from a byte array.
#[pyfunction]
pub fn get_int(data: &[u8], byte_index: usize) -> i16 {
    util::get_int(data, byte_index)
}

/// Gets an unsigned 16-bit integer from a byte array.
#[pyfunction]
pub fn get_uint(data: &[u8], byte_index: usize) -> u16 {
    util::get_uint(data, byte_index)
}

/// Gets a signed 32-bit integer from a byte array.
#[pyfunction]
pub fn get_dint(data: &[u8], byte_index: usize) -> i32 {
    util::get_dint(data, byte_index)
}

/// Gets an unsigned 32-bit integer from a byte array.
#[pyfunction]
pub fn get_udint(data: &[u8], byte_index: usize) -> u32 {
    util::get_udint(data, byte_index)
}

/// Gets a 32-bit float from a byte array.
#[pyfunction]
pub fn get_real(data: &[u8], byte_index: usize) -> f32 {
    util::get_real(data, byte_index)
}

/// Gets a 64-bit float from a byte array.
#[pyfunction]
pub fn get_lreal(data: &[u8], byte_index: usize) -> f64 {
    util::get_lreal(data, byte_index)
}

/// Gets an S7 string from a byte array.
#[pyfunction]
pub fn get_string(data: &[u8], byte_index: usize) -> String {
    util::get_string(data, byte_index)
}

/// Sets a signed 16-bit integer in a byte array.
#[pyfunction]
pub fn set_int(data: Vec<u8>, byte_index: usize, value: i16) -> Py<PyBytes> {
    let mut buffer = data;
    util::set_int(&mut buffer, byte_index, value);
    Python::with_gil(|py| PyBytes::new(py, &buffer).into())
}

/// Sets an unsigned 16-bit integer in a byte array.
#[pyfunction]
pub fn set_uint(data: Vec<u8>, byte_index: usize, value: u16) -> Py<PyBytes> {
    let mut buffer = data;
    util::set_uint(&mut buffer, byte_index, value);
    Python::with_gil(|py| PyBytes::new(py, &buffer).into())
}

/// Sets a signed 32-bit integer in a byte array.
#[pyfunction]
pub fn set_dint(data: Vec<u8>, byte_index: usize, value: i32) -> Py<PyBytes> {
    let mut buffer = data;
    util::set_dint(&mut buffer, byte_index, value);
    Python::with_gil(|py| PyBytes::new(py, &buffer).into())
}

/// Sets a 32-bit float in a byte array.
#[pyfunction]
pub fn set_real(data: Vec<u8>, byte_index: usize, value: f32) -> Py<PyBytes> {
    let mut buffer = data;
    util::set_real(&mut buffer, byte_index, value);
    Python::with_gil(|py| PyBytes::new(py, &buffer).into())
}

/// Sets an S7 string in a byte array.
#[pyfunction]
pub fn set_string(data: Vec<u8>, byte_index: usize, value: &str, max_length: usize) -> Py<PyBytes> {
    let mut buffer = data;
    util::set_string(&mut buffer, byte_index, value, max_length);
    Python::with_gil(|py| PyBytes::new(py, &buffer).into())
}

/// Sets an unsigned 32-bit integer in a byte array.
#[pyfunction]
pub fn set_udint(data: Vec<u8>, byte_index: usize, value: u32) -> Py<PyBytes> {
    let mut buffer = data;
    util::set_udint(&mut buffer, byte_index, value);
    Python::with_gil(|py| PyBytes::new(py, &buffer).into())
}

/// Sets a 64-bit float in a byte array.
#[pyfunction]
pub fn set_lreal(data: Vec<u8>, byte_index: usize, value: f64) -> Py<PyBytes> {
    let mut buffer = data;
    util::set_lreal(&mut buffer, byte_index, value);
    Python::with_gil(|py| PyBytes::new(py, &buffer).into())
}

/// Gets a single byte from a byte array.
#[pyfunction]
pub fn get_byte(data: &[u8], byte_index: usize) -> u8 {
    if byte_index < data.len() {
        data[byte_index]
    } else {
        0
    }
}

/// Sets a single byte in a byte array.
#[pyfunction]
pub fn set_byte(data: Vec<u8>, byte_index: usize, value: u8) -> Py<PyBytes> {
    let mut buffer = data;
    if byte_index < buffer.len() {
        buffer[byte_index] = value;
    }
    Python::with_gil(|py| PyBytes::new(py, &buffer).into())
}

/// Gets a 16-bit unsigned word from a byte array.
#[pyfunction]
pub fn get_word(data: &[u8], byte_index: usize) -> u16 {
    util::get_uint(data, byte_index)
}

/// Sets a 16-bit unsigned word in a byte array.
#[pyfunction]
pub fn set_word(data: Vec<u8>, byte_index: usize, value: u16) -> Py<PyBytes> {
    let mut buffer = data;
    util::set_uint(&mut buffer, byte_index, value);
    Python::with_gil(|py| PyBytes::new(py, &buffer).into())
}

/// Gets a 32-bit unsigned dword from a byte array.
#[pyfunction]
pub fn get_dword(data: &[u8], byte_index: usize) -> u32 {
    util::get_udint(data, byte_index)
}

/// Sets a 32-bit unsigned dword in a byte array.
#[pyfunction]
pub fn set_dword(data: Vec<u8>, byte_index: usize, value: u32) -> Py<PyBytes> {
    let mut buffer = data;
    util::set_udint(&mut buffer, byte_index, value);
    Python::with_gil(|py| PyBytes::new(py, &buffer).into())
}

/// Gets a fixed-length string from a byte array.
#[pyfunction]
pub fn get_fstring(data: &[u8], byte_index: usize, length: usize) -> String {
    util::get_fstring(data, byte_index, length)
}

/// Sets a fixed-length string in a byte array.
#[pyfunction]
pub fn set_fstring(data: Vec<u8>, byte_index: usize, value: &str, length: usize) -> Py<PyBytes> {
    let mut buffer = data;
    util::set_fstring(&mut buffer, byte_index, value, length);
    Python::with_gil(|py| PyBytes::new(py, &buffer).into())
}

/// Gets a signed 8-bit integer from a byte array.
#[pyfunction]
pub fn get_sint(data: &[u8], byte_index: usize) -> i8 {
    util::get_sint(data, byte_index)
}

/// Sets a signed 8-bit integer in a byte array.
#[pyfunction]
pub fn set_sint(data: Vec<u8>, byte_index: usize, value: i8) -> Py<PyBytes> {
    let mut buffer = data;
    util::set_sint(&mut buffer, byte_index, value);
    Python::with_gil(|py| PyBytes::new(py, &buffer).into())
}

/// Gets an unsigned 8-bit integer from a byte array.
#[pyfunction]
pub fn get_usint(data: &[u8], byte_index: usize) -> u8 {
    util::get_usint(data, byte_index)
}

/// Sets an unsigned 8-bit integer in a byte array.
#[pyfunction]
pub fn set_usint(data: Vec<u8>, byte_index: usize, value: u8) -> Py<PyBytes> {
    let mut buffer = data;
    util::set_usint(&mut buffer, byte_index, value);
    Python::with_gil(|py| PyBytes::new(py, &buffer).into())
}

// =============================================================================
// DB Helper Class
// =============================================================================

/// High-level helper class for working with DB data.
///
/// This class provides an easy way to read and write structured data
/// from a data block buffer.
///
/// Example:
///     >>> data = client.db_read(1, 0, 100)
///     >>> db = DB(data)
///     >>> value = db.get_real(10)
///     >>> db.set_bool(0, 0, True)
///     >>> client.db_write(1, 0, db.data)
#[pyclass]
#[derive(Clone)]
pub struct DB {
    buffer: Vec<u8>,
}

#[pymethods]
impl DB {
    /// Creates a new DB helper from bytes data.
    #[new]
    pub fn new(data: &[u8]) -> Self {
        Self {
            buffer: data.to_vec(),
        }
    }

    /// Creates an empty DB of specified size.
    #[staticmethod]
    pub fn create(size: usize) -> Self {
        Self {
            buffer: vec![0u8; size],
        }
    }

    /// Returns the data as bytes.
    #[getter]
    pub fn data(&self) -> Py<PyBytes> {
        Python::with_gil(|py| PyBytes::new(py, &self.buffer).into())
    }

    /// Returns the size of the DB.
    #[getter]
    pub fn size(&self) -> usize {
        self.buffer.len()
    }

    /// Gets a boolean value.
    pub fn get_bool(&self, byte_index: usize, bit_index: u8) -> bool {
        util::get_bool(&self.buffer, byte_index, bit_index)
    }

    /// Sets a boolean value.
    pub fn set_bool(&mut self, byte_index: usize, bit_index: u8, value: bool) {
        util::set_bool(&mut self.buffer, byte_index, bit_index, value);
    }

    /// Gets a signed 8-bit integer (SINT).
    pub fn get_sint(&self, byte_index: usize) -> i8 {
        util::get_sint(&self.buffer, byte_index)
    }

    /// Sets a signed 8-bit integer (SINT).
    pub fn set_sint(&mut self, byte_index: usize, value: i8) {
        util::set_sint(&mut self.buffer, byte_index, value);
    }

    /// Gets an unsigned 8-bit integer (USINT/BYTE).
    pub fn get_usint(&self, byte_index: usize) -> u8 {
        util::get_usint(&self.buffer, byte_index)
    }

    /// Sets an unsigned 8-bit integer (USINT/BYTE).
    pub fn set_usint(&mut self, byte_index: usize, value: u8) {
        util::set_usint(&mut self.buffer, byte_index, value);
    }

    /// Gets a signed 16-bit integer (INT).
    pub fn get_int(&self, byte_index: usize) -> i16 {
        util::get_int(&self.buffer, byte_index)
    }

    /// Sets a signed 16-bit integer (INT).
    pub fn set_int(&mut self, byte_index: usize, value: i16) {
        util::set_int(&mut self.buffer, byte_index, value);
    }

    /// Gets an unsigned 16-bit integer (UINT/WORD).
    pub fn get_uint(&self, byte_index: usize) -> u16 {
        util::get_uint(&self.buffer, byte_index)
    }

    /// Sets an unsigned 16-bit integer (UINT/WORD).
    pub fn set_uint(&mut self, byte_index: usize, value: u16) {
        util::set_uint(&mut self.buffer, byte_index, value);
    }

    /// Gets a signed 32-bit integer (DINT).
    pub fn get_dint(&self, byte_index: usize) -> i32 {
        util::get_dint(&self.buffer, byte_index)
    }

    /// Sets a signed 32-bit integer (DINT).
    pub fn set_dint(&mut self, byte_index: usize, value: i32) {
        util::set_dint(&mut self.buffer, byte_index, value);
    }

    /// Gets an unsigned 32-bit integer (UDINT/DWORD).
    pub fn get_udint(&self, byte_index: usize) -> u32 {
        util::get_udint(&self.buffer, byte_index)
    }

    /// Sets an unsigned 32-bit integer (UDINT/DWORD).
    pub fn set_udint(&mut self, byte_index: usize, value: u32) {
        util::set_udint(&mut self.buffer, byte_index, value);
    }

    /// Gets a 32-bit float (REAL).
    pub fn get_real(&self, byte_index: usize) -> f32 {
        util::get_real(&self.buffer, byte_index)
    }

    /// Sets a 32-bit float (REAL).
    pub fn set_real(&mut self, byte_index: usize, value: f32) {
        util::set_real(&mut self.buffer, byte_index, value);
    }

    /// Gets a 64-bit float (LREAL).
    pub fn get_lreal(&self, byte_index: usize) -> f64 {
        util::get_lreal(&self.buffer, byte_index)
    }

    /// Sets a 64-bit float (LREAL).
    pub fn set_lreal(&mut self, byte_index: usize, value: f64) {
        util::set_lreal(&mut self.buffer, byte_index, value);
    }

    /// Gets an S7 string.
    pub fn get_string(&self, byte_index: usize) -> String {
        util::get_string(&self.buffer, byte_index)
    }

    /// Sets an S7 string.
    pub fn set_string(&mut self, byte_index: usize, value: &str, max_length: usize) {
        util::set_string(&mut self.buffer, byte_index, value, max_length);
    }

    /// Gets a fixed-length string.
    pub fn get_fstring(&self, byte_index: usize, length: usize) -> String {
        util::get_fstring(&self.buffer, byte_index, length)
    }

    /// Sets a fixed-length string.
    pub fn set_fstring(&mut self, byte_index: usize, value: &str, length: usize) {
        util::set_fstring(&mut self.buffer, byte_index, value, length);
    }

    /// Gets raw bytes from the buffer.
    pub fn get_bytes(&self, byte_index: usize, length: usize) -> Py<PyBytes> {
        let end = (byte_index + length).min(self.buffer.len());
        let start = byte_index.min(end);
        Python::with_gil(|py| PyBytes::new(py, &self.buffer[start..end]).into())
    }

    /// Sets raw bytes in the buffer.
    pub fn set_bytes(&mut self, byte_index: usize, data: &[u8]) {
        let end = (byte_index + data.len()).min(self.buffer.len());
        let len = end - byte_index;
        self.buffer[byte_index..end].copy_from_slice(&data[..len]);
    }

    fn __repr__(&self) -> String {
        format!("DB(size={})", self.buffer.len())
    }

    fn __len__(&self) -> usize {
        self.buffer.len()
    }
}

// =============================================================================
// Async Client (for Python asyncio)
// =============================================================================

/// Async S7 Client for non-blocking PLC communication.
///
/// This client provides async/await support for Python's asyncio,
/// allowing concurrent communication with multiple PLCs.
///
/// Example:
///     >>> import asyncio
///     >>> from snap7_rs_py import AsyncClient
///     >>>
///     >>> async def main():
///     ...     client = AsyncClient()
///     ...     await client.connect("192.168.0.1", 0, 2)
///     ...     data = await client.db_read(1, 0, 100)
///     ...     await client.disconnect()
///     >>>
///     >>> asyncio.run(main())
#[pyclass]
pub struct AsyncClient {
    inner: Arc<Mutex<RustAsyncClient>>,
    runtime: tokio::runtime::Runtime,
}

#[pymethods]
impl AsyncClient {
    /// Creates a new AsyncClient instance.
    #[new]
    pub fn new() -> PyResult<Self> {
        let runtime = tokio::runtime::Runtime::new()
            .map_err(|e| PyRuntimeError::new_err(format!("Failed to create runtime: {}", e)))?;
        
        Ok(Self {
            inner: Arc::new(Mutex::new(RustAsyncClient::new())),
            runtime,
        })
    }

    /// Sets the connection type.
    pub fn set_connection_type(&self, conn_type: ConnectionType) -> PyResult<()> {
        let rust_type = match conn_type {
            ConnectionType::PG => RustConnectionType::PG,
            ConnectionType::OP => RustConnectionType::OP,
            ConnectionType::Basic => RustConnectionType::Basic,
        };
        
        self.runtime.block_on(async {
            let mut client = self.inner.lock().await;
            client.set_connection_type(rust_type);
        });
        Ok(())
    }

    /// Connects to a PLC asynchronously.
    ///
    /// Args:
    ///     address: IP address of the PLC
    ///     rack: Rack number
    ///     slot: Slot number
    ///
    /// This is a coroutine that must be awaited.
    pub fn connect<'py>(
        &self,
        py: Python<'py>,
        address: String,
        rack: i32,
        slot: i32,
    ) -> PyResult<Bound<'py, PyAny>> {
        let inner = Arc::clone(&self.inner);
        
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let mut client = inner.lock().await;
            client.connect(&address, rack, slot)
                .await
                .map_err(convert_error)?;
            Ok(())
        })
    }

    /// Connects to a PLC with custom port asynchronously.
    pub fn connect_to<'py>(
        &self,
        py: Python<'py>,
        address: String,
        rack: i32,
        slot: i32,
        port: u16,
    ) -> PyResult<Bound<'py, PyAny>> {
        let inner = Arc::clone(&self.inner);
        
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let mut client = inner.lock().await;
            client.connect_to(&address, rack, slot, port)
                .await
                .map_err(convert_error)?;
            Ok(())
        })
    }

    /// Disconnects from the PLC asynchronously.
    pub fn disconnect<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let inner = Arc::clone(&self.inner);
        
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let mut client = inner.lock().await;
            client.disconnect().await.map_err(convert_error)?;
            Ok(())
        })
    }

    /// Returns true if connected.
    #[getter]
    pub fn connected(&self) -> bool {
        self.runtime.block_on(async {
            let client = self.inner.lock().await;
            client.get_connected()
        })
    }

    /// Gets the negotiated PDU length.
    #[getter]
    pub fn pdu_length(&self) -> u16 {
        self.runtime.block_on(async {
            let client = self.inner.lock().await;
            client.get_pdu_length()
        })
    }

    /// Reads from a data block asynchronously.
    ///
    /// Args:
    ///     db_number: Data block number
    ///     start: Start byte offset
    ///     size: Number of bytes to read
    ///
    /// Returns:
    ///     bytes: The data read from the PLC
    pub fn db_read<'py>(
        &self,
        py: Python<'py>,
        db_number: i32,
        start: i32,
        size: i32,
    ) -> PyResult<Bound<'py, PyAny>> {
        let inner = Arc::clone(&self.inner);
        
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let mut client = inner.lock().await;
            let data = client.db_read(db_number, start, size)
                .await
                .map_err(convert_error)?;
            Python::with_gil(|py| {
                Ok(PyBytes::new(py, &data).into_py_any(py)?)
            })
        })
    }

    /// Writes to a data block asynchronously.
    ///
    /// Args:
    ///     db_number: Data block number
    ///     start: Start byte offset
    ///     data: Data bytes to write
    pub fn db_write<'py>(
        &self,
        py: Python<'py>,
        db_number: i32,
        start: i32,
        data: Vec<u8>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let inner = Arc::clone(&self.inner);
        
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let mut client = inner.lock().await;
            client.db_write(db_number, start, &data)
                .await
                .map_err(convert_error)?;
            Ok(())
        })
    }

    /// Reads from markers area asynchronously.
    pub fn mb_read<'py>(
        &self,
        py: Python<'py>,
        start: i32,
        size: i32,
    ) -> PyResult<Bound<'py, PyAny>> {
        let inner = Arc::clone(&self.inner);
        
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let mut client = inner.lock().await;
            let data = client.mb_read(start, size)
                .await
                .map_err(convert_error)?;
            Python::with_gil(|py| {
                Ok(PyBytes::new(py, &data).into_py_any(py)?)
            })
        })
    }

    /// Writes to markers area asynchronously.
    pub fn mb_write<'py>(
        &self,
        py: Python<'py>,
        start: i32,
        data: Vec<u8>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let inner = Arc::clone(&self.inner);
        
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let mut client = inner.lock().await;
            client.mb_write(start, &data)
                .await
                .map_err(convert_error)?;
            Ok(())
        })
    }

    /// Reads from inputs area asynchronously.
    pub fn eb_read<'py>(
        &self,
        py: Python<'py>,
        start: i32,
        size: i32,
    ) -> PyResult<Bound<'py, PyAny>> {
        let inner = Arc::clone(&self.inner);
        
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let mut client = inner.lock().await;
            let data = client.eb_read(start, size)
                .await
                .map_err(convert_error)?;
            Python::with_gil(|py| {
                Ok(PyBytes::new(py, &data).into_py_any(py)?)
            })
        })
    }

    /// Reads from outputs area asynchronously.
    pub fn ab_read<'py>(
        &self,
        py: Python<'py>,
        start: i32,
        size: i32,
    ) -> PyResult<Bound<'py, PyAny>> {
        let inner = Arc::clone(&self.inner);
        
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let mut client = inner.lock().await;
            let data = client.ab_read(start, size)
                .await
                .map_err(convert_error)?;
            Python::with_gil(|py| {
                Ok(PyBytes::new(py, &data).into_py_any(py)?)
            })
        })
    }

    /// Writes to outputs area asynchronously.
    pub fn ab_write<'py>(
        &self,
        py: Python<'py>,
        start: i32,
        data: Vec<u8>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let inner = Arc::clone(&self.inner);
        
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let mut client = inner.lock().await;
            client.ab_write(start, &data)
                .await
                .map_err(convert_error)?;
            Ok(())
        })
    }

    /// Stops the PLC asynchronously.
    pub fn plc_stop<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let inner = Arc::clone(&self.inner);
        
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let mut client = inner.lock().await;
            client.plc_stop().await.map_err(convert_error)?;
            Ok(())
        })
    }

    /// Starts the PLC (cold start) asynchronously.
    pub fn plc_cold_start<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let inner = Arc::clone(&self.inner);
        
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let mut client = inner.lock().await;
            client.plc_cold_start().await.map_err(convert_error)?;
            Ok(())
        })
    }

    /// Starts the PLC (hot start) asynchronously.
    pub fn plc_hot_start<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let inner = Arc::clone(&self.inner);
        
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let mut client = inner.lock().await;
            client.plc_hot_start().await.map_err(convert_error)?;
            Ok(())
        })
    }

    /// Gets the CPU state asynchronously.
    ///
    /// Returns:
    ///     CpuStatus: The current CPU status (Run, Stop, Unknown)
    pub fn get_cpu_state<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let inner = Arc::clone(&self.inner);
        
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let mut client = inner.lock().await;
            let status = client.get_cpu_state().await.map_err(convert_error)?;
            let py_status = match status {
                RustCpuStatus::Run => CpuStatus::Run,
                RustCpuStatus::Stop => CpuStatus::Stop,
                RustCpuStatus::Unknown => CpuStatus::Unknown,
            };
            Ok(py_status)
        })
    }
}

// =============================================================================
// Module Definition
// =============================================================================

/// Python bindings for snap7-rs - a pure Rust implementation of Snap7.
///
/// This module provides classes and functions for communicating with
/// Siemens S7 PLCs via Ethernet.
#[pymodule]
fn snap7_rs_py(m: &Bound<'_, PyModule>) -> PyResult<()> {
    
    // Classes
    m.add_class::<Client>()?;
    m.add_class::<AsyncClient>()?;
    m.add_class::<Server>()?;
    m.add_class::<DB>()?;

    // Enums
    m.add_class::<Area>()?;
    m.add_class::<Block>()?;
    m.add_class::<ConnectionType>()?;
    m.add_class::<CpuStatus>()?;
    m.add_class::<ServerArea>()?;

    // Data classes
    m.add_class::<CpuInfo>()?;
    m.add_class::<OrderCode>()?;
    m.add_class::<BlocksList>()?;
    m.add_class::<BlockInfo>()?;
    m.add_class::<Protection>()?;

    // Utility functions
    m.add_function(wrap_pyfunction!(get_bool, m)?)?;
    m.add_function(wrap_pyfunction!(set_bool, m)?)?;
    m.add_function(wrap_pyfunction!(get_int, m)?)?;
    m.add_function(wrap_pyfunction!(get_uint, m)?)?;
    m.add_function(wrap_pyfunction!(get_dint, m)?)?;
    m.add_function(wrap_pyfunction!(get_udint, m)?)?;
    m.add_function(wrap_pyfunction!(get_real, m)?)?;
    m.add_function(wrap_pyfunction!(get_lreal, m)?)?;
    m.add_function(wrap_pyfunction!(get_string, m)?)?;
    m.add_function(wrap_pyfunction!(set_int, m)?)?;
    m.add_function(wrap_pyfunction!(set_uint, m)?)?;
    m.add_function(wrap_pyfunction!(set_dint, m)?)?;
    m.add_function(wrap_pyfunction!(set_udint, m)?)?;
    m.add_function(wrap_pyfunction!(set_real, m)?)?;
    m.add_function(wrap_pyfunction!(set_lreal, m)?)?;
    m.add_function(wrap_pyfunction!(set_string, m)?)?;
    m.add_function(wrap_pyfunction!(get_byte, m)?)?;
    m.add_function(wrap_pyfunction!(set_byte, m)?)?;
    m.add_function(wrap_pyfunction!(get_word, m)?)?;
    m.add_function(wrap_pyfunction!(set_word, m)?)?;
    m.add_function(wrap_pyfunction!(get_dword, m)?)?;
    m.add_function(wrap_pyfunction!(set_dword, m)?)?;
    m.add_function(wrap_pyfunction!(get_fstring, m)?)?;
    m.add_function(wrap_pyfunction!(set_fstring, m)?)?;
    m.add_function(wrap_pyfunction!(get_sint, m)?)?;
    m.add_function(wrap_pyfunction!(set_sint, m)?)?;
    m.add_function(wrap_pyfunction!(get_usint, m)?)?;
    m.add_function(wrap_pyfunction!(set_usint, m)?)?;

    Ok(())
}
