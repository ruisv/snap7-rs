# snap7-rs-py 🐍🦀

<div align="center">

**Python bindings for snap7-rs - Pure Rust Siemens S7 PLC Communication Library**

[![Python](https://img.shields.io/badge/Python-3.8+-blue.svg)](https://www.python.org/)
[![Rust](https://img.shields.io/badge/Rust-1.70+-orange.svg)](https://www.rust-lang.org/)
[![License](https://img.shields.io/badge/License-LGPL--3.0-blue.svg)](LICENSE)

[English](#english) | [中文](#中文)

</div>

---

<a name="english"></a>

## ✨ Features

- 🚀 **High Performance** - Rust-powered, blazingly fast
- ⚡ **Async Support** - Native `asyncio` compatible with `AsyncClient`
- 🔒 **Memory Safe** - No segfaults, thanks to Rust
- 📦 **Easy Install** - Single wheel, no C dependencies
- 🧪 **Built-in Simulator** - Test without real PLC

## 📦 Installation

```bash
# Build from source
cd python
pip install maturin
maturin develop --release
```

## 🚀 Quick Start

### Sync Client

```python
from snap7_rs_py import Client, ConnectionType, get_int, set_int

# Connect to PLC
client = Client()
client.set_connection_type(ConnectionType.PG)
client.connect("192.168.0.1", 0, 1)

print(f"✅ Connected! PDU: {client.pdu_length}")

# Read DB1
data = client.db_read(1, 0, 100)

# Parse integer at offset 0
value = get_int(data, 0)
print(f"📖 Value: {value}")

# Write integer
data = set_int(data, 2, 12345)
client.db_write(1, 0, data)

client.disconnect()
```

### Async Client 🔥

```python
import asyncio
from snap7_rs_py import AsyncClient, ConnectionType

async def main():
    client = AsyncClient()
    client.set_connection_type(ConnectionType.PG)
    
    await client.connect("192.168.0.1", 0, 1)
    print(f"✅ Connected! PDU: {client.pdu_length}")
    
    # Async read/write
    data = await client.db_read(1, 0, 100)
    await client.db_write(1, 0, bytes([0x01, 0x02]))
    
    # Concurrent operations! 🚀
    results = await asyncio.gather(
        client.db_read(1, 0, 100),
        client.db_read(2, 0, 100),
        client.mb_read(0, 50),
    )
    
    await client.disconnect()

asyncio.run(main())
```

### PLC Simulator

```python
from snap7_rs_py import Server, ServerArea, CpuStatus
import time

server = Server()
server.register_area(ServerArea.DB, 1, 1024)
server.set_cpu_status(CpuStatus.Run)
server.start(102)

print("🖥️ Simulator running on port 102...")

try:
    while True:
        time.sleep(1)
except KeyboardInterrupt:
    server.stop()
```

## 📊 API Reference

### Client

| Method | Description |
|--------|-------------|
| `connect(ip, rack, slot)` | Connect to PLC |
| `connect_to(ip, rack, slot, port)` | Connect with custom port |
| `disconnect()` | Disconnect |
| `db_read(db, start, size)` | Read from DB |
| `db_write(db, start, data)` | Write to DB |
| `mb_read(start, size)` | Read markers |
| `mb_write(start, data)` | Write markers |
| `ab_read(start, size)` | Read outputs |
| `ab_write(start, data)` | Write outputs |
| `eb_read(start, size)` | Read inputs |
| `get_cpu_state()` | Get CPU status |
| `plc_stop()` | Stop PLC |
| `plc_hot_start()` | Hot start |
| `plc_cold_start()` | Cold start |

### AsyncClient

Same methods as `Client`, but async!

| Method | Description |
|--------|-------------|
| `await connect_to(...)` | Async connect |
| `await db_read(...)` | Async DB read |
| `await db_write(...)` | Async DB write |
| ... | All methods are async |

### Server

| Method | Description |
|--------|-------------|
| `start(port)` | Start server |
| `stop()` | Stop server |
| `register_area(area, index, size)` | Register memory area |
| `set_area(area, index, data)` | Set area data |
| `get_area(area, index)` | Get area data |
| `set_cpu_status(status)` | Set CPU status |

### Utility Functions

```python
# Reading
get_bool(data, byte, bit) -> bool
get_int(data, pos) -> int      # 16-bit signed
get_uint(data, pos) -> int     # 16-bit unsigned
get_dint(data, pos) -> int     # 32-bit signed
get_udint(data, pos) -> int    # 32-bit unsigned
get_real(data, pos) -> float   # 32-bit float
get_string(data, pos) -> str   # S7 string

# Writing
set_bool(data, byte, bit, value) -> bytes
set_int(data, pos, value) -> bytes
set_real(data, pos, value) -> bytes
set_string(data, pos, value, max_len) -> bytes
```

## 📈 Performance

| Metric | Value |
|--------|-------|
| Throughput | **1000+ ops/sec** |
| Latency | **~1ms** |
| Concurrent | 10+ connections |

## 📄 License

LGPL-3.0

---

<a name="中文"></a>

# snap7-rs-py 🐍🦀 中文文档

## ✨ 特性

- 🚀 **高性能** - Rust 驱动，极速体验
- ⚡ **异步支持** - 原生 `asyncio` 兼容
- 🔒 **内存安全** - 无段错误，感谢 Rust
- 📦 **易于安装** - 单个 wheel 包，无 C 依赖
- 🧪 **内置模拟器** - 无需真实 PLC 即可测试

## 📦 安装

```bash
# 从源码编译
cd python
pip install maturin
maturin develop --release
```

## 🚀 快速开始

### 同步客户端

```python
from snap7_rs_py import Client, ConnectionType

# 连接 PLC
client = Client()
client.set_connection_type(ConnectionType.PG)
client.connect("192.168.0.1", 0, 1)

print(f"✅ 连接成功! PDU: {client.pdu_length}")

# 读取 DB1
data = client.db_read(1, 0, 100)
print(f"📖 数据: {data.hex()}")

# 写入数据
client.db_write(1, 0, bytes([0x01, 0x02, 0x03]))

client.disconnect()
```

### 异步客户端 🔥

```python
import asyncio
from snap7_rs_py import AsyncClient, ConnectionType

async def main():
    client = AsyncClient()
    client.set_connection_type(ConnectionType.PG)
    
    await client.connect("192.168.0.1", 0, 1)
    print(f"✅ 连接成功! PDU: {client.pdu_length}")
    
    # 异步读写
    data = await client.db_read(1, 0, 100)
    await client.db_write(1, 0, bytes([0x01, 0x02]))
    
    # 并发操作! 🚀
    results = await asyncio.gather(
        client.db_read(1, 0, 100),
        client.db_read(2, 0, 100),
        client.mb_read(0, 50),
    )
    
    await client.disconnect()

asyncio.run(main())
```

### PLC 模拟器

```python
from snap7_rs_py import Server, ServerArea, CpuStatus
import time

server = Server()
server.register_area(ServerArea.DB, 1, 1024)
server.set_cpu_status(CpuStatus.Run)
server.start(102)

print("🖥️ 模拟器运行在端口 102...")

try:
    while True:
        time.sleep(1)
except KeyboardInterrupt:
    server.stop()
    print("✅ 模拟器已停止")
```

## 📊 API 参考

### Client 方法

| 方法 | 描述 |
|------|------|
| `connect(ip, rack, slot)` | 连接 PLC |
| `connect_to(ip, rack, slot, port)` | 使用自定义端口连接 |
| `disconnect()` | 断开连接 |
| `db_read(db, start, size)` | 读取 DB |
| `db_write(db, start, data)` | 写入 DB |
| `mb_read(start, size)` | 读取标志位 |
| `ab_read(start, size)` | 读取输出 |
| `eb_read(start, size)` | 读取输入 |

### AsyncClient 方法

与 Client 相同，但都是异步的！

### 工具函数

```python
# 读取
get_bool(data, byte, bit) -> bool
get_int(data, pos) -> int       # 16位有符号
get_uint(data, pos) -> int      # 16位无符号
get_real(data, pos) -> float    # 32位浮点
get_string(data, pos) -> str    # S7 字符串

# 写入
set_bool(data, byte, bit, value) -> bytes
set_int(data, pos, value) -> bytes
set_real(data, pos, value) -> bytes
```

## 📈 性能

| 指标 | 数值 |
|------|------|
| 吞吐量 | **1000+ 次/秒** |
| 延迟 | **~1ms** |
| 并发连接 | 10+ |

## 📄 许可证

LGPL-3.0

---

<div align="center">

**欢迎提交 Issue 或 PR！** 🎉

Made with ❤️ in Rust + Python

</div>
