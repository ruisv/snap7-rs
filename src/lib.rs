//! # snap7-rs
//!
//! Pure Rust implementation of Snap7 library for Ethernet communication
//! with Siemens S7 PLCs.
//!
//! This library provides a complete implementation of the S7 communication protocol,
//! including client and server functionality for interacting with S7-300, S7-400,
//! S7-1200, and S7-1500 PLCs.
//!
//! ## Features
//!
//! - **Client**: Connect to S7 PLCs and perform read/write operations
//! - **Server**: Simulate an S7 PLC for testing purposes
//! - **Type Safety**: Strong typing for S7 data types
//! - **Async Support**: Optional async I/O with tokio
//!
//! ## Example
//!
//! ```rust,no_run
//! use snap7_rs::client::Client;
//! use snap7_rs::types::Area;
//!
//! fn main() -> Result<(), snap7_rs::error::Snap7Error> {
//!     let mut client = Client::new();
//!     client.connect("192.168.0.1", 0, 2)?;
//!     
//!     // Read 10 bytes from DB1 starting at offset 0
//!     let data = client.db_read(1, 0, 10)?;
//!     println!("Data: {:?}", data);
//!     
//!     client.disconnect()?;
//!     Ok(())
//! }
//! ```

#![warn(missing_docs)]
#![warn(rustdoc::missing_crate_level_docs)]
#![deny(unsafe_op_in_unsafe_fn)]

pub mod client;
pub mod error;
pub mod isotcp;
pub mod server;
pub mod types;
pub mod util;

/// Async client module (requires tokio runtime).
#[cfg(feature = "async")]
pub mod async_client;

// Re-exports for convenience
pub use client::Client;
pub use error::{Result, Snap7Error};
pub use server::Server;
pub use types::{Area, Block, CpuStatus, Parameter, WordLen};

#[cfg(feature = "async")]
pub use async_client::AsyncClient;
