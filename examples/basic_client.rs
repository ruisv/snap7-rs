//! Basic client example for snap7-rs.
//!
//! This example demonstrates how to connect to a Siemens S7 PLC and perform
//! basic read/write operations.

use snap7_rs::client::Client;
use snap7_rs::types::{Area, ConnectionType, CpuStatus};
use snap7_rs::util;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Create a new client
    let mut client = Client::new();

    // Set connection type (PG = Programming device, OP = Operator Panel)
    client.set_connection_type(ConnectionType::PG);

    // Connect to PLC
    // Parameters: IP address, Rack, Slot, Port
    println!("Connecting to PLC...");
    client.connect_to("192.168.0.1", 0, 2, 102)?;

    println!("Connected!");
    println!("PDU Length: {}", client.get_pdu_length());

    // Get CPU state
    let cpu_state = client.get_cpu_state()?;
    println!("CPU State: {:?}", cpu_state);

    // Read from DB1, starting at byte 0, reading 10 bytes
    println!("\nReading DB1...");
    let data = client.db_read(1, 0, 10)?;
    println!("Data: {:02X?}", data);

    // Parse data using utility functions
    if data.len() >= 8 {
        let bool_val = util::get_bool(&data, 0, 0);
        let int_val = util::get_int(&data, 2);
        let real_val = util::get_real(&data, 4);

        println!("\nParsed values:");
        println!("  Bool at 0.0: {}", bool_val);
        println!("  Int at 2: {}", int_val);
        println!("  Real at 4: {}", real_val);
    }

    // Write data to DB1
    println!("\nWriting to DB1...");
    let mut write_data = vec![0u8; 4];
    util::set_int(&mut write_data, 0, 1234);
    util::set_int(&mut write_data, 2, 5678);
    client.db_write(1, 10, &write_data)?;
    println!("Written: {:02X?}", write_data);

    // Read markers (flags)
    println!("\nReading markers...");
    let markers = client.mb_read(0, 4)?;
    println!("Markers M0-M3: {:02X?}", markers);

    // Get CPU info
    if let Ok(cpu_info) = client.get_cpu_info() {
        println!("\nCPU Info:");
        println!("  Module Type: {}", cpu_info.module_type_name);
        println!("  Serial: {}", cpu_info.serial_number);
    }

    // List blocks
    if let Ok(blocks) = client.list_blocks() {
        println!("\nBlocks in PLC:");
        println!("  OBs: {}", blocks.ob_count);
        println!("  FCs: {}", blocks.fc_count);
        println!("  FBs: {}", blocks.fb_count);
        println!("  DBs: {}", blocks.db_count);
    }

    // Disconnect
    client.disconnect()?;
    println!("\nDisconnected.");

    Ok(())
}
