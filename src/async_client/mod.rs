//! Async S7 Client Implementation
//!
//! This module provides an asynchronous version of the S7 client using tokio.
//!
//! # Example
//!
//! ```rust,ignore
//! use snap7_rs::async_client::AsyncClient;
//!
//! #[tokio::main]
//! async fn main() -> Result<(), snap7_rs::error::Snap7Error> {
//!     let mut client = AsyncClient::new();
//!     client.connect("192.168.0.1", 0, 2).await?;
//!     
//!     let data = client.db_read(1, 0, 10).await?;
//!     println!("Data: {:?}", data);
//!     
//!     client.disconnect().await?;
//!     Ok(())
//! }
//! ```

use std::net::SocketAddr;
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::Duration;

use byteorder::{BigEndian, ByteOrder};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;

use crate::error::{Result, Snap7Error};
use crate::isotcp::packet::{CotpConnect, TpktHeader};
use crate::types::{Area, ConnectionType, CpuStatus, WordLen, ISO_TCP_PORT};

pub mod operations;

/// Default timeout for operations.
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(5);

/// Default recv timeout.
const DEFAULT_RECV_TIMEOUT: Duration = Duration::from_secs(3);

/// S7 Async Client for non-blocking PLC communication.
///
/// This client uses tokio for async I/O operations, making it suitable
/// for high-performance applications that need to communicate with
/// multiple PLCs concurrently.
#[derive(Debug)]
pub struct AsyncClient {
    /// TCP connection
    stream: Option<TcpStream>,
    /// Connection type
    connection_type: ConnectionType,
    /// Local TSAP
    local_tsap: u16,
    /// Remote TSAP
    remote_tsap: u16,
    /// Negotiated PDU length
    pdu_length: u16,
    /// Last PDU reference
    pdu_ref: AtomicU16,
    /// Connection timeout
    connect_timeout: Duration,
    /// Receive timeout
    recv_timeout: Duration,
}

impl Default for AsyncClient {
    fn default() -> Self {
        Self::new()
    }
}

impl AsyncClient {
    /// Creates a new async client.
    pub fn new() -> Self {
        Self {
            stream: None,
            connection_type: ConnectionType::PG,
            local_tsap: 0x0100,
            remote_tsap: 0x0102,
            pdu_length: 0,
            pdu_ref: AtomicU16::new(1),
            connect_timeout: DEFAULT_TIMEOUT,
            recv_timeout: DEFAULT_RECV_TIMEOUT,
        }
    }

    /// Sets the connection type.
    pub fn set_connection_type(&mut self, conn_type: ConnectionType) {
        self.connection_type = conn_type;
    }

    /// Sets the connection timeout.
    pub fn set_connect_timeout(&mut self, timeout: Duration) {
        self.connect_timeout = timeout;
    }

    /// Sets the receive timeout.
    pub fn set_recv_timeout(&mut self, timeout: Duration) {
        self.recv_timeout = timeout;
    }

    /// Connects to the PLC with default port 102.
    pub async fn connect(&mut self, address: &str, rack: i32, slot: i32) -> Result<()> {
        self.connect_to(address, rack, slot, ISO_TCP_PORT).await
    }

    /// Connects to the PLC with custom port.
    pub async fn connect_to(
        &mut self,
        address: &str,
        rack: i32,
        slot: i32,
        port: u16,
    ) -> Result<()> {
        // Build remote TSAP from rack and slot
        self.remote_tsap = match self.connection_type {
            ConnectionType::PG => 0x0100 | ((rack as u16) << 5) | (slot as u16),
            ConnectionType::OP => 0x0200 | ((rack as u16) << 5) | (slot as u16),
            ConnectionType::Basic => 0x0300 | ((rack as u16) << 5) | (slot as u16),
        };

        // Connect TCP
        let addr: SocketAddr = format!("{}:{}", address, port)
            .parse()
            .map_err(|e| Snap7Error::IsoConnect(format!("Invalid address: {}", e)))?;

        let stream = timeout(self.connect_timeout, TcpStream::connect(addr))
            .await
            .map_err(|_| Snap7Error::Timeout)?
            .map_err(|e| Snap7Error::IsoConnect(e.to_string()))?;

        self.stream = Some(stream);

        // ISO connection
        self.iso_connect().await?;

        // S7 negotiate PDU
        self.negotiate_pdu().await?;

        Ok(())
    }

    /// Returns true if connected.
    pub fn get_connected(&self) -> bool {
        self.stream.is_some()
    }

    /// Gets the negotiated PDU length.
    pub fn get_pdu_length(&self) -> u16 {
        self.pdu_length
    }

    /// Disconnects from the PLC.
    pub async fn disconnect(&mut self) -> Result<()> {
        if let Some(mut stream) = self.stream.take() {
            stream.shutdown().await.map_err(Snap7Error::Io)?;
        }
        self.pdu_length = 0;
        Ok(())
    }

    /// Performs ISO (COTP) connection.
    async fn iso_connect(&mut self) -> Result<()> {
        let stream = self.stream.as_mut().ok_or(Snap7Error::NotConnected)?;

        // Build COTP CR with TSAPs as bytes
        let src_tsap = self.local_tsap.to_be_bytes();
        let dst_tsap = self.remote_tsap.to_be_bytes();
        let cotp_cr = CotpConnect::new_connect_request(&src_tsap, &dst_tsap, 10); // 2^10 = 1024
        let cotp_bytes = cotp_cr.to_bytes();
        
        // Build TPKT header
        let tpkt = TpktHeader::new(cotp_bytes.len() as u16);
        let mut packet = tpkt.to_bytes();
        packet.extend_from_slice(&cotp_bytes);

        stream.write_all(&packet).await.map_err(Snap7Error::Io)?;
        stream.flush().await.map_err(Snap7Error::Io)?;

        // Read COTP CC
        let mut header = [0u8; TpktHeader::SIZE];
        timeout(self.recv_timeout, stream.read_exact(&mut header))
            .await
            .map_err(|_| Snap7Error::Timeout)?
            .map_err(Snap7Error::Io)?;

        let len = BigEndian::read_u16(&header[2..4]) as usize;
        if len <= TpktHeader::SIZE {
            return Err(Snap7Error::IsoConnect("Invalid TPKT length".to_string()));
        }

        let mut data = vec![0u8; len - TpktHeader::SIZE];
        timeout(self.recv_timeout, stream.read_exact(&mut data))
            .await
            .map_err(|_| Snap7Error::Timeout)?
            .map_err(Snap7Error::Io)?;

        // Check for CC PDU type
        if data.len() < 2 || data[1] != 0xD0 {
            return Err(Snap7Error::IsoConnect("Connection rejected".to_string()));
        }

        Ok(())
    }

    /// Negotiates PDU size with PLC.
    async fn negotiate_pdu(&mut self) -> Result<()> {
        // Build negotiate request first
        let seq = self.next_pdu_ref();
        let request = operations::build_negotiate_request(seq, 960);

        // Wrap in COTP DT and TPKT
        let cotp_dt = operations::wrap_cotp_dt(&request);
        let tpkt = TpktHeader::new(cotp_dt.len() as u16);
        let mut packet = tpkt.to_bytes();
        packet.extend_from_slice(&cotp_dt);

        // Get stream and send
        {
            let stream = self.stream.as_mut().ok_or(Snap7Error::NotConnected)?;
            stream.write_all(&packet).await.map_err(Snap7Error::Io)?;
            stream.flush().await.map_err(Snap7Error::Io)?;
        }

        // Read response
        let response = self.read_pdu().await?;
        
        // Parse negotiate response
        self.pdu_length = operations::parse_negotiate_response(&response)?;

        Ok(())
    }

    /// Reads a full PDU from the stream.
    async fn read_pdu(&mut self) -> Result<Vec<u8>> {
        let stream = self.stream.as_mut().ok_or(Snap7Error::NotConnected)?;

        // Read TPKT header
        let mut header = [0u8; TpktHeader::SIZE];
        timeout(self.recv_timeout, stream.read_exact(&mut header))
            .await
            .map_err(|_| Snap7Error::Timeout)?
            .map_err(Snap7Error::Io)?;

        if header[0] != 0x03 {
            return Err(Snap7Error::IsoInvalidPdu("Invalid TPKT version".to_string()));
        }

        let len = BigEndian::read_u16(&header[2..4]) as usize;
        if len <= TpktHeader::SIZE {
            return Err(Snap7Error::IsoInvalidPdu("TPKT too short".to_string()));
        }

        // Read rest of packet
        let mut data = vec![0u8; len - TpktHeader::SIZE];
        timeout(self.recv_timeout, stream.read_exact(&mut data))
            .await
            .map_err(|_| Snap7Error::Timeout)?
            .map_err(Snap7Error::Io)?;

        // Skip COTP header (3 bytes for DT)
        if data.len() < 3 {
            return Err(Snap7Error::IsoInvalidPdu("PDU too short".to_string()));
        }

        Ok(data[3..].to_vec())
    }

    /// Sends a PDU and reads the response.
    async fn exchange_pdu(&mut self, pdu: &[u8]) -> Result<Vec<u8>> {
        // Wrap in COTP DT and TPKT
        let cotp_dt = operations::wrap_cotp_dt(pdu);
        let tpkt = TpktHeader::new(cotp_dt.len() as u16);
        let mut packet = tpkt.to_bytes();
        packet.extend_from_slice(&cotp_dt);

        // Send packet
        {
            let stream = self.stream.as_mut().ok_or(Snap7Error::NotConnected)?;
            stream.write_all(&packet).await.map_err(Snap7Error::Io)?;
            stream.flush().await.map_err(Snap7Error::Io)?;
        }

        self.read_pdu().await
    }

    /// Gets next PDU reference number.
    fn next_pdu_ref(&self) -> u16 {
        self.pdu_ref.fetch_add(1, Ordering::SeqCst)
    }

    // =========================================================================
    // Data Read Operations
    // =========================================================================

    /// Reads data from a memory area.
    pub async fn read_area(
        &mut self,
        area: Area,
        db_number: i32,
        start: i32,
        size: i32,
        word_len: WordLen,
    ) -> Result<Vec<u8>> {
        self.check_connected()?;

        let seq = self.next_pdu_ref();
        let request = operations::build_read_request(seq, area, db_number, start, size, word_len);
        let response = self.exchange_pdu(&request).await?;
        
        operations::parse_read_response(&response)
    }

    /// Reads from a data block.
    pub async fn db_read(&mut self, db_number: i32, start: i32, size: i32) -> Result<Vec<u8>> {
        self.read_area(Area::DB, db_number, start, size, WordLen::Byte)
            .await
    }

    /// Reads from markers (flags) area.
    pub async fn mb_read(&mut self, start: i32, size: i32) -> Result<Vec<u8>> {
        self.read_area(Area::MK, 0, start, size, WordLen::Byte)
            .await
    }

    /// Reads from inputs (process image input).
    pub async fn eb_read(&mut self, start: i32, size: i32) -> Result<Vec<u8>> {
        self.read_area(Area::PE, 0, start, size, WordLen::Byte)
            .await
    }

    /// Reads from outputs (process image output).
    pub async fn ab_read(&mut self, start: i32, size: i32) -> Result<Vec<u8>> {
        self.read_area(Area::PA, 0, start, size, WordLen::Byte)
            .await
    }

    // =========================================================================
    // Data Write Operations
    // =========================================================================

    /// Writes data to a memory area.
    pub async fn write_area(
        &mut self,
        area: Area,
        db_number: i32,
        start: i32,
        word_len: WordLen,
        data: &[u8],
    ) -> Result<()> {
        self.check_connected()?;

        let seq = self.next_pdu_ref();
        let request =
            operations::build_write_request(seq, area, db_number, start, word_len, data);
        let response = self.exchange_pdu(&request).await?;
        
        operations::parse_write_response(&response)
    }

    /// Writes to a data block.
    pub async fn db_write(&mut self, db_number: i32, start: i32, data: &[u8]) -> Result<()> {
        self.write_area(Area::DB, db_number, start, WordLen::Byte, data)
            .await
    }

    /// Writes to markers (flags) area.
    pub async fn mb_write(&mut self, start: i32, data: &[u8]) -> Result<()> {
        self.write_area(Area::MK, 0, start, WordLen::Byte, data)
            .await
    }

    /// Writes to outputs.
    pub async fn ab_write(&mut self, start: i32, data: &[u8]) -> Result<()> {
        self.write_area(Area::PA, 0, start, WordLen::Byte, data)
            .await
    }

    // =========================================================================
    // PLC Control
    // =========================================================================

    /// Stops the PLC.
    pub async fn plc_stop(&mut self) -> Result<()> {
        self.check_connected()?;

        let seq = self.next_pdu_ref();
        let request = operations::build_plc_stop_request(seq);
        let response = self.exchange_pdu(&request).await?;
        
        operations::parse_plc_control_response(&response)
    }

    /// Starts the PLC (cold start).
    pub async fn plc_cold_start(&mut self) -> Result<()> {
        self.check_connected()?;

        let seq = self.next_pdu_ref();
        let request = operations::build_plc_start_request(seq, false);
        let response = self.exchange_pdu(&request).await?;
        
        operations::parse_plc_control_response(&response)
    }

    /// Starts the PLC (hot start).
    pub async fn plc_hot_start(&mut self) -> Result<()> {
        self.check_connected()?;

        let seq = self.next_pdu_ref();
        let request = operations::build_plc_start_request(seq, true);
        let response = self.exchange_pdu(&request).await?;
        
        operations::parse_plc_control_response(&response)
    }

    /// Gets the CPU state.
    pub async fn get_cpu_state(&mut self) -> Result<CpuStatus> {
        self.check_connected()?;

        let seq = self.next_pdu_ref();
        let request = operations::build_szl_request(seq, 0x0424, 0x0000);
        let response = self.exchange_pdu(&request).await?;
        
        operations::parse_cpu_state_response(&response)
    }

    // =========================================================================
    // Helper Methods
    // =========================================================================

    /// Checks if connected and returns error if not.
    fn check_connected(&self) -> Result<()> {
        if self.stream.is_none() {
            Err(Snap7Error::NotConnected)
        } else {
            Ok(())
        }
    }
}

impl Drop for AsyncClient {
    fn drop(&mut self) {
        // Attempt graceful shutdown
        if let Some(stream) = self.stream.take() {
            drop(stream);
        }
    }
}
