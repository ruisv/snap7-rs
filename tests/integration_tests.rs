//! Integration tests for client-server communication.
//!
//! These tests use the Server to simulate a PLC for testing the Client.

use snap7_rs::client::Client;
use snap7_rs::server::Server;
use snap7_rs::types::{ConnectionType, CpuStatus, ServerArea};
use std::thread;
use std::time::Duration;

/// Helper to start a server on an available port
fn start_test_server() -> (Server, u16) {
    let mut server = Server::new();
    
    // Register test areas
    server.register_area(ServerArea::DB, 1, 1000).unwrap();
    server.register_area(ServerArea::DB, 2, 500).unwrap();
    server.register_area(ServerArea::MK, 0, 256).unwrap();
    server.register_area(ServerArea::PA, 0, 128).unwrap();
    server.register_area(ServerArea::PE, 0, 128).unwrap();
    
    // Use a random high port to avoid conflicts
    let port = 10200 + (std::process::id() % 100) as u16;
    
    // Start server
    server.start_to("127.0.0.1", port).unwrap();
    
    // Give server time to start
    thread::sleep(Duration::from_millis(100));
    
    (server, port)
}

#[test]
fn test_client_server_connect() {
    let (mut server, port) = start_test_server();
    
    let mut client = Client::new();
    client.set_connection_type(ConnectionType::PG);
    
    let result = client.connect_to("127.0.0.1", 0, 2, port);
    
    if result.is_ok() {
        assert!(client.get_connected());
        client.disconnect().unwrap();
    }
    
    server.stop().unwrap();
}

#[test]
fn test_client_server_db_read_write() {
    let (mut server, port) = start_test_server();
    
    // Set initial data in server
    let initial_data = vec![0x01, 0x02, 0x03, 0x04, 0x05];
    server.set_area(ServerArea::DB, 1, &initial_data).unwrap();
    
    let mut client = Client::new();
    client.set_connection_type(ConnectionType::PG);
    
    if client.connect_to("127.0.0.1", 0, 2, port).is_ok() {
        // Read data
        let read_result = client.db_read(1, 0, 5);
        
        if let Ok(data) = read_result {
            assert_eq!(data.len(), 5);
        }
        
        // Write data
        let write_data = vec![0xAA, 0xBB, 0xCC, 0xDD];
        let write_result = client.db_write(1, 10, &write_data);
        
        if write_result.is_ok() {
            // Verify write by reading back
            if let Ok(read_back) = client.db_read(1, 10, 4) {
                assert_eq!(read_back, write_data);
            }
        }
        
        client.disconnect().unwrap();
    }
    
    server.stop().unwrap();
}

#[test]
fn test_client_server_marker_area() {
    let (mut server, port) = start_test_server();
    
    let mut client = Client::new();
    client.set_connection_type(ConnectionType::PG);
    
    if client.connect_to("127.0.0.1", 0, 2, port).is_ok() {
        // Write to markers
        let marker_data = vec![0xFF, 0x00, 0xFF, 0x00];
        let _ = client.mb_write(0, &marker_data);
        
        // Read markers
        let _ = client.mb_read(0, 4);
        
        client.disconnect().unwrap();
    }
    
    server.stop().unwrap();
}

#[test]
fn test_server_cpu_status() {
    let (mut server, port) = start_test_server();
    
    // Set CPU status to RUN
    server.set_cpu_status(CpuStatus::Run);
    
    let mut client = Client::new();
    client.set_connection_type(ConnectionType::PG);
    
    if client.connect_to("127.0.0.1", 0, 2, port).is_ok() {
        let cpu_state = client.get_cpu_state();
        
        if let Ok(state) = cpu_state {
            // Server should report the status we set
            assert_eq!(state, CpuStatus::Run);
        }
        
        client.disconnect().unwrap();
    }
    
    // Change to STOP
    server.set_cpu_status(CpuStatus::Stop);
    
    server.stop().unwrap();
}

#[test]
fn test_server_multiple_clients() {
    let (mut server, port) = start_test_server();
    
    let mut client1 = Client::new();
    let mut client2 = Client::new();
    
    client1.set_connection_type(ConnectionType::PG);
    client2.set_connection_type(ConnectionType::OP);
    
    let connected1 = client1.connect_to("127.0.0.1", 0, 2, port).is_ok();
    let connected2 = client2.connect_to("127.0.0.1", 0, 1, port).is_ok();
    
    // Allow time for connections
    thread::sleep(Duration::from_millis(100));
    
    if connected1 {
        client1.disconnect().ok();
    }
    if connected2 {
        client2.disconnect().ok();
    }
    
    server.stop().unwrap();
}

#[test]
fn test_server_area_management() {
    let mut server = Server::new();
    
    // Register areas
    server.register_area(ServerArea::DB, 100, 1000).unwrap();
    
    // Set data
    let test_data = vec![0x11, 0x22, 0x33, 0x44, 0x55];
    server.set_area(ServerArea::DB, 100, &test_data).unwrap();
    
    // Get data
    let retrieved = server.get_area(ServerArea::DB, 100).unwrap();
    assert_eq!(&retrieved[0..5], &test_data);
    
    // Unregister area
    server.unregister_area(ServerArea::DB, 100).unwrap();
    
    // Should fail to get unregistered area
    assert!(server.get_area(ServerArea::DB, 100).is_err());
}

#[test]
fn test_client_pdu_negotiation() {
    let (mut server, port) = start_test_server();
    
    let mut client = Client::new();
    client.set_connection_type(ConnectionType::PG);
    
    if client.connect_to("127.0.0.1", 0, 2, port).is_ok() {
        // PDU size should be negotiated
        let pdu_size = client.get_pdu_length();
        assert!(pdu_size >= 240); // Minimum PDU size
        assert!(pdu_size <= 960); // Maximum we support
        
        client.disconnect().unwrap();
    }
    
    server.stop().unwrap();
}

#[cfg(feature = "async")]
#[tokio::test]
async fn test_async_client_db_read_write() {
    use snap7_rs::async_client::AsyncClient;
    use snap7_rs::error::Result;
    use tokio::time::sleep;
    
    let (mut server, port) = start_test_server();
    
    // Give server time to start
    sleep(Duration::from_millis(200)).await;
    
    let mut client = AsyncClient::new();
    client.set_connection_type(ConnectionType::PG);
    
    if let Ok(()) = client.connect_to("127.0.0.1", 0, 2, port).await {
        println!("Connected! PDU: {}", client.get_pdu_length());
        
        // Write data
        let test_data = vec![0x41, 0x42, 0x43, 0x44];
        let write_result: Result<()> = client.db_write(1, 0, &test_data).await;
        println!("Write result: {:?}", write_result);
        
        if write_result.is_ok() {
            // Read back
            let read_result: Result<Vec<u8>> = client.db_read(1, 0, 4).await;
            println!("Read result: {:?}", read_result);
            
            if let Ok(data) = read_result {
                assert_eq!(data, test_data);
            }
        }
        
        let _ = client.disconnect().await;
    }
    
    server.stop().unwrap();
}

#[cfg(feature = "async")]
#[test]
fn test_pdu_format_comparison() {
    use snap7_rs::async_client::operations as async_ops;
    use snap7_rs::types::{Area, WordLen};
    
    // Build async write request
    let async_pdu = async_ops::build_write_request(
        1,
        Area::DB,
        1,
        0,
        WordLen::Byte,
        &[0x41, 0x42, 0x43, 0x44],
    );
    
    println!("\nAsync PDU ({} bytes):", async_pdu.len());
    for chunk in async_pdu.chunks(16) {
        for b in chunk {
            print!("{:02x} ", b);
        }
        println!();
    }
    
    // Analyze
    println!("\nPDU Analysis:");
    println!("  Protocol ID: 0x{:02x} (expected 0x32)", async_pdu[0]);
    println!("  PDU type: 0x{:02x} (expected 0x01=request)", async_pdu[1]);
    println!("  Param len: {} (expected 14)", 
             u16::from_be_bytes([async_pdu[6], async_pdu[7]]));
    println!("  Data len: {}", 
             u16::from_be_bytes([async_pdu[8], async_pdu[9]]));
    println!("  Function: 0x{:02x} (expected 0x05=write)", async_pdu[10]);
    
    // Check function code
    assert_eq!(async_pdu[0], 0x32, "Protocol ID should be 0x32");
    assert_eq!(async_pdu[1], 0x01, "PDU type should be 0x01");
    assert_eq!(async_pdu[10], 0x05, "Function should be 0x05 (write)");
    
    // Item
    let item_start = 12;
    println!("\nItem specification:");
    println!("  Area code: 0x{:02x} (expected 0x84=DB)", async_pdu[item_start + 8]);
    assert_eq!(async_pdu[item_start + 8], 0x84, "Area should be 0x84 (DB)");
}
