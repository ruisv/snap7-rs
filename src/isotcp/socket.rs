//! ISO/TCP Socket Implementation
//!
//! This module provides the socket handling for ISO/TCP communication.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;

use crate::error::{Result, Snap7Error};

use super::packet::{CotpConnect, IsoControlPdu, IsoDataPdu, TpktHeader};
use super::{pdu_type, ISO_PAYLOAD_SIZE, MAX_ISO_FRAGMENTS};

/// Default connection timeout in seconds.
const DEFAULT_CONNECT_TIMEOUT: u64 = 5;

/// Default read/write timeout in seconds.
const DEFAULT_IO_TIMEOUT: u64 = 3;

/// ISO/TCP Socket for S7 communication.
///
/// This struct manages the TCP connection and provides methods for sending
/// and receiving ISO-formatted PDUs.
#[derive(Debug)]
pub struct IsoTcpSocket {
    /// Underlying TCP stream.
    stream: Option<TcpStream>,

    /// Source TSAP.
    pub src_tsap: u16,

    /// Destination TSAP.
    pub dst_tsap: u16,

    /// Source reference.
    pub src_ref: u16,

    /// Destination reference.
    pub dst_ref: u16,

    /// Negotiated ISO PDU size.
    pub iso_pdu_size: usize,

    /// Last ISO error code.
    pub last_iso_error: i32,

    /// Connection timeout in milliseconds.
    pub connect_timeout: u64,

    /// Read timeout in milliseconds.
    pub recv_timeout: u64,

    /// Write timeout in milliseconds.
    pub send_timeout: u64,

    /// Remote address.
    remote_addr: Option<SocketAddr>,
}

impl Default for IsoTcpSocket {
    fn default() -> Self {
        Self::new()
    }
}

impl IsoTcpSocket {
    /// Creates a new ISO/TCP socket.
    pub fn new() -> Self {
        Self {
            stream: None,
            src_tsap: 0x0100,
            dst_tsap: 0x0102,
            src_ref: 0,
            dst_ref: 0,
            iso_pdu_size: 1024,
            last_iso_error: 0,
            connect_timeout: DEFAULT_CONNECT_TIMEOUT * 1000,
            recv_timeout: DEFAULT_IO_TIMEOUT * 1000,
            send_timeout: DEFAULT_IO_TIMEOUT * 1000,
            remote_addr: None,
        }
    }

    /// Sets the TSAP values for connection.
    ///
    /// # Arguments
    ///
    /// * `src_tsap` - Source TSAP value.
    /// * `dst_tsap` - Destination TSAP value.
    pub fn set_tsap(&mut self, src_tsap: u16, dst_tsap: u16) {
        self.src_tsap = src_tsap;
        self.dst_tsap = dst_tsap;
    }

    /// Configures TSAP based on rack and slot for S7 connection.
    ///
    /// # Arguments
    ///
    /// * `rack` - Rack number.
    /// * `slot` - Slot number.
    pub fn set_connection_params(&mut self, rack: u8, slot: u8) {
        // Standard S7 TSAP format
        self.src_tsap = 0x0100; // Client
        self.dst_tsap = 0x0100 | ((rack as u16) << 8) | (slot as u16);
    }

    /// Sets connection timeout.
    ///
    /// # Arguments
    ///
    /// * `timeout_ms` - Timeout in milliseconds.
    pub fn set_connect_timeout(&mut self, timeout_ms: u64) {
        self.connect_timeout = timeout_ms;
    }

    /// Sets read/write timeouts.
    ///
    /// # Arguments
    ///
    /// * `recv_ms` - Receive timeout in milliseconds.
    /// * `send_ms` - Send timeout in milliseconds.
    pub fn set_io_timeout(&mut self, recv_ms: u64, send_ms: u64) {
        self.recv_timeout = recv_ms;
        self.send_timeout = send_ms;

        // Apply to existing connection if any
        if let Some(ref stream) = self.stream {
            let _ = stream.set_read_timeout(Some(Duration::from_millis(recv_ms)));
            let _ = stream.set_write_timeout(Some(Duration::from_millis(send_ms)));
        }
    }

    /// Establishes TCP connection to the given address.
    ///
    /// # Arguments
    ///
    /// * `addr` - Target address (IP:port or hostname:port).
    pub fn tcp_connect<A: ToSocketAddrs>(&mut self, addr: A) -> Result<()> {
        let addrs: Vec<SocketAddr> = addr.to_socket_addrs()?.collect();

        if addrs.is_empty() {
            return Err(Snap7Error::ConnectionRefused(
                "No addresses resolved".to_string(),
            ));
        }

        let timeout = Duration::from_millis(self.connect_timeout);
        let mut last_error = None;

        for socket_addr in addrs {
            match TcpStream::connect_timeout(&socket_addr, timeout) {
                Ok(stream) => {
                    // Configure socket
                    stream.set_nodelay(true)?;
                    stream.set_read_timeout(Some(Duration::from_millis(self.recv_timeout)))?;
                    stream.set_write_timeout(Some(Duration::from_millis(self.send_timeout)))?;

                    self.stream = Some(stream);
                    self.remote_addr = Some(socket_addr);
                    return Ok(());
                }
                Err(e) => {
                    last_error = Some(e);
                }
            }
        }

        Err(Snap7Error::ConnectionRefused(format!(
            "Failed to connect: {}",
            last_error.unwrap()
        )))
    }

    /// Disconnects the TCP connection.
    pub fn tcp_disconnect(&mut self) -> Result<()> {
        if let Some(stream) = self.stream.take() {
            drop(stream);
        }
        self.remote_addr = None;
        Ok(())
    }

    /// Check if connected.
    pub fn is_connected(&self) -> bool {
        self.stream.is_some()
    }

    /// Performs ISO connection (COTP CR/CC exchange).
    pub fn iso_connect(&mut self) -> Result<()> {
        if self.stream.is_none() {
            return Err(Snap7Error::NotConnected);
        }

        // Build source and destination TSAP bytes
        let src_tsap_bytes = self.src_tsap.to_be_bytes().to_vec();
        let dst_tsap_bytes = self.dst_tsap.to_be_bytes().to_vec();

        // Build connection request
        // PDU size exponent: 10 = 1024 bytes
        let cotp_cr = CotpConnect::new_connect_request(&src_tsap_bytes, &dst_tsap_bytes, 10);
        let control_pdu = IsoControlPdu::new(cotp_cr);

        // Send connection request
        self.send_raw(&control_pdu.to_bytes())?;

        // Receive connection confirm
        let response = self.recv_raw()?;

        // Parse response
        let cc_pdu = IsoControlPdu::from_bytes(&response)?;

        // Validate response
        if !cc_pdu.cotp.is_connect_confirm() {
            return Err(Snap7Error::IsoConnect(format!(
                "Expected CC PDU, got PDU type 0x{:02X}",
                cc_pdu.cotp.pdu_type
            )));
        }

        // Store negotiated PDU size
        self.iso_pdu_size = cc_pdu.cotp.negotiated_pdu_size();
        self.dst_ref = cc_pdu.cotp.src_ref;
        self.src_ref = cc_pdu.cotp.dst_ref;

        Ok(())
    }

    /// Disconnects ISO layer (optionally sends DR PDU).
    ///
    /// # Arguments
    ///
    /// * `only_tcp` - If true, only disconnect TCP without sending DR.
    pub fn iso_disconnect(&mut self, only_tcp: bool) -> Result<()> {
        if !only_tcp && self.stream.is_some() {
            // Send disconnect request
            let mut cotp_dr = CotpConnect::default();
            cotp_dr.pdu_type = pdu_type::DR;
            cotp_dr.dst_ref = self.dst_ref;
            cotp_dr.src_ref = self.src_ref;
            cotp_dr.class_option = 0x80; // Normal disconnect

            let control_pdu = IsoControlPdu::new(cotp_dr);
            let _ = self.send_raw(&control_pdu.to_bytes());

            // We don't wait for DC - just proceed to close
        }

        self.tcp_disconnect()
    }

    /// Sends data through the ISO layer.
    ///
    /// # Arguments
    ///
    /// * `data` - Data to send (S7 payload).
    pub fn iso_send_buffer(&mut self, data: &[u8]) -> Result<()> {
        if self.stream.is_none() {
            return Err(Snap7Error::NotConnected);
        }

        if data.len() > ISO_PAYLOAD_SIZE {
            return Err(Snap7Error::IsoPduOverflow(data.len()));
        }

        let pdu = IsoDataPdu::new(data.to_vec());
        self.send_raw(&pdu.to_bytes())
    }

    /// Receives data from the ISO layer.
    ///
    /// # Returns
    ///
    /// The S7 payload data.
    pub fn iso_recv_buffer(&mut self) -> Result<Vec<u8>> {
        if self.stream.is_none() {
            return Err(Snap7Error::NotConnected);
        }

        let mut full_payload = Vec::new();
        let mut fragment_count = 0;

        loop {
            // Receive one PDU
            let data = self.recv_raw()?;
            let pdu = IsoDataPdu::from_bytes(&data)?;

            // Append payload
            full_payload.extend_from_slice(&pdu.payload);

            // Check for end of transmission
            if pdu.is_eot() {
                break;
            }

            fragment_count += 1;
            if fragment_count >= MAX_ISO_FRAGMENTS {
                return Err(Snap7Error::IsoTooManyFragments(MAX_ISO_FRAGMENTS));
            }
        }

        Ok(full_payload)
    }

    /// Performs send-receive exchange.
    ///
    /// # Arguments
    ///
    /// * `data` - Data to send.
    ///
    /// # Returns
    ///
    /// Response data.
    pub fn iso_exchange_buffer(&mut self, data: &[u8]) -> Result<Vec<u8>> {
        self.iso_send_buffer(data)?;
        self.iso_recv_buffer()
    }

    /// Sends raw bytes to the socket.
    fn send_raw(&mut self, data: &[u8]) -> Result<()> {
        let stream = self
            .stream
            .as_mut()
            .ok_or(Snap7Error::NotConnected)?;

        stream.write_all(data).map_err(|e| {
            Snap7Error::IsoSendPacket(e.to_string())
        })?;

        stream.flush().map_err(|e| {
            Snap7Error::IsoSendPacket(e.to_string())
        })?;

        Ok(())
    }

    /// Receives raw bytes from the socket.
    ///
    /// First reads the TPKT header to determine packet size,
    /// then reads the remaining bytes.
    fn recv_raw(&mut self) -> Result<Vec<u8>> {
        let stream = self
            .stream
            .as_mut()
            .ok_or(Snap7Error::NotConnected)?;

        // Read TPKT header first
        let mut header_buf = [0u8; TpktHeader::SIZE];
        stream.read_exact(&mut header_buf).map_err(|e| {
            Snap7Error::IsoRecvPacket(e.to_string())
        })?;

        let tpkt = TpktHeader::from_bytes(&header_buf)?;

        // Read remaining data
        let remaining = tpkt.payload_length();
        let mut data = vec![0u8; TpktHeader::SIZE + remaining];
        data[..TpktHeader::SIZE].copy_from_slice(&header_buf);

        stream
            .read_exact(&mut data[TpktHeader::SIZE..])
            .map_err(|e| Snap7Error::IsoRecvPacket(e.to_string()))?;

        Ok(data)
    }

    /// Sends a complete ISO data PDU.
    pub fn iso_send_pdu(&mut self, pdu: &IsoDataPdu) -> Result<()> {
        self.send_raw(&pdu.to_bytes())
    }

    /// Receives a complete ISO data PDU.
    pub fn iso_recv_pdu(&mut self) -> Result<IsoDataPdu> {
        let data = self.recv_raw()?;
        IsoDataPdu::from_bytes(&data)
    }

    /// Gets the remote address if connected.
    pub fn remote_addr(&self) -> Option<SocketAddr> {
        self.remote_addr
    }

    /// Clears the last ISO error.
    pub fn clear_iso_error(&mut self) {
        self.last_iso_error = 0;
    }
}

impl Drop for IsoTcpSocket {
    fn drop(&mut self) {
        let _ = self.tcp_disconnect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_socket_creation() {
        let socket = IsoTcpSocket::new();
        assert!(!socket.is_connected());
        assert_eq!(socket.iso_pdu_size, 1024);
    }

    #[test]
    fn test_tsap_configuration() {
        let mut socket = IsoTcpSocket::new();
        socket.set_connection_params(0, 2);
        assert_eq!(socket.dst_tsap, 0x0102);
    }

    #[test]
    fn test_timeout_configuration() {
        let mut socket = IsoTcpSocket::new();
        socket.set_connect_timeout(10000);
        assert_eq!(socket.connect_timeout, 10000);
    }
}
