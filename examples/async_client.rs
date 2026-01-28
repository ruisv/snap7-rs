//! Async client example for snap7-rs.
//!
//! This example demonstrates how to use the async client to communicate
//! with multiple PLCs concurrently.

use snap7_rs::async_client::AsyncClient;
use snap7_rs::types::ConnectionType;
use std::time::Duration;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Create async client
    let mut client = AsyncClient::new();

    // Configure connection
    client.set_connection_type(ConnectionType::PG);
    client.set_connect_timeout(Duration::from_secs(5));
    client.set_recv_timeout(Duration::from_secs(3));

    // Connect to PLC
    println!("Connecting to PLC...");
    client.connect("192.168.0.1", 0, 2).await?;

    println!("Connected! PDU Length: {}", client.get_pdu_length());

    // Read from DB1
    println!("\nReading DB1...");
    let data = client.db_read(1, 0, 10).await?;
    println!("Data: {:02X?}", data);

    // Write to DB1
    println!("\nWriting to DB1...");
    let write_data = vec![0xAA, 0xBB, 0xCC, 0xDD];
    client.db_write(1, 10, &write_data).await?;
    println!("Written: {:02X?}", write_data);

    // Read markers
    println!("\nReading markers...");
    let markers = client.mb_read(0, 4).await?;
    println!("Markers: {:02X?}", markers);

    // Get CPU state
    match client.get_cpu_state().await {
        Ok(state) => println!("\nCPU State: {:?}", state),
        Err(e) => println!("\nFailed to get CPU state: {}", e),
    }

    // Disconnect
    client.disconnect().await?;
    println!("\nDisconnected.");

    Ok(())
}

/// Example of communicating with multiple PLCs concurrently.
#[allow(dead_code)]
async fn multi_plc_example() -> Result<(), Box<dyn std::error::Error>> {
    use tokio::task;

    let addresses = vec!["192.168.0.1", "192.168.0.2", "192.168.0.3"];

    let handles: Vec<_> = addresses
        .into_iter()
        .map(|addr| {
            task::spawn(async move {
                let mut client = AsyncClient::new();
                if client.connect(addr, 0, 2).await.is_ok() {
                    if let Ok(data) = client.db_read(1, 0, 10).await {
                        println!("{}: {:02X?}", addr, data);
                    }
                    client.disconnect().await.ok();
                }
            })
        })
        .collect();

    for handle in handles {
        handle.await?;
    }

    Ok(())
}
