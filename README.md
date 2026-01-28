# snap7-rs 🦀

<div align="center">

**Siemens S7 protocol, 100% Rust, any platform.**

[![Rust](https://img.shields.io/badge/Rust-1.70+-orange.svg)](https://www.rust-lang.org/)
[![License](https://img.shields.io/badge/License-Apache--2.0-blue.svg)](LICENSE)
[![Python](https://img.shields.io/badge/Python-3.8+-blue.svg)](https://www.python.org/)

**English** | [中文](README_CN.md)

</div>

---

## ✨ Why snap7-rs?

| Feature | snap7-rs | Original Snap7 |
|---------|----------|----------------|
| 🦀 **Pure Rust** | ✅ No C dependencies | ❌ C library required |
| 🔒 **Memory Safe** | ✅ Rust ownership system | ❌ Manual memory management |
| ⚡ **Async Support** | ✅ Native async/await | ❌ Blocking only |
| 🐍 **Python Async** | ✅ `asyncio` compatible | ❌ Sync only |
| 📦 **Easy Install** | ✅ `cargo add` / `pip install` | ❌ Complex build process |
| 🖥️ **Cross Platform** | ✅ Windows/Linux/macOS | ⚠️ Platform-specific builds |
| 🧪 **PLC Simulator** | ✅ Built-in Server | ⚠️ Separate tool |

## 🚀 Features

- 🏭 **Client**: Connect to S7-300/400/1200/1500 PLCs
- 🖥️ **Server**: Built-in PLC simulator for testing
- ⚡ **Async**: Non-blocking IO with tokio runtime
- 🐍 **Python**: First-class Python bindings via PyO3
- 📚 **Types**: Complete S7 data type support
- 🔧 **Utils**: Getter/setter utilities for all data types

## 📦 Installation

### Rust

```bash
# Add to your project
cargo add snap7-rs

# Or in Cargo.toml
[dependencies]
snap7-rs = "0.1"

# With async support
[dependencies]
snap7-rs = { version = "0.1", features = ["async"] }
```

### Python

```bash
# Build from source
cd python
pip install maturin
maturin develop --release
```

## 🔧 Build from Source

### Prerequisites

```bash
# Install Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# For Python bindings
pip install maturin
```

### Build Rust Library

```bash
git clone https://github.com/your-repo/snap7-rs.git
cd snap7-rs

# Build
cargo build --release

# Run tests
cargo test --all-features

# Build with async support
cargo build --release --features async
```

### Build Python Bindings

```bash
cd python

# Development build
maturin develop

# Release build
maturin build --release

# Install wheel
pip install target/wheels/snap7_rs_py-*.whl
```

## 📖 Quick Start

### Rust - Sync Client

```rust
use snap7_rs::client::Client;
use snap7_rs::types::ConnectionType;

fn main() -> Result<(), snap7_rs::error::Snap7Error> {
    let mut client = Client::new();
    client.set_connection_type(ConnectionType::PG);
    
    // Connect to PLC
    client.connect("192.168.0.1", 0, 2)?;
    println!("✅ Connected! PDU: {}", client.get_pdu_length());
    
    // Read 10 bytes from DB1
    let data = client.db_read(1, 0, 10)?;
    println!("📖 Data: {:02X?}", data);
    
    // Write data
    client.db_write(1, 0, &[0x01, 0x02, 0x03, 0x04])?;
    
    client.disconnect()?;
    Ok(())
}
```

### Rust - Async Client

```rust
use snap7_rs::async_client::AsyncClient;
use snap7_rs::types::ConnectionType;

#[tokio::main]
async fn main() -> Result<(), snap7_rs::error::Snap7Error> {
    let mut client = AsyncClient::new();
    client.set_connection_type(ConnectionType::PG);
    
    // Async connect
    client.connect("192.168.0.1", 0, 2).await?;
    
    // Async read/write
    let data = client.db_read(1, 0, 10).await?;
    client.db_write(1, 10, &[0xAA, 0xBB]).await?;
    
    client.disconnect().await?;
    Ok(())
}
```

### Rust - PLC Simulator

```rust
use snap7_rs::server::Server;
use snap7_rs::types::{ServerArea, CpuStatus};

fn main() -> Result<(), snap7_rs::error::Snap7Error> {
    let mut server = Server::new();
    
    // Register memory areas
    server.register_area(ServerArea::DB, 1, 1024)?;
    server.register_area(ServerArea::MK, 0, 256)?;
    server.set_cpu_status(CpuStatus::Run);
    
    // Start on port 102
    server.start(102)?;
    println!("🖥️ PLC Simulator running on port 102...");
    
    std::thread::sleep(std::time::Duration::from_secs(3600));
    server.stop()?;
    Ok(())
}
```

### Python - Sync Client

```python
from snap7_rs_py import Client, ConnectionType, get_real, set_real

# Create and connect
client = Client()
client.set_connection_type(ConnectionType.PG)
client.connect("192.168.0.1", 0, 2)

print(f"✅ Connected! PDU: {client.pdu_length}")

# Read from DB1
data = client.db_read(1, 0, 100)
temperature = get_real(data, 0)
print(f"🌡️ Temperature: {temperature}°C")

# Write data
data = set_real(data, 4, 42.5)
client.db_write(1, 0, data)

client.disconnect()
```

### Python - Async Client 🔥

```python
import asyncio
from snap7_rs_py import AsyncClient, ConnectionType

async def main():
    client = AsyncClient()
    client.set_connection_type(ConnectionType.PG)
    
    await client.connect("192.168.0.1", 0, 2)
    print(f"✅ Connected! PDU: {client.pdu_length}")
    
    # Async read/write
    data = await client.db_read(1, 0, 10)
    await client.db_write(1, 10, bytes([0xAA, 0xBB]))
    
    # Concurrent operations! 🚀
    results = await asyncio.gather(
        client.db_read(1, 0, 100),
        client.db_read(2, 0, 100),
        client.mb_read(0, 50),
    )
    
    await client.disconnect()

asyncio.run(main())
```

### Python - PLC Simulator

```python
from snap7_rs_py import Server, ServerArea, CpuStatus
import time

server = Server()
server.register_area(ServerArea.DB, 1, 1024)
server.register_area(ServerArea.MK, 0, 256)
server.set_cpu_status(CpuStatus.Run)

server.start(102)
print("🖥️ PLC Simulator running on port 102...")

try:
    while True:
        time.sleep(1)
except KeyboardInterrupt:
    server.stop()
```

## 📊 Supported Data Types

| S7 Type | Rust | Python | Size | Notes |
|---------|------|--------|------|-------|
| BOOL | `bool` | `bool` | 1 bit | byte.bit |
| BYTE | `u8` | `int` | 1 byte | |
| WORD | `u16` | `int` | 2 bytes | Big-endian |
| DWORD | `u32` | `int` | 4 bytes | Big-endian |
| INT | `i16` | `int` | 2 bytes | Big-endian |
| DINT | `i32` | `int` | 4 bytes | Big-endian |
| REAL | `f32` | `float` | 4 bytes | IEEE 754 |
| LREAL | `f64` | `float` | 8 bytes | IEEE 754 |
| STRING | `String` | `str` | 2+n bytes | S7 format |
| DATE | `NaiveDate` | - | 2 bytes | Days since 1990 |

## 🏭 Supported PLCs

| PLC Series | Status | Notes |
|------------|--------|-------|
| S7-300 | ✅ | Full support |
| S7-400 | ✅ | Full support |
| S7-1200 | ✅ | Full support |
| S7-1500 | ✅ | Full support |

## 📈 Performance

Tested with AsyncClient + Server simulator:

| Metric | Value |
|--------|-------|
| Throughput | **1000+ ops/sec** |
| Latency | **~1ms** per operation |
| Concurrent connections | 10+ |

## 📋 Project Status

| Feature | Status |
|---------|--------|
| ISO/TCP protocol (RFC 1006) | ✅ Complete |
| S7 protocol core | ✅ Complete |
| Sync Client | ✅ Complete |
| Async Client | ✅ Complete |
| Server/Simulator | ✅ Complete |
| Python bindings | ✅ Complete |
| Multi-read/write | ✅ Complete |
| Block upload/download | ✅ Complete |
| CPU control (start/stop) | ✅ Complete |
| Password protection | ✅ Complete |
| Date/Time operations | ✅ Complete |

## 📄 License

Licensed under the [Apache License, Version 2.0](LICENSE).

## 🙏 Acknowledgments

Inspired by the original [Snap7](http://snap7.sourceforge.net/) project by Davide Nardella.

---

<div align="center">

**Contributions welcome!** 🎉

Made with ❤️ in Rust

</div>
