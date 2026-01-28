//! S7 Client Implementation
//!
//! This module provides the Client class for connecting to and communicating
//! with Siemens S7 PLCs.

mod operations;

use std::time::Instant;

use crate::error::{Result, Snap7Error};
use crate::isotcp::IsoTcpSocket;
use crate::types::{
    Area, Block, BlockInfo, BlocksList, ConnectionType, CpInfo, CpuInfo, CpuStatus,
    OrderCode, Parameter, Protection, WordLen, ISO_TCP_PORT,
};

/// Maximum password length.
const MAX_PASSWORD_LENGTH: usize = 8;

/// S7 Client for PLC communication.
///
/// The Client provides methods to connect to S7 PLCs and perform various
/// operations including reading/writing data, uploading/downloading blocks,
/// and controlling the PLC.
///
/// # Example
///
/// ```rust,no_run
/// use snap7_rs::client::Client;
///
/// let mut client = Client::new();
/// client.connect("192.168.0.1", 0, 2)?;
///
/// // Read 10 bytes from DB1
/// let data = client.db_read(1, 0, 10)?;
/// println!("Data: {:?}", data);
///
/// client.disconnect()?;
/// # Ok::<(), snap7_rs::error::Snap7Error>(())
/// ```
#[derive(Debug)]
pub struct Client {
    /// ISO/TCP socket for communication.
    socket: IsoTcpSocket,

    /// Negotiated PDU size.
    pdu_size: usize,

    /// Last execution time in milliseconds.
    last_exec_time: u64,

    /// Last error code.
    last_error: i32,

    /// Connection type.
    connection_type: ConnectionType,

    /// Local TSAP.
    local_tsap: u16,

    /// Remote TSAP.
    remote_tsap: u16,

    /// Sequence counter for PDU.
    sequence: u16,
}

impl Default for Client {
    fn default() -> Self {
        Self::new()
    }
}

impl Client {
    /// Creates a new Client instance.
    pub fn new() -> Self {
        Self {
            socket: IsoTcpSocket::new(),
            pdu_size: 480, // Default, will be negotiated
            last_exec_time: 0,
            last_error: 0,
            connection_type: ConnectionType::PG,
            local_tsap: 0x0100,
            remote_tsap: 0x0102,
            sequence: 0,
        }
    }

    /// Connects to a PLC.
    ///
    /// # Arguments
    ///
    /// * `address` - IP address of the PLC.
    /// * `rack` - Rack number where the PLC is located.
    /// * `slot` - Slot number where the CPU is located.
    ///
    /// # Returns
    ///
    /// Reference to self for method chaining.
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// use snap7_rs::client::Client;
    ///
    /// let mut client = Client::new();
    /// client.connect("192.168.0.1", 0, 2)?;
    /// # Ok::<(), snap7_rs::error::Snap7Error>(())
    /// ```
    pub fn connect(&mut self, address: &str, rack: u8, slot: u8) -> Result<&mut Self> {
        self.connect_to(address, rack, slot, ISO_TCP_PORT)
    }

    /// Connects to a PLC on a specific port.
    ///
    /// # Arguments
    ///
    /// * `address` - IP address of the PLC.
    /// * `rack` - Rack number.
    /// * `slot` - Slot number.
    /// * `tcp_port` - TCP port (default is 102).
    pub fn connect_to(
        &mut self,
        address: &str,
        rack: u8,
        slot: u8,
        tcp_port: u16,
    ) -> Result<&mut Self> {
        let start = Instant::now();

        // Configure TSAP based on rack and slot
        self.setup_tsap(rack, slot);

        // Set socket TSAP
        self.socket.set_tsap(self.local_tsap, self.remote_tsap);

        // Connect TCP
        let addr = format!("{}:{}", address, tcp_port);
        self.socket.tcp_connect(&addr)?;

        // Perform ISO connection
        self.socket.iso_connect()?;

        // Negotiate PDU size
        self.negotiate_pdu_size()?;

        self.last_exec_time = start.elapsed().as_millis() as u64;

        Ok(self)
    }

    /// Sets up TSAP values based on rack, slot, and connection type.
    fn setup_tsap(&mut self, rack: u8, slot: u8) {
        // Build remote TSAP based on connection type
        let conn_type_byte = match self.connection_type {
            ConnectionType::PG => 0x01,
            ConnectionType::OP => 0x02,
            ConnectionType::Basic => 0x03,
        };

        // Local TSAP: connection type in high byte
        self.local_tsap = ((conn_type_byte as u16) << 8) | 0x00;

        // Remote TSAP: connection type in high byte, rack in high nibble, slot in low nibble of second byte
        self.remote_tsap = ((conn_type_byte as u16) << 8) | ((rack as u16) << 4) | (slot as u16);
    }

    /// Disconnects from the PLC.
    pub fn disconnect(&mut self) -> Result<()> {
        self.socket.iso_disconnect(false)
    }

    /// Returns whether the client is connected.
    pub fn get_connected(&self) -> bool {
        self.socket.is_connected()
    }

    /// Sets connection parameters.
    ///
    /// # Arguments
    ///
    /// * `address` - PLC IP address.
    /// * `local_tsap` - Local TSAP value.
    /// * `remote_tsap` - Remote TSAP value.
    pub fn set_connection_params(
        &mut self,
        _address: &str,
        local_tsap: u16,
        remote_tsap: u16,
    ) -> Result<()> {
        self.local_tsap = local_tsap;
        self.remote_tsap = remote_tsap;
        Ok(())
    }

    /// Sets the connection type.
    ///
    /// # Arguments
    ///
    /// * `connection_type` - Connection type (PG, OP, or Basic).
    pub fn set_connection_type(&mut self, connection_type: ConnectionType) {
        self.connection_type = connection_type;
    }

    /// Gets the PDU length.
    pub fn get_pdu_length(&self) -> usize {
        self.pdu_size
    }

    /// Gets the last execution time in milliseconds.
    pub fn get_exec_time(&self) -> u64 {
        self.last_exec_time
    }

    /// Gets the last error code.
    pub fn get_last_error(&self) -> i32 {
        self.last_error
    }

    /// Sets a client parameter.
    ///
    /// # Arguments
    ///
    /// * `parameter` - Parameter to set.
    /// * `value` - Value to set.
    pub fn set_param(&mut self, parameter: Parameter, value: i32) -> Result<()> {
        match parameter {
            Parameter::RemotePort => {
                // This would be applied on next connect
                Ok(())
            }
            Parameter::PingTimeout => {
                self.socket.set_connect_timeout(value as u64);
                Ok(())
            }
            Parameter::SendTimeout => {
                self.socket
                    .set_io_timeout(self.socket.recv_timeout, value as u64);
                Ok(())
            }
            Parameter::RecvTimeout => {
                self.socket
                    .set_io_timeout(value as u64, self.socket.send_timeout);
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// Gets a client parameter.
    ///
    /// # Arguments
    ///
    /// * `parameter` - Parameter to get.
    pub fn get_param(&self, parameter: Parameter) -> Result<i32> {
        match parameter {
            Parameter::RemotePort => Ok(ISO_TCP_PORT as i32),
            Parameter::PingTimeout => Ok(self.socket.connect_timeout as i32),
            Parameter::SendTimeout => Ok(self.socket.send_timeout as i32),
            Parameter::RecvTimeout => Ok(self.socket.recv_timeout as i32),
            Parameter::PduRequest => Ok(self.pdu_size as i32),
            _ => Ok(0),
        }
    }

    // =========================================================================
    // PLC Control Operations
    // =========================================================================

    /// Puts the CPU in STOP mode.
    pub fn plc_stop(&mut self) -> Result<()> {
        self.check_connected()?;
        let start = Instant::now();

        let request = self.build_plc_stop_request();
        let response = self.socket.iso_exchange_buffer(&request)?;
        self.parse_plc_control_response(&response)?;

        self.last_exec_time = start.elapsed().as_millis() as u64;
        Ok(())
    }

    /// Puts the CPU in RUN mode (cold start).
    pub fn plc_cold_start(&mut self) -> Result<()> {
        self.check_connected()?;
        let start = Instant::now();

        let request = self.build_plc_start_request(true);
        let response = self.socket.iso_exchange_buffer(&request)?;
        self.parse_plc_control_response(&response)?;

        self.last_exec_time = start.elapsed().as_millis() as u64;
        Ok(())
    }

    /// Puts the CPU in RUN mode (hot start).
    pub fn plc_hot_start(&mut self) -> Result<()> {
        self.check_connected()?;
        let start = Instant::now();

        let request = self.build_plc_start_request(false);
        let response = self.socket.iso_exchange_buffer(&request)?;
        self.parse_plc_control_response(&response)?;

        self.last_exec_time = start.elapsed().as_millis() as u64;
        Ok(())
    }

    /// Gets the CPU state.
    pub fn get_cpu_state(&mut self) -> Result<CpuStatus> {
        self.check_connected()?;
        let start = Instant::now();

        let request = self.build_get_cpu_state_request();
        let response = self.socket.iso_exchange_buffer(&request)?;
        let status = self.parse_get_cpu_state_response(&response)?;

        self.last_exec_time = start.elapsed().as_millis() as u64;
        Ok(status)
    }

    /// Gets CPU information.
    pub fn get_cpu_info(&mut self) -> Result<CpuInfo> {
        self.check_connected()?;
        let start = Instant::now();

        // Read SZL 0x001C to get CPU info
        let szl_data = self.read_szl_internal(0x001C, 0x0000)?;
        let info = self.parse_cpu_info(&szl_data)?;

        self.last_exec_time = start.elapsed().as_millis() as u64;
        Ok(info)
    }

    // =========================================================================
    // Read/Write Operations
    // =========================================================================

    /// Reads a part of a DB from the PLC.
    ///
    /// # Arguments
    ///
    /// * `db_number` - Number of the DB to read.
    /// * `start` - Byte index from where to start reading.
    /// * `size` - Number of bytes to read.
    ///
    /// # Returns
    ///
    /// Buffer containing the read data.
    pub fn db_read(&mut self, db_number: i32, start: i32, size: i32) -> Result<Vec<u8>> {
        self.read_area(Area::DB, db_number, start, size)
    }

    /// Writes a part of a DB to the PLC.
    ///
    /// # Arguments
    ///
    /// * `db_number` - Number of the DB to write.
    /// * `start` - Byte index from where to start writing.
    /// * `data` - Data to write.
    pub fn db_write(&mut self, db_number: i32, start: i32, data: &[u8]) -> Result<()> {
        self.write_area(Area::DB, db_number, start, data)
    }

    /// Reads from a PLC memory area.
    ///
    /// # Arguments
    ///
    /// * `area` - Memory area to read from.
    /// * `db_number` - DB number (only used for Area::DB).
    /// * `start` - Start address.
    /// * `size` - Number of bytes to read.
    pub fn read_area(
        &mut self,
        area: Area,
        db_number: i32,
        start: i32,
        size: i32,
    ) -> Result<Vec<u8>> {
        self.check_connected()?;
        let time_start = Instant::now();

        let word_len = area.word_len();
        let mut result = Vec::with_capacity(size as usize);
        let mut offset = start;
        let mut remaining = size;

        // Calculate max read size based on PDU size
        let max_read = self.calculate_max_read_size(word_len);

        while remaining > 0 {
            let chunk_size = std::cmp::min(remaining, max_read);

            let request =
                self.build_read_area_request(area, db_number, offset, chunk_size, word_len);
            let response = self.socket.iso_exchange_buffer(&request)?;
            let chunk = self.parse_read_area_response(&response)?;

            result.extend_from_slice(&chunk);
            offset += chunk_size;
            remaining -= chunk_size;
        }

        self.last_exec_time = time_start.elapsed().as_millis() as u64;
        Ok(result)
    }

    /// Writes to a PLC memory area.
    ///
    /// # Arguments
    ///
    /// * `area` - Memory area to write to.
    /// * `db_number` - DB number (only used for Area::DB).
    /// * `start` - Start address.
    /// * `data` - Data to write.
    pub fn write_area(
        &mut self,
        area: Area,
        db_number: i32,
        start: i32,
        data: &[u8],
    ) -> Result<()> {
        self.check_connected()?;
        let time_start = Instant::now();

        let word_len = area.word_len();
        let mut offset = start;
        let mut data_offset = 0;
        let total_size = data.len();

        // Calculate max write size based on PDU size
        let max_write = self.calculate_max_write_size(word_len);

        while data_offset < total_size {
            let chunk_size = std::cmp::min(total_size - data_offset, max_write);
            let chunk = &data[data_offset..data_offset + chunk_size];

            let request =
                self.build_write_area_request(area, db_number, offset, word_len, chunk);
            let response = self.socket.iso_exchange_buffer(&request)?;
            self.parse_write_area_response(&response)?;

            offset += chunk_size as i32;
            data_offset += chunk_size;
        }

        self.last_exec_time = time_start.elapsed().as_millis() as u64;
        Ok(())
    }

    /// Reads from the output process image area (IPU).
    pub fn ab_read(&mut self, start: i32, size: i32) -> Result<Vec<u8>> {
        self.read_area(Area::PA, 0, start, size)
    }

    /// Writes to the output process image area (IPU).
    pub fn ab_write(&mut self, start: i32, data: &[u8]) -> Result<()> {
        self.write_area(Area::PA, 0, start, data)
    }

    /// Reads from the input process image area.
    pub fn eb_read(&mut self, start: i32, size: i32) -> Result<Vec<u8>> {
        self.read_area(Area::PE, 0, start, size)
    }

    /// Writes to the input process image area.
    pub fn eb_write(&mut self, start: i32, data: &[u8]) -> Result<()> {
        self.write_area(Area::PE, 0, start, data)
    }

    /// Reads from the marker (flags) area.
    pub fn mb_read(&mut self, start: i32, size: i32) -> Result<Vec<u8>> {
        self.read_area(Area::MK, 0, start, size)
    }

    /// Writes to the marker (flags) area.
    pub fn mb_write(&mut self, start: i32, data: &[u8]) -> Result<()> {
        self.write_area(Area::MK, 0, start, data)
    }

    /// Reads counters from the PLC.
    pub fn ct_read(&mut self, start: i32, amount: i32) -> Result<Vec<u8>> {
        self.read_area(Area::CT, 0, start, amount)
    }

    /// Writes counters to the PLC.
    pub fn ct_write(&mut self, start: i32, data: &[u8]) -> Result<()> {
        self.write_area(Area::CT, 0, start, data)
    }

    /// Reads timers from the PLC.
    pub fn tm_read(&mut self, start: i32, amount: i32) -> Result<Vec<u8>> {
        self.read_area(Area::TM, 0, start, amount)
    }

    /// Writes timers to the PLC.
    pub fn tm_write(&mut self, start: i32, data: &[u8]) -> Result<()> {
        self.write_area(Area::TM, 0, start, data)
    }

    // =========================================================================
    // Block Operations
    // =========================================================================

    /// Lists the blocks in the PLC.
    pub fn list_blocks(&mut self) -> Result<BlocksList> {
        self.check_connected()?;
        let start = Instant::now();

        let request = self.build_list_blocks_request();
        let response = self.socket.iso_exchange_buffer(&request)?;
        let blocks = self.parse_list_blocks_response(&response)?;

        self.last_exec_time = start.elapsed().as_millis() as u64;
        Ok(blocks)
    }

    /// Lists blocks of a specific type.
    ///
    /// # Arguments
    ///
    /// * `block_type` - Type of blocks to list.
    ///
    /// # Returns
    ///
    /// Vector of block numbers.
    pub fn list_blocks_of_type(&mut self, block_type: Block) -> Result<Vec<u16>> {
        self.check_connected()?;
        let start = Instant::now();

        let request = self.build_list_blocks_of_type_request(block_type);
        let response = self.socket.iso_exchange_buffer(&request)?;
        let blocks = self.parse_list_blocks_of_type_response(&response)?;

        self.last_exec_time = start.elapsed().as_millis() as u64;
        Ok(blocks)
    }

    /// Gets information about a specific block.
    ///
    /// # Arguments
    ///
    /// * `block_type` - Type of the block.
    /// * `block_number` - Number of the block.
    pub fn get_block_info(&mut self, block_type: Block, block_number: i32) -> Result<BlockInfo> {
        self.check_connected()?;
        let start = Instant::now();

        let request = self.build_get_block_info_request(block_type, block_number);
        let response = self.socket.iso_exchange_buffer(&request)?;
        let info = self.parse_get_block_info_response(&response)?;

        self.last_exec_time = start.elapsed().as_millis() as u64;
        Ok(info)
    }

    /// Uploads (reads) a block from the PLC.
    ///
    /// # Arguments
    ///
    /// * `block_type` - Type of the block to upload.
    /// * `block_number` - Number of the block.
    ///
    /// # Returns
    ///
    /// The raw binary content of the block.
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// use snap7_rs::client::Client;
    /// use snap7_rs::types::Block;
    ///
    /// let mut client = Client::new();
    /// client.connect("192.168.0.1", 0, 2)?;
    ///
    /// // Upload DB1 content
    /// let block_data = client.full_upload(Block::DB, 1)?;
    /// println!("Block size: {} bytes", block_data.len());
    /// # Ok::<(), snap7_rs::error::Snap7Error>(())
    /// ```
    pub fn full_upload(&mut self, block_type: Block, block_number: i32) -> Result<Vec<u8>> {
        self.check_connected()?;
        let start = Instant::now();

        // Step 1: Start upload
        let request = self.build_start_upload_request(block_type, block_number);
        let response = self.socket.iso_exchange_buffer(&request)?;
        let (upload_id, block_len) = self.parse_start_upload_response(&response)?;

        // Step 2: Upload data in chunks
        let mut block_data = Vec::with_capacity(block_len);
        let mut more_data = true;

        while more_data {
            let request = self.build_upload_request(upload_id);
            let response = self.socket.iso_exchange_buffer(&request)?;
            let (chunk, has_more) = self.parse_upload_response(&response)?;
            block_data.extend_from_slice(&chunk);
            more_data = has_more;
        }

        // Step 3: End upload
        let request = self.build_end_upload_request(upload_id);
        let _response = self.socket.iso_exchange_buffer(&request)?;

        self.last_exec_time = start.elapsed().as_millis() as u64;
        Ok(block_data)
    }

    /// Alias for `full_upload` - uploads a block from the PLC.
    pub fn upload(&mut self, block_type: Block, block_number: i32) -> Result<Vec<u8>> {
        self.full_upload(block_type, block_number)
    }

    /// Downloads (writes) a block to the PLC.
    ///
    /// # Arguments
    ///
    /// * `block_type` - Type of the block to download.
    /// * `block_number` - Number of the block.
    /// * `data` - The binary content of the block.
    ///
    /// # Note
    ///
    /// The PLC must be in STOP mode for downloading blocks (for most PLCs).
    pub fn download(&mut self, block_type: Block, block_number: i32, data: &[u8]) -> Result<()> {
        self.check_connected()?;
        let start = Instant::now();

        // Calculate load memory size (data length + header overhead)
        let load_mem_size = data.len() + 36; // Approximate header size

        // Step 1: Request download
        let request = self.build_request_download_request(block_type, block_number, data, load_mem_size);
        let response = self.socket.iso_exchange_buffer(&request)?;
        self.parse_request_download_response(&response)?;

        // Step 2: Download data in chunks
        let download_id = 1u32; // Fixed ID for simplicity
        let max_chunk = self.pdu_size - 32; // Leave room for headers

        for (i, chunk) in data.chunks(max_chunk).enumerate() {
            let is_last = (i + 1) * max_chunk >= data.len();
            let request = self.build_download_block_request(download_id, chunk, is_last);
            let response = self.socket.iso_exchange_buffer(&request)?;
            self.parse_download_block_response(&response)?;
        }

        // Step 3: End download
        let request = self.build_download_end_request(block_type, block_number);
        let response = self.socket.iso_exchange_buffer(&request)?;
        self.parse_request_download_response(&response)?; // Uses same response format

        self.last_exec_time = start.elapsed().as_millis() as u64;
        Ok(())
    }

    /// Deletes a block from the PLC.
    ///
    /// # Arguments
    ///
    /// * `block_type` - Type of the block to delete.
    /// * `block_number` - Number of the block.
    ///
    /// # Note
    ///
    /// The PLC must be in STOP mode for deleting blocks.
    pub fn delete(&mut self, block_type: Block, block_number: i32) -> Result<()> {
        self.check_connected()?;
        let start = Instant::now();

        let request = self.build_delete_block_request(block_type, block_number);
        let response = self.socket.iso_exchange_buffer(&request)?;
        self.parse_delete_block_response(&response)?;

        self.last_exec_time = start.elapsed().as_millis() as u64;
        Ok(())
    }

    /// Gets a DB's complete content.
    ///
    /// This is a convenience function that reads the entire DB
    /// using normal read operations rather than block upload.
    ///
    /// # Arguments
    ///
    /// * `db_number` - Number of the DB.
    ///
    /// # Returns
    ///
    /// The complete data content of the DB.
    pub fn db_get(&mut self, db_number: i32) -> Result<Vec<u8>> {
        self.check_connected()?;
        let start = Instant::now();

        // First, get the DB info to know its size
        let info = self.get_block_info(Block::DB, db_number)?;
        let db_size = info.mc7_size as i32;

        if db_size <= 0 {
            return Ok(Vec::new());
        }

        // Read the entire DB in one call (or multiple if needed)
        let data = self.db_read(db_number, 0, db_size)?;

        self.last_exec_time = start.elapsed().as_millis() as u64;
        Ok(data)
    }

    /// Fills a DB with a specified byte value.
    ///
    /// # Arguments
    ///
    /// * `db_number` - Number of the DB.
    /// * `fill_byte` - Byte value to fill with.
    pub fn db_fill(&mut self, db_number: i32, fill_byte: u8) -> Result<()> {
        self.check_connected()?;
        let start = Instant::now();

        // Get DB size
        let info = self.get_block_info(Block::DB, db_number)?;
        let db_size = info.mc7_size as usize;

        if db_size == 0 {
            return Ok(());
        }

        // Create fill buffer
        let fill_data = vec![fill_byte; db_size];
        
        // Write in chunks
        let max_write = self.calculate_max_write_size(WordLen::Byte);
        for (i, chunk) in fill_data.chunks(max_write).enumerate() {
            let offset = i * max_write;
            self.db_write(db_number, offset as i32, chunk)?;
        }

        self.last_exec_time = start.elapsed().as_millis() as u64;
        Ok(())
    }

    /// Parses block information from a binary block data buffer.
    ///
    /// This function extracts block metadata from a raw block image
    /// (typically obtained via `full_upload()`).
    ///
    /// # Arguments
    ///
    /// * `block_data` - Binary block data (from full_upload).
    ///
    /// # Returns
    ///
    /// Parsed `BlockInfo` structure.
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// use snap7_rs::client::Client;
    /// use snap7_rs::types::Block;
    ///
    /// let mut client = Client::new();
    /// client.connect("192.168.0.1", 0, 2)?;
    /// let block_data = client.full_upload(Block::DB, 1)?;
    /// let info = client.get_pg_block_info(&block_data)?;
    /// println!("Block type: {}", info.blk_type);
    /// # Ok::<(), snap7_rs::error::Snap7Error>(())
    /// ```
    pub fn get_pg_block_info(&self, block_data: &[u8]) -> Result<BlockInfo> {
        // Minimum size for a valid block header
        const MIN_BLOCK_HEADER_SIZE: usize = 36;
        const BLOCK_FOOTER_SIZE: usize = 36;

        if block_data.len() < MIN_BLOCK_HEADER_SIZE {
            return Err(Snap7Error::BufferTooSmall {
                needed: MIN_BLOCK_HEADER_SIZE,
                available: block_data.len(),
            });
        }

        // Parse compact block info (TS7CompactBlockInfo structure)
        // Offset 0-1: Cst_pp (constant)
        // Offset 2: Unknown (0x01)
        // Offset 3: BlkFlags
        // Offset 4: BlkLang
        // Offset 5: SubBlkType
        // Offset 6-7: BlkNum (big endian)
        // Offset 8-11: LenLoadMem (big endian)
        // Offset 12-15: BlkSec
        // Offset 16-19: CodeTime_ms
        // Offset 20-21: CodeTime_dy
        // Offset 22-25: IntfTime_ms
        // Offset 26-27: IntfTime_dy
        // Offset 28-29: SbbLen
        // Offset 30-31: AddLen
        // Offset 32-33: LocDataLen
        // Offset 34-35: MC7Len

        let blk_flags = block_data[3] as i32;
        let blk_lang = block_data[4] as i32;
        let blk_type = block_data[5] as i32;
        let blk_number = u16::from_be_bytes([block_data[6], block_data[7]]) as i32;
        let load_size = u32::from_be_bytes([
            block_data[8],
            block_data[9],
            block_data[10],
            block_data[11],
        ]) as i32;
        let code_time_dy = u16::from_be_bytes([block_data[20], block_data[21]]);
        let intf_time_dy = u16::from_be_bytes([block_data[26], block_data[27]]);
        let sbb_length = u16::from_be_bytes([block_data[28], block_data[29]]) as i32;
        let local_data = u16::from_be_bytes([block_data[32], block_data[33]]) as i32;
        let mc7_size = u16::from_be_bytes([block_data[34], block_data[35]]) as i32;

        // Parse code date from days since 1984
        let code_date = Self::days_to_date(code_time_dy);
        let intf_date = Self::days_to_date(intf_time_dy);

        // Parse footer if available
        let (author, family, header) = if block_data.len() >= load_size as usize {
            let footer_offset = load_size as usize - BLOCK_FOOTER_SIZE;
            if footer_offset + 40 <= block_data.len() {
                // Footer structure:
                // Offset 20-27: Author
                // Offset 28-35: Family
                // Offset 36-43: Header
                let author = Self::bytes_to_string(&block_data[footer_offset + 20..footer_offset + 28]);
                let family = Self::bytes_to_string(&block_data[footer_offset + 28..footer_offset + 36]);
                let header = if footer_offset + 44 <= block_data.len() {
                    Self::bytes_to_string(&block_data[footer_offset + 36..footer_offset + 44])
                } else {
                    String::new()
                };
                (author, family, header)
            } else {
                (String::new(), String::new(), String::new())
            }
        } else {
            (String::new(), String::new(), String::new())
        };

        Ok(BlockInfo {
            blk_type,
            blk_number,
            blk_lang,
            blk_flags,
            mc7_size,
            load_size,
            local_data,
            sbb_length,
            checksum: 0, // Not available from block header
            version: 0,  // Not available from block header
            code_date,
            intf_date,
            author,
            family,
            header,
        })
    }

    /// Converts days since 1984 to a date string.
    fn days_to_date(days: u16) -> String {
        let mut remaining_days = days as i32;
        let mut year = 1984i32;

        loop {
            let days_in_year = if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) {
                366
            } else {
                365
            };
            if remaining_days < days_in_year {
                break;
            }
            remaining_days -= days_in_year;
            year += 1;
        }

        let is_leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let days_in_months: [i32; 12] = if is_leap {
            [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
        } else {
            [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
        };

        let mut month = 1;
        for days_in_month in &days_in_months {
            if remaining_days < *days_in_month {
                break;
            }
            remaining_days -= *days_in_month;
            month += 1;
        }
        let day = remaining_days + 1;

        format!("{:04}/{:02}/{:02}", year, month, day)
    }

    /// Converts bytes to a trimmed string.
    fn bytes_to_string(data: &[u8]) -> String {
        String::from_utf8_lossy(data)
            .trim_end_matches('\0')
            .trim()
            .to_string()
    }

    // =========================================================================
    // Session and Security
    // =========================================================================

    /// Sets the session password.
    ///
    /// # Arguments
    ///
    /// * `password` - Password (max 8 characters).
    pub fn set_session_password(&mut self, password: &str) -> Result<()> {
        if password.len() > MAX_PASSWORD_LENGTH {
            return Err(Snap7Error::ValueOutOfRange {
                value: password.len().to_string(),
                min: "0".to_string(),
                max: MAX_PASSWORD_LENGTH.to_string(),
            });
        }

        self.check_connected()?;
        let start = Instant::now();

        let request = self.build_set_password_request(password);
        let response = self.socket.iso_exchange_buffer(&request)?;
        self.parse_password_response(&response)?;

        self.last_exec_time = start.elapsed().as_millis() as u64;
        Ok(())
    }

    /// Clears the session password.
    pub fn clear_session_password(&mut self) -> Result<()> {
        self.check_connected()?;
        let start = Instant::now();

        let request = self.build_clear_password_request();
        let response = self.socket.iso_exchange_buffer(&request)?;
        self.parse_password_response(&response)?;

        self.last_exec_time = start.elapsed().as_millis() as u64;
        Ok(())
    }

    /// Gets protection information.
    pub fn get_protection(&mut self) -> Result<Protection> {
        self.check_connected()?;
        let start = Instant::now();

        // Read SZL 0x0232 to get protection info
        let szl_data = self.read_szl_internal(0x0232, 0x0004)?;
        let protection = self.parse_protection(&szl_data)?;

        self.last_exec_time = start.elapsed().as_millis() as u64;
        Ok(protection)
    }

    // =========================================================================
    // System Information
    // =========================================================================

    /// Gets communication processor info.
    pub fn get_cp_info(&mut self) -> Result<CpInfo> {
        Ok(CpInfo {
            max_pdu_length: self.pdu_size as u16,
            max_connections: 32, // Typical value
            max_mpi_rate: 0,
            max_bus_rate: 0,
        })
    }

    /// Gets the order code.
    pub fn get_order_code(&mut self) -> Result<OrderCode> {
        self.check_connected()?;
        let start = Instant::now();

        // Read SZL 0x0011 index 0x0000 to get order code
        let szl_data = self.read_szl_internal(0x0011, 0x0000)?;
        let order = self.parse_order_code(&szl_data)?;

        self.last_exec_time = start.elapsed().as_millis() as u64;
        Ok(order)
    }

    // =========================================================================
    // Multi-Variable Operations
    // =========================================================================

    /// Reads multiple variables in a single request.
    ///
    /// This is more efficient than multiple `read_area` calls when reading
    /// from multiple locations.
    ///
    /// # Arguments
    ///
    /// * `items` - Vector of read specifications: (area, db_number, start, size)
    ///
    /// # Returns
    ///
    /// Vector of byte arrays, one for each item. Failed items return empty vectors.
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// use snap7_rs::client::Client;
    /// use snap7_rs::types::Area;
    ///
    /// let mut client = Client::new();
    /// client.connect("192.168.0.1", 0, 2)?;
    ///
    /// let items = vec![
    ///     (Area::DB, 1, 0, 10),   // DB1, offset 0, 10 bytes
    ///     (Area::DB, 2, 0, 20),   // DB2, offset 0, 20 bytes
    ///     (Area::MK, 0, 0, 4),    // Markers, offset 0, 4 bytes
    /// ];
    ///
    /// let results = client.read_multi_vars(&items)?;
    /// # Ok::<(), snap7_rs::error::Snap7Error>(())
    /// ```
    pub fn read_multi_vars(&mut self, items: &[(Area, i32, i32, i32)]) -> Result<Vec<Vec<u8>>> {
        self.check_connected()?;
        let start = Instant::now();

        if items.is_empty() {
            return Ok(Vec::new());
        }

        if items.len() > 20 {
            return Err(Snap7Error::ValueOutOfRange {
                value: items.len().to_string(),
                min: "1".to_string(),
                max: "20".to_string(),
            });
        }

        let request = self.build_read_multi_vars_request(items);
        let response = self.socket.iso_exchange_buffer(&request)?;
        let results = self.parse_read_multi_vars_response(&response)?;

        self.last_exec_time = start.elapsed().as_millis() as u64;
        Ok(results)
    }

    /// Writes multiple variables in a single request.
    ///
    /// # Arguments
    ///
    /// * `items` - Vector of write specifications: (area, db_number, start, data)
    ///
    /// # Returns
    ///
    /// Vector of return codes for each item.
    pub fn write_multi_vars(&mut self, items: &[(Area, i32, i32, Vec<u8>)]) -> Result<Vec<u8>> {
        self.check_connected()?;
        let start = Instant::now();

        if items.is_empty() {
            return Ok(Vec::new());
        }

        if items.len() > 20 {
            return Err(Snap7Error::ValueOutOfRange {
                value: items.len().to_string(),
                min: "1".to_string(),
                max: "20".to_string(),
            });
        }

        let request = self.build_write_multi_vars_request(items);
        let response = self.socket.iso_exchange_buffer(&request)?;
        let results = self.parse_write_multi_vars_response(&response)?;

        self.last_exec_time = start.elapsed().as_millis() as u64;
        Ok(results)
    }

    // =========================================================================
    // Date/Time Operations
    // =========================================================================

    /// Gets the PLC date and time.
    ///
    /// # Returns
    ///
    /// Tuple of (year, month, day, hour, minute, second, millisecond)
    pub fn get_plc_datetime(&mut self) -> Result<(i32, u32, u32, u32, u32, u32, u32)> {
        self.check_connected()?;
        let start = Instant::now();

        let request = self.build_get_plc_datetime_request();
        let response = self.socket.iso_exchange_buffer(&request)?;
        let datetime = self.parse_get_plc_datetime_response(&response)?;

        self.last_exec_time = start.elapsed().as_millis() as u64;
        Ok(datetime)
    }

    /// Sets the PLC date and time.
    ///
    /// # Arguments
    ///
    /// * `year` - Year (e.g., 2026)
    /// * `month` - Month (1-12)
    /// * `day` - Day (1-31)
    /// * `hour` - Hour (0-23)
    /// * `minute` - Minute (0-59)
    /// * `second` - Second (0-59)
    pub fn set_plc_datetime(
        &mut self,
        year: i32,
        month: u32,
        day: u32,
        hour: u32,
        minute: u32,
        second: u32,
    ) -> Result<()> {
        self.check_connected()?;
        let start = Instant::now();

        let request = self.build_set_plc_datetime_request(year, month, day, hour, minute, second);
        let response = self.socket.iso_exchange_buffer(&request)?;
        self.parse_set_plc_datetime_response(&response)?;

        self.last_exec_time = start.elapsed().as_millis() as u64;
        Ok(())
    }

    // =========================================================================
    // SZL (System Status List) Operations
    // =========================================================================

    /// Reads SZL data from the PLC.
    ///
    /// SZL (Systemzustandsliste / System Status List) contains various
    /// information about the PLC configuration and state.
    ///
    /// # Arguments
    ///
    /// * `id` - SZL ID
    /// * `index` - SZL index
    ///
    /// # Returns
    ///
    /// Raw SZL data bytes.
    pub fn read_szl(&mut self, id: u16, index: u16) -> Result<Vec<u8>> {
        self.check_connected()?;
        let start = Instant::now();

        let data = self.read_szl_internal(id, index)?;

        self.last_exec_time = start.elapsed().as_millis() as u64;
        Ok(data)
    }

    /// Gets the list of available SZL IDs.
    pub fn read_szl_list(&mut self) -> Result<Vec<u16>> {
        self.check_connected()?;
        let start = Instant::now();

        let request = self.build_read_szl_list_request();
        let response = self.socket.iso_exchange_buffer(&request)?;
        let ids = self.parse_szl_list_response(&response)?;

        self.last_exec_time = start.elapsed().as_millis() as u64;
        Ok(ids)
    }

    // =========================================================================
    // Advanced PLC Operations
    // =========================================================================

    /// Sets the PLC date and time using the current system time.
    pub fn set_plc_system_datetime(&mut self) -> Result<()> {
        use std::time::SystemTime;
        
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_err(|_| Snap7Error::Other("System time error".into()))?;
        
        let secs = now.as_secs();
        let days_since_1970 = secs / 86400;
        let time_of_day = secs % 86400;
        
        // Calculate year, month, day
        let mut days = days_since_1970 as i64;
        let mut year = 1970i32;
        
        loop {
            let days_in_year = if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) {
                366
            } else {
                365
            };
            if days < days_in_year {
                break;
            }
            days -= days_in_year;
            year += 1;
        }
        
        let is_leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let days_in_months: [i64; 12] = if is_leap {
            [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
        } else {
            [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
        };
        
        let mut month = 1u32;
        for days_in_month in days_in_months.iter() {
            if days < *days_in_month {
                break;
            }
            days -= *days_in_month;
            month += 1;
        }
        let day = (days + 1) as u32;
        
        let hour = (time_of_day / 3600) as u32;
        let minute = ((time_of_day % 3600) / 60) as u32;
        let second = (time_of_day % 60) as u32;
        
        self.set_plc_datetime(year, month, day, hour, minute, second)
    }

    /// Copies RAM to ROM.
    ///
    /// This operation transfers the current PLC configuration from
    /// volatile memory (RAM) to non-volatile memory (ROM).
    ///
    /// # Arguments
    ///
    /// * `timeout_ms` - Timeout in milliseconds (operation can take a while)
    pub fn copy_ram_to_rom(&mut self, timeout_ms: u32) -> Result<()> {
        self.check_connected()?;
        let start = Instant::now();

        let seq = self.next_sequence();
        let request = operations::build_copy_ram_to_rom_request(seq, timeout_ms);
        let response = self.socket.iso_exchange_buffer(&request)?;
        operations::parse_plc_control_response(&response)?;

        self.last_exec_time = start.elapsed().as_millis() as u64;
        Ok(())
    }

    /// Compresses PLC memory.
    ///
    /// This operation reorganizes the PLC memory to reclaim
    /// space from deleted blocks.
    ///
    /// # Arguments
    ///
    /// * `timeout_ms` - Timeout in milliseconds (operation can take a while)
    pub fn compress(&mut self, timeout_ms: u32) -> Result<()> {
        self.check_connected()?;
        let start = Instant::now();

        let seq = self.next_sequence();
        let request = operations::build_compress_request(seq, timeout_ms);
        let response = self.socket.iso_exchange_buffer(&request)?;
        operations::parse_plc_control_response(&response)?;

        self.last_exec_time = start.elapsed().as_millis() as u64;
        Ok(())
    }

    /// Resets the connection.
    ///
    /// # Arguments
    ///
    /// * `reconnect` - If true, attempt to reconnect after reset
    pub fn reset(&mut self, reconnect: bool) -> Result<()> {
        // Store connection parameters before disconnect
        let addr = self.socket.remote_addr().map(|a| a.to_string());
        let local_tsap = self.local_tsap;
        let remote_tsap = self.remote_tsap;
        
        // Disconnect
        self.disconnect()?;
        
        if reconnect {
            // Reconnect using stored parameters
            if let Some(address) = addr {
                // Parse address without port to get just IP
                let ip = address.split(':').next().unwrap_or(&address);
                self.socket.tcp_connect(format!("{}:102", ip))?;
                self.socket.set_tsap(local_tsap, remote_tsap);
                self.socket.iso_connect()?;
                self.negotiate_pdu_size()?;
            }
        }
        
        Ok(())
    }

    // =========================================================================
    // Internal Helpers
    // =========================================================================

    /// Checks if connected and returns an error if not.
    fn check_connected(&self) -> Result<()> {
        if !self.socket.is_connected() {
            return Err(Snap7Error::NotConnected);
        }
        Ok(())
    }

    /// Gets the next sequence number.
    fn next_sequence(&mut self) -> u16 {
        self.sequence = self.sequence.wrapping_add(1);
        if self.sequence == 0 {
            self.sequence = 1;
        }
        self.sequence
    }

    /// Calculates maximum read size based on PDU size.
    fn calculate_max_read_size(&self, _word_len: WordLen) -> i32 {
        // PDU size minus headers
        // S7 header: 10-12 bytes, Read response header: ~4 bytes
        (self.pdu_size - 18) as i32
    }

    /// Calculates maximum write size based on PDU size.
    fn calculate_max_write_size(&self, _word_len: WordLen) -> usize {
        // PDU size minus headers
        // S7 header: 10-12 bytes, Write request header: ~12 bytes per item
        self.pdu_size - 28
    }

    /// Reads SZL data.
    fn read_szl_internal(&mut self, id: u16, index: u16) -> Result<Vec<u8>> {
        let request = self.build_read_szl_request(id, index);
        let response = self.socket.iso_exchange_buffer(&request)?;
        self.parse_read_szl_response(&response)
    }
}

// Implement context manager pattern (Drop already implemented via IsoTcpSocket)
impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.disconnect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_client_creation() {
        let client = Client::new();
        assert!(!client.get_connected());
        assert_eq!(client.pdu_size, 480);
    }

    #[test]
    fn test_tsap_setup() {
        let mut client = Client::new();
        client.setup_tsap(0, 2);
        assert_eq!(client.remote_tsap, 0x0102);
    }

    #[test]
    fn test_max_read_size() {
        let client = Client::new();
        let max_read = client.calculate_max_read_size(WordLen::Byte);
        assert!(max_read > 0);
        assert!(max_read < client.pdu_size as i32);
    }
}
