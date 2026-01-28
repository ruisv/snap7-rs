//! S7 Server Implementation
//!
//! This module provides the Server class for simulating a Siemens S7 PLC.
//! Useful for testing purposes without a physical PLC.

mod protocol;

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use byteorder::{BigEndian, ByteOrder};

use crate::error::{Result, Snap7Error};
use crate::types::{CpuStatus, Parameter, ServerArea, ServerEvent, ServerStatus, ISO_TCP_PORT};

use protocol::{
    build_cpu_state_response, build_error_response, build_negotiate_response,
    build_plc_control_response, build_read_area_error_response, build_read_area_response,
    build_write_area_response, parse_s7_request, S7Request,
};

/// Default work interval in milliseconds.
const DEFAULT_WORK_INTERVAL: u64 = 100;

/// Maximum number of clients.
const DEFAULT_MAX_CLIENTS: usize = 32;

/// TPKT header size.
const TPKT_SIZE: usize = 4;

/// COTP header size for data.
const COTP_DATA_SIZE: usize = 3;



/// S7 Server for PLC simulation.
///
/// The Server simulates a Siemens S7 PLC, allowing multiple clients to connect
/// and perform read/write operations on registered memory areas.
///
/// # Example
///
/// ```rust,no_run
/// use snap7_rs::server::Server;
/// use snap7_rs::types::ServerArea;
///
/// let mut server = Server::new();
///
/// // Register areas
/// server.register_area(ServerArea::DB, 1, 1024)?;
/// server.register_area(ServerArea::MK, 0, 256)?;
///
/// // Start server
/// server.start(102)?;
///
/// // Server runs in background...
///
/// server.stop()?;
/// # Ok::<(), snap7_rs::error::Snap7Error>(())
/// ```
#[derive(Debug)]
pub struct Server {
    /// Server status.
    status: Arc<RwLock<ServerStatus>>,

    /// CPU status to report to clients.
    cpu_status: Arc<RwLock<CpuStatus>>,

    /// Registered memory areas.
    /// Key: (ServerArea, index)
    areas: Arc<RwLock<HashMap<(ServerArea, i32), Vec<u8>>>>,

    /// Area locks for concurrent access.
    area_locks: Arc<RwLock<HashMap<(ServerArea, i32), Mutex<()>>>>,

    /// Event queue.
    events: Arc<Mutex<Vec<ServerEvent>>>,

    /// Event mask (which events to log).
    events_mask: Arc<RwLock<u32>>,

    /// Read events mask.
    read_events_mask: Arc<RwLock<u32>>,

    /// Log enabled flag.
    log_enabled: bool,

    /// Server thread handle.
    server_thread: Option<JoinHandle<()>>,

    /// TCP listener address.
    bind_address: String,

    /// TCP port.
    tcp_port: u16,

    /// Max clients allowed.
    max_clients: usize,

    /// Work interval in milliseconds.
    work_interval: u64,

    /// Connected clients count.
    clients_count: Arc<RwLock<usize>>,

    /// Shutdown signal.
    shutdown: Arc<RwLock<bool>>,
}

impl Default for Server {
    fn default() -> Self {
        Self::new()
    }
}

impl Server {
    /// Creates a new Server instance.
    pub fn new() -> Self {
        Self {
            status: Arc::new(RwLock::new(ServerStatus::Stopped)),
            cpu_status: Arc::new(RwLock::new(CpuStatus::Run)),
            areas: Arc::new(RwLock::new(HashMap::new())),
            area_locks: Arc::new(RwLock::new(HashMap::new())),
            events: Arc::new(Mutex::new(Vec::new())),
            events_mask: Arc::new(RwLock::new(0xFFFFFFFF)),
            read_events_mask: Arc::new(RwLock::new(0)),
            log_enabled: true,
            server_thread: None,
            bind_address: "0.0.0.0".to_string(),
            tcp_port: ISO_TCP_PORT,
            max_clients: DEFAULT_MAX_CLIENTS,
            work_interval: DEFAULT_WORK_INTERVAL,
            clients_count: Arc::new(RwLock::new(0)),
            shutdown: Arc::new(RwLock::new(false)),
        }
    }

    /// Creates a new Server with logging option.
    pub fn with_log(log: bool) -> Self {
        let mut server = Self::new();
        server.log_enabled = log;
        server
    }

    /// Registers a memory area that clients can read/write.
    ///
    /// # Arguments
    ///
    /// * `area` - Type of area to register.
    /// * `index` - Area index (e.g., DB number for DB areas).
    /// * `size` - Size of the area in bytes.
    pub fn register_area(&mut self, area: ServerArea, index: i32, size: usize) -> Result<()> {
        let key = (area, index);

        {
            let areas = self.areas.read().unwrap();
            if areas.contains_key(&key) {
                return Err(Snap7Error::AreaAlreadyRegistered {
                    area: area as i32,
                    index,
                });
            }
        }

        // Create area buffer initialized to zero
        let buffer = vec![0u8; size];

        {
            let mut areas = self.areas.write().unwrap();
            areas.insert(key, buffer);
        }

        {
            let mut locks = self.area_locks.write().unwrap();
            locks.insert(key, Mutex::new(()));
        }

        Ok(())
    }

    /// Registers a memory area with initial data.
    ///
    /// # Arguments
    ///
    /// * `area` - Type of area to register.
    /// * `index` - Area index.
    /// * `data` - Initial data for the area.
    pub fn register_area_with_data(
        &mut self,
        area: ServerArea,
        index: i32,
        data: Vec<u8>,
    ) -> Result<()> {
        let key = (area, index);

        {
            let areas = self.areas.read().unwrap();
            if areas.contains_key(&key) {
                return Err(Snap7Error::AreaAlreadyRegistered {
                    area: area as i32,
                    index,
                });
            }
        }

        {
            let mut areas = self.areas.write().unwrap();
            areas.insert(key, data);
        }

        {
            let mut locks = self.area_locks.write().unwrap();
            locks.insert(key, Mutex::new(()));
        }

        Ok(())
    }

    /// Unregisters a memory area.
    ///
    /// # Arguments
    ///
    /// * `area` - Type of area to unregister.
    /// * `index` - Area index.
    pub fn unregister_area(&mut self, area: ServerArea, index: i32) -> Result<()> {
        let key = (area, index);

        {
            let mut areas = self.areas.write().unwrap();
            if areas.remove(&key).is_none() {
                return Err(Snap7Error::AreaNotRegistered {
                    area: area as i32,
                    index,
                });
            }
        }

        {
            let mut locks = self.area_locks.write().unwrap();
            locks.remove(&key);
        }

        Ok(())
    }

    /// Gets a copy of the data in a registered area.
    ///
    /// # Arguments
    ///
    /// * `area` - Type of area.
    /// * `index` - Area index.
    pub fn get_area(&self, area: ServerArea, index: i32) -> Result<Vec<u8>> {
        let key = (area, index);

        let areas = self.areas.read().unwrap();
        match areas.get(&key) {
            Some(data) => Ok(data.clone()),
            None => Err(Snap7Error::AreaNotRegistered {
                area: area as i32,
                index,
            }),
        }
    }

    /// Sets data in a registered area.
    ///
    /// # Arguments
    ///
    /// * `area` - Type of area.
    /// * `index` - Area index.
    /// * `data` - Data to set.
    pub fn set_area(&self, area: ServerArea, index: i32, data: &[u8]) -> Result<()> {
        let key = (area, index);

        let mut areas = self.areas.write().unwrap();
        match areas.get_mut(&key) {
            Some(area_data) => {
                let copy_len = std::cmp::min(data.len(), area_data.len());
                area_data[..copy_len].copy_from_slice(&data[..copy_len]);
                Ok(())
            }
            None => Err(Snap7Error::AreaNotRegistered {
                area: area as i32,
                index,
            }),
        }
    }

    /// Locks an area for exclusive access.
    /// 
    /// Note: This is a simplified implementation. The lock is acquired but
    /// cannot be held across function calls. For proper locking, consider
    /// using interior mutability patterns.
    pub fn lock_area(&self, area: ServerArea, index: i32) -> Result<()> {
        let key = (area, index);

        let locks = self.area_locks.read().unwrap();
        match locks.get(&key) {
            Some(lock) => {
                // Acquire and immediately release the lock to verify it exists
                // Real implementation would need to store the guard
                let _guard = lock.lock().unwrap();
                Ok(())
            }
            None => Err(Snap7Error::AreaNotRegistered {
                area: area as i32,
                index,
            }),
        }
    }

    /// Unlocks a previously locked area.
    pub fn unlock_area(&self, _area: ServerArea, _index: i32) -> Result<()> {
        // Mutex is automatically released when guard goes out of scope
        Ok(())
    }

    /// Starts the server on the specified port.
    ///
    /// # Arguments
    ///
    /// * `tcp_port` - Port to listen on (default 102).
    pub fn start(&mut self, tcp_port: u16) -> Result<()> {
        self.start_to("0.0.0.0", tcp_port)
    }

    /// Starts the server on a specific address and port.
    ///
    /// # Arguments
    ///
    /// * `address` - Address to bind to.
    /// * `tcp_port` - Port to listen on.
    pub fn start_to(&mut self, address: &str, tcp_port: u16) -> Result<()> {
        {
            let status = self.status.read().unwrap();
            if *status == ServerStatus::Running {
                return Err(Snap7Error::ServerAlreadyRunning);
            }
        }

        self.bind_address = address.to_string();
        self.tcp_port = tcp_port;

        *self.shutdown.write().unwrap() = false;
        *self.status.write().unwrap() = ServerStatus::Running;

        // Clone Arc references for the server thread
        let status = Arc::clone(&self.status);
        let areas = Arc::clone(&self.areas);
        let shutdown = Arc::clone(&self.shutdown);
        let clients_count = Arc::clone(&self.clients_count);
        let cpu_status = Arc::clone(&self.cpu_status);
        let bind_addr = format!("{}:{}", self.bind_address, self.tcp_port);

        self.server_thread = Some(thread::spawn(move || {
            if let Err(e) = Self::server_loop(
                bind_addr,
                status,
                areas,
                shutdown,
                clients_count,
                cpu_status,
            ) {
                log::error!("Server error: {}", e);
            }
        }));

        Ok(())
    }

    /// Server main loop.
    fn server_loop(
        bind_address: String,
        status: Arc<RwLock<ServerStatus>>,
        areas: Arc<RwLock<HashMap<(ServerArea, i32), Vec<u8>>>>,
        shutdown: Arc<RwLock<bool>>,
        clients_count: Arc<RwLock<usize>>,
        cpu_status: Arc<RwLock<CpuStatus>>,
    ) -> Result<()> {
        let listener = TcpListener::bind(&bind_address)
            .map_err(|e| Snap7Error::IsoConnect(e.to_string()))?;

        listener
            .set_nonblocking(true)
            .map_err(|e| Snap7Error::Io(e))?;

        log::info!("Server listening on {}", bind_address);

        while !*shutdown.read().unwrap() {
            match listener.accept() {
                Ok((stream, addr)) => {
                    log::info!("Client connected: {}", addr);

                    let mut count = clients_count.write().unwrap();
                    *count += 1;

                    // Handle client in separate thread
                    let client_shutdown = Arc::clone(&shutdown);
                    let client_count = Arc::clone(&clients_count);
                    let client_areas = Arc::clone(&areas);
                    let client_cpu_status = Arc::clone(&cpu_status);

                    thread::spawn(move || {
                        if let Err(e) = Self::handle_client(
                            stream,
                            addr,
                            client_shutdown,
                            client_areas,
                            client_cpu_status,
                        ) {
                            log::error!("Client error: {}", e);
                        }

                        let mut count = client_count.write().unwrap();
                        *count = count.saturating_sub(1);
                    });
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    // No connection pending, sleep a bit
                    thread::sleep(Duration::from_millis(10));
                }
                Err(e) => {
                    log::error!("Accept error: {}", e);
                }
            }
        }

        *status.write().unwrap() = ServerStatus::Stopped;

        Ok(())
    }

    /// Handles a single client connection.
    fn handle_client(
        mut stream: TcpStream,
        addr: SocketAddr,
        shutdown: Arc<RwLock<bool>>,
        areas: Arc<RwLock<HashMap<(ServerArea, i32), Vec<u8>>>>,
        cpu_status: Arc<RwLock<CpuStatus>>,
    ) -> Result<()> {
        // Set stream to blocking with timeout
        stream.set_read_timeout(Some(Duration::from_millis(100))).ok();
        stream.set_write_timeout(Some(Duration::from_secs(5))).ok();

        let mut sequence: u16 = 0;
        let mut pdu_size: u16 = 480;

        log::debug!("Handling client: {}", addr);

        // First, handle ISO connection (COTP)
        if !Self::handle_iso_connection(&mut stream)? {
            return Ok(());
        }

        while !*shutdown.read().unwrap() {
            // Read TPKT header
            let mut tpkt = [0u8; 4];
            match stream.read_exact(&mut tpkt) {
                Ok(_) => {}
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    continue;
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::TimedOut => {
                    continue;
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                    log::debug!("Client {} disconnected", addr);
                    break;
                }
                Err(e) => {
                    log::error!("Read error from {}: {}", addr, e);
                    break;
                }
            }

            // Validate TPKT
            if tpkt[0] != 0x03 {
                log::warn!("Invalid TPKT version from {}", addr);
                continue;
            }

            let packet_len = BigEndian::read_u16(&tpkt[2..4]) as usize;
            if packet_len < TPKT_SIZE + COTP_DATA_SIZE {
                continue;
            }

            // Read rest of packet
            let mut packet = vec![0u8; packet_len - TPKT_SIZE];
            if stream.read_exact(&mut packet).is_err() {
                continue;
            }

            // Skip COTP header (3 bytes for DT)
            if packet.len() < COTP_DATA_SIZE || packet[0] != 0x02 {
                continue;
            }

            let s7_data = &packet[COTP_DATA_SIZE..];
            
            // Parse sequence number from request
            if s7_data.len() >= 6 {
                sequence = BigEndian::read_u16(&s7_data[4..6]);
            }

            // Parse and handle S7 request
            if let Some(request) = parse_s7_request(s7_data) {
                let response = Self::process_request(
                    request,
                    sequence,
                    &mut pdu_size,
                    &areas,
                    &cpu_status,
                );

                // Send response wrapped in TPKT + COTP
                if let Some(s7_response) = response {
                    let _ = Self::send_response(&mut stream, &s7_response);
                }
            }
        }

        Ok(())
    }

    /// Handles the initial ISO (COTP) connection request.
    fn handle_iso_connection(stream: &mut TcpStream) -> Result<bool> {
        // Read TPKT + COTP CR
        let mut header = [0u8; 4];
        if stream.read_exact(&mut header).is_err() {
            return Ok(false);
        }

        if header[0] != 0x03 {
            return Ok(false);
        }

        let packet_len = BigEndian::read_u16(&header[2..4]) as usize;
        let mut packet = vec![0u8; packet_len - 4];
        if stream.read_exact(&mut packet).is_err() {
            return Ok(false);
        }

        // Check for COTP CR (0xE0)
        if packet.len() < 2 || packet[1] != 0xE0 {
            return Ok(false);
        }

        // Build COTP CC (Connection Confirm) with TPKT header
        let cc_data = Self::build_cotp_cc();
        let total_len = TPKT_SIZE + cc_data.len();
        let mut response = Vec::with_capacity(total_len);
        
        // TPKT header
        response.push(0x03); // Version
        response.push(0x00); // Reserved
        response.push((total_len >> 8) as u8);
        response.push((total_len & 0xFF) as u8);
        
        // COTP CC data (no DT wrapper)
        response.extend_from_slice(&cc_data);
        
        // Send directly
        if stream.write_all(&response).is_err() {
            return Ok(false);
        }
        if stream.flush().is_err() {
            return Ok(false);
        }

        Ok(true)
    }

    /// Builds a COTP Connection Confirm packet.
    fn build_cotp_cc() -> Vec<u8> {
        vec![
            0x11, // Length (17 bytes)
            0xD0, // COTP CC PDU type
            0x00, 0x01, // Dest reference
            0x00, 0x01, // Source reference
            0x00, // Class option
            0xC0, // Parameter: TPDU size
            0x01, // Parameter length
            0x0A, // TPDU size = 1024
            0xC1, // Parameter: calling TSAP
            0x02, // Length
            0x01, 0x00, // TSAP
            0xC2, // Parameter: called TSAP
            0x02, // Length
            0x01, 0x02, // TSAP
        ]
    }

    /// Processes an S7 request and returns a response.
    fn process_request(
        request: S7Request,
        sequence: u16,
        pdu_size: &mut u16,
        areas: &Arc<RwLock<HashMap<(ServerArea, i32), Vec<u8>>>>,
        cpu_status: &Arc<RwLock<CpuStatus>>,
    ) -> Option<Vec<u8>> {
        match request {
            S7Request::Negotiate {
                max_jobs_calling,
                max_jobs_called,
                pdu_length,
            } => {
                *pdu_size = pdu_length.min(960);
                Some(build_negotiate_response(
                    sequence,
                    max_jobs_calling.min(8),
                    max_jobs_called.min(8),
                    *pdu_size,
                ))
            }
            S7Request::ReadArea {
                area,
                db_number,
                start,
                length,
                ..
            } => Self::handle_read_area(sequence, area, db_number, start, length, areas),
            S7Request::WriteArea {
                area,
                db_number,
                start,
                data,
                ..
            } => Self::handle_write_area(sequence, area, db_number, start, &data, areas),
            S7Request::GetCpuState => {
                let status = *cpu_status.read().unwrap();
                Some(build_cpu_state_response(sequence, status))
            }
            S7Request::PlcControl { .. } => Some(build_plc_control_response(sequence)),
            S7Request::PlcStop => Some(build_plc_control_response(sequence)),
            S7Request::Unknown { function } => {
                Some(build_error_response(sequence, function, 0x8104))
            }
        }
    }

    /// Handles a read area request.
    fn handle_read_area(
        sequence: u16,
        area_code: u8,
        db_number: u16,
        start: u32,
        length: u16,
        areas: &Arc<RwLock<HashMap<(ServerArea, i32), Vec<u8>>>>,
    ) -> Option<Vec<u8>> {
        // Convert area code
        let server_area = match area_code {
            0x81 => ServerArea::PE,
            0x82 => ServerArea::PA,
            0x83 => ServerArea::MK,
            0x84 => ServerArea::DB,
            0x1C => ServerArea::CT,
            0x1D => ServerArea::TM,
            _ => return Some(build_read_area_error_response(sequence, 0x05)),
        };

        let areas_guard = areas.read().unwrap();
        let key = (server_area, db_number as i32);

        match areas_guard.get(&key) {
            Some(area_data) => {
                let start_idx = start as usize;
                let end_idx = start_idx + length as usize;

                if end_idx <= area_data.len() {
                    Some(build_read_area_response(sequence, &area_data[start_idx..end_idx]))
                } else {
                    // Area exists but requested range is out of bounds
                    Some(build_read_area_error_response(sequence, 0x05))
                }
            }
            None => {
                // Area not registered
                Some(build_read_area_error_response(sequence, 0x0A))
            }
        }
    }

    /// Handles a write area request.
    fn handle_write_area(
        sequence: u16,
        area_code: u8,
        db_number: u16,
        start: u32,
        data: &[u8],
        areas: &Arc<RwLock<HashMap<(ServerArea, i32), Vec<u8>>>>,
    ) -> Option<Vec<u8>> {
        let server_area = match area_code {
            0x81 => ServerArea::PE,
            0x82 => ServerArea::PA,
            0x83 => ServerArea::MK,
            0x84 => ServerArea::DB,
            0x1C => ServerArea::CT,
            0x1D => ServerArea::TM,
            _ => return Some(build_write_area_response(sequence, false)),
        };

        let mut areas_guard = areas.write().unwrap();
        let key = (server_area, db_number as i32);

        match areas_guard.get_mut(&key) {
            Some(area_data) => {
                let start_idx = start as usize;
                let end_idx = start_idx + data.len();

                if end_idx <= area_data.len() {
                    area_data[start_idx..end_idx].copy_from_slice(data);
                    Some(build_write_area_response(sequence, true))
                } else {
                    Some(build_write_area_response(sequence, false))
                }
            }
            None => Some(build_write_area_response(sequence, false)),
        }
    }

    /// Sends a response wrapped in TPKT + COTP.
    fn send_response(stream: &mut TcpStream, s7_data: &[u8]) -> Result<()> {
        let total_len = TPKT_SIZE + COTP_DATA_SIZE + s7_data.len();
        let mut packet = Vec::with_capacity(total_len);

        // TPKT header
        packet.push(0x03); // Version
        packet.push(0x00); // Reserved
        packet.push((total_len >> 8) as u8);
        packet.push((total_len & 0xFF) as u8);

        // COTP DT header
        packet.push(0x02); // Length
        packet.push(0xF0); // DT PDU type
        packet.push(0x80); // Last data unit

        // S7 data
        packet.extend_from_slice(s7_data);

        stream.write_all(&packet).map_err(Snap7Error::Io)?;
        stream.flush().map_err(Snap7Error::Io)?;

        Ok(())
    }

    /// Stops the server.
    pub fn stop(&mut self) -> Result<()> {
        {
            let status = self.status.read().unwrap();
            if *status != ServerStatus::Running {
                return Err(Snap7Error::ServerNotRunning);
            }
        }

        *self.shutdown.write().unwrap() = true;

        if let Some(thread) = self.server_thread.take() {
            let _ = thread.join();
        }

        *self.status.write().unwrap() = ServerStatus::Stopped;

        Ok(())
    }

    /// Gets the current server status.
    pub fn get_status(&self) -> ServerStatus {
        *self.status.read().unwrap()
    }

    /// Gets the CPU status being reported to clients.
    pub fn get_cpu_status(&self) -> CpuStatus {
        *self.cpu_status.read().unwrap()
    }

    /// Sets the CPU status to report to clients.
    pub fn set_cpu_status(&self, status: CpuStatus) {
        *self.cpu_status.write().unwrap() = status;
    }

    /// Gets the number of connected clients.
    pub fn get_clients_count(&self) -> usize {
        *self.clients_count.read().unwrap()
    }

    /// Picks an event from the event queue.
    pub fn pick_event(&self) -> Option<ServerEvent> {
        let mut events = self.events.lock().unwrap();
        if events.is_empty() {
            None
        } else {
            Some(events.remove(0))
        }
    }

    /// Gets all pending events and clears the queue.
    pub fn get_all_events(&self) -> Vec<ServerEvent> {
        let mut events = self.events.lock().unwrap();
        std::mem::take(&mut *events)
    }

    /// Gets the number of pending events.
    pub fn events_count(&self) -> usize {
        self.events.lock().unwrap().len()
    }

    /// Clears all events from the queue.
    pub fn clear_events(&self) {
        let mut events = self.events.lock().unwrap();
        events.clear();
    }

    /// Logs an event internally (if mask allows).
    fn log_event(&self, code: u32, sender: i32, ret_code: u16, params: [u16; 4]) {
        let mask = *self.events_mask.read().unwrap();
        if code & mask != 0 {
            let evt = ServerEvent {
                evt_time: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0),
                evt_sender: sender,
                evt_code: code,
                evt_ret_code: ret_code,
                evt_param1: params[0],
                evt_param2: params[1],
                evt_param3: params[2],
                evt_param4: params[3],
            };

            if self.log_enabled {
                log::debug!("Server event: {}", evt.event_text());
            }

            self.events.lock().unwrap().push(evt);
        }
    }

    /// Sets the event mask.
    pub fn set_events_mask(&self, mask: u32) {
        *self.events_mask.write().unwrap() = mask;
    }

    /// Gets the current event mask.
    pub fn get_events_mask(&self) -> u32 {
        *self.events_mask.read().unwrap()
    }

    /// Sets the read events mask.
    pub fn set_read_events_mask(&self, mask: u32) {
        *self.read_events_mask.write().unwrap() = mask;
    }

    /// Gets the read events mask.
    pub fn get_read_events_mask(&self) -> u32 {
        *self.read_events_mask.read().unwrap()
    }

    /// Sets a server parameter.
    pub fn set_param(&mut self, parameter: Parameter, value: i32) -> Result<()> {
        match parameter {
            Parameter::WorkInterval => {
                self.work_interval = value as u64;
                Ok(())
            }
            Parameter::MaxClients => {
                self.max_clients = value as usize;
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// Gets a server parameter.
    pub fn get_param(&self, parameter: Parameter) -> Result<i32> {
        match parameter {
            Parameter::WorkInterval => Ok(self.work_interval as i32),
            Parameter::MaxClients => Ok(self.max_clients as i32),
            Parameter::LocalPort => Ok(self.tcp_port as i32),
            _ => Ok(0),
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_server_creation() {
        let server = Server::new();
        assert_eq!(server.get_status(), ServerStatus::Stopped);
    }

    #[test]
    fn test_register_area() {
        let mut server = Server::new();
        assert!(server
            .register_area(ServerArea::DB, 1, 1024)
            .is_ok());

        // Should fail for duplicate
        assert!(server.register_area(ServerArea::DB, 1, 1024).is_err());
    }

    #[test]
    fn test_area_read_write() {
        let mut server = Server::new();
        server.register_area(ServerArea::DB, 1, 100).unwrap();

        let write_data = vec![1u8, 2, 3, 4, 5];
        server.set_area(ServerArea::DB, 1, &write_data).unwrap();

        let read_data = server.get_area(ServerArea::DB, 1).unwrap();
        assert_eq!(&read_data[..5], &write_data[..]);
    }

    #[test]
    fn test_unregister_area() {
        let mut server = Server::new();
        server.register_area(ServerArea::MK, 0, 256).unwrap();
        assert!(server.unregister_area(ServerArea::MK, 0).is_ok());
        assert!(server.get_area(ServerArea::MK, 0).is_err());
    }
}
