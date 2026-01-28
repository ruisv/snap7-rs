# snap7-rs 🦀

<div align="center">

**西门子 S7 协议，100% Rust，任意平台。**

[![Rust](https://img.shields.io/badge/Rust-1.70+-orange.svg)](https://www.rust-lang.org/)
[![License](https://img.shields.io/badge/License-Apache--2.0-blue.svg)](LICENSE)
[![Python](https://img.shields.io/badge/Python-3.8+-blue.svg)](https://www.python.org/)

[English](README.md) | **中文**

</div>

---

## ✨ 为什么选择 snap7-rs？

| 特性 | snap7-rs | 原版 Snap7 |
|------|----------|------------|
| 🦀 **纯 Rust** | ✅ 无 C 依赖 | ❌ 需要 C 库 |
| 🔒 **内存安全** | ✅ Rust 所有权系统 | ❌ 手动内存管理 |
| ⚡ **异步支持** | ✅ 原生 async/await | ❌ 仅阻塞模式 |
| 🐍 **Python 异步** | ✅ asyncio 支持 | ❌ 仅同步 |
| 📦 **易于安装** | ✅ `cargo add` / `pip install` | ❌ 复杂的编译过程 |
| 🖥️ **跨平台** | ✅ Windows/Linux/macOS | ⚠️ 需要平台特定编译 |
| 🧪 **PLC 模拟器** | ✅ 内置 Server | ⚠️ 需要单独工具 |

## 🚀 主要功能

- 🏭 **客户端**: 连接 S7-300/400/1200/1500 系列 PLC
- 🖥️ **服务器**: 内置 PLC 模拟器，方便测试
- ⚡ **异步**: 基于 tokio 的非阻塞 IO
- 🐍 **Python**: 通过 PyO3 提供一流的 Python 支持
- 📚 **类型**: 完整的 S7 数据类型支持
- 🔧 **工具**: 所有数据类型的读写工具函数

## 📦 安装方法

### Rust

```bash
# 添加到项目
cargo add snap7-rs

# 或在 Cargo.toml 中添加
[dependencies]
snap7-rs = "0.1"

# 启用异步支持
[dependencies]
snap7-rs = { version = "0.1", features = ["async"] }
```

### Python

```bash
# 从源码编译
cd python
pip install maturin
maturin develop --release
```

## 🔧 从源码编译

### 环境准备

```bash
# 安装 Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Python 绑定需要
pip install maturin
```

### 编译 Rust 库

```bash
git clone https://github.com/your-repo/snap7-rs.git
cd snap7-rs

# 编译
cargo build --release

# 运行测试
cargo test --all-features

# 编译带异步支持的版本
cargo build --release --features async
```

### 编译 Python 绑定

```bash
cd python

# 开发模式编译
maturin develop

# 发布模式编译
maturin build --release

# 安装 wheel 包
pip install target/wheels/snap7_rs_py-*.whl
```

## 📖 快速开始

### Rust - 同步客户端

```rust
use snap7_rs::client::Client;
use snap7_rs::types::ConnectionType;

fn main() -> Result<(), snap7_rs::error::Snap7Error> {
    // 创建并配置客户端
    let mut client = Client::new();
    client.set_connection_type(ConnectionType::PG);
    
    // 连接 PLC
    client.connect("192.168.0.1", 0, 2)?;
    println!("✅ 连接成功! PDU: {}", client.get_pdu_length());
    
    // 从 DB1 读取 10 字节
    let data = client.db_read(1, 0, 10)?;
    println!("📖 数据: {:02X?}", data);
    
    // 写入数据
    client.db_write(1, 0, &[0x01, 0x02, 0x03, 0x04])?;
    println!("✏️ 写入成功!");
    
    client.disconnect()?;
    Ok(())
}
```

### Rust - 异步客户端

```rust
use snap7_rs::async_client::AsyncClient;
use snap7_rs::types::ConnectionType;

#[tokio::main]
async fn main() -> Result<(), snap7_rs::error::Snap7Error> {
    let mut client = AsyncClient::new();
    client.set_connection_type(ConnectionType::PG);
    
    // 异步连接
    client.connect("192.168.0.1", 0, 2).await?;
    
    // 异步读写
    let data = client.db_read(1, 0, 10).await?;
    client.db_write(1, 10, &[0xAA, 0xBB]).await?;
    
    client.disconnect().await?;
    Ok(())
}
```

### Rust - PLC 模拟器

```rust
use snap7_rs::server::Server;
use snap7_rs::types::{ServerArea, CpuStatus};

fn main() -> Result<(), snap7_rs::error::Snap7Error> {
    let mut server = Server::new();
    
    // 注册内存区域
    server.register_area(ServerArea::DB, 1, 1024)?;  // DB1, 1024 字节
    server.register_area(ServerArea::MK, 0, 256)?;   // 标志位, 256 字节
    
    // 设置 CPU 状态
    server.set_cpu_status(CpuStatus::Run);
    
    // 在端口 102 启动
    server.start(102)?;
    println!("🖥️ PLC 模拟器运行在端口 102...");
    
    // 保持运行...
    std::thread::sleep(std::time::Duration::from_secs(3600));
    
    server.stop()?;
    Ok(())
}
```

### Python - 同步客户端

```python
from snap7_rs_py import Client, ConnectionType, get_real, set_real

# 创建并连接
client = Client()
client.set_connection_type(ConnectionType.PG)
client.connect("192.168.0.1", 0, 2)

print(f"✅ 连接成功! PDU: {client.pdu_length}")

# 读取 DB1
data = client.db_read(1, 0, 100)

# 解析数据类型
temperature = get_real(data, 0)
print(f"🌡️ 温度: {temperature}°C")

# 写入数据
data = set_real(data, 4, 42.5)
client.db_write(1, 0, data)

# 上下文管理器支持
with Client() as plc:
    plc.connect("192.168.0.1", 0, 2)
    data = plc.db_read(1, 0, 10)
```

### Python - 异步客户端 🔥

```python
import asyncio
from snap7_rs_py import AsyncClient, ConnectionType

async def main():
    client = AsyncClient()
    client.set_connection_type(ConnectionType.PG)
    
    # 异步连接
    await client.connect("192.168.0.1", 0, 2)
    print(f"✅ 连接成功! PDU: {client.pdu_length}")
    
    # 异步读写
    data = await client.db_read(1, 0, 10)
    await client.db_write(1, 10, bytes([0xAA, 0xBB]))
    
    # 并发操作! 🚀
    results = await asyncio.gather(
        client.db_read(1, 0, 100),
        client.db_read(2, 0, 100),
        client.mb_read(0, 50),
    )
    
    await client.disconnect()

asyncio.run(main())
```

### Python - PLC 模拟器

```python
from snap7_rs_py import Server, ServerArea, CpuStatus
import time

# 创建模拟器
server = Server()
server.register_area(ServerArea.DB, 1, 1024)  # DB1
server.register_area(ServerArea.MK, 0, 256)   # 标志位
server.set_cpu_status(CpuStatus.Run)

# 启动
server.start(102)
print("🖥️ PLC 模拟器运行在端口 102...")

# 保持运行
try:
    while True:
        time.sleep(1)
except KeyboardInterrupt:
    server.stop()
```

## 📊 支持的数据类型

| S7 类型 | Rust | Python | 大小 | 说明 |
|---------|------|--------|------|------|
| BOOL | `bool` | `bool` | 1 bit | 字节.位 |
| BYTE | `u8` | `int` | 1 字节 | |
| WORD | `u16` | `int` | 2 字节 | 大端序 |
| DWORD | `u32` | `int` | 4 字节 | 大端序 |
| INT | `i16` | `int` | 2 字节 | 大端序 |
| DINT | `i32` | `int` | 4 字节 | 大端序 |
| REAL | `f32` | `float` | 4 字节 | IEEE 754 |
| LREAL | `f64` | `float` | 8 字节 | IEEE 754 |
| STRING | `String` | `str` | 2+n 字节 | S7 格式 |
| DATE | `NaiveDate` | - | 2 字节 | 1990年起的天数 |

## 🏭 支持的 PLC

| PLC 系列 | 状态 | 说明 |
|----------|------|------|
| S7-300 | ✅ | 完全支持 |
| S7-400 | ✅ | 完全支持 |
| S7-1200 | ✅ | 完全支持 |
| S7-1500 | ✅ | 完全支持 |

## 📈 性能测试

使用 AsyncClient + Server 模拟器测试：

| 指标 | 数值 |
|------|------|
| 吞吐量 | **1000+ 次/秒** |
| 延迟 | **~1ms** 每次操作 |
| 并发连接 | 10+ |

## 📋 项目状态

| 功能 | 状态 |
|------|------|
| ISO/TCP 协议 (RFC 1006) | ✅ 完成 |
| S7 协议核心 | ✅ 完成 |
| 同步客户端 | ✅ 完成 |
| 异步客户端 | ✅ 完成 |
| 服务器/模拟器 | ✅ 完成 |
| Python 绑定 | ✅ 完成 |
| 多读/写操作 | ✅ 完成 |
| 块上传/下载 | ✅ 完成 |
| CPU 控制 (启动/停止) | ✅ 完成 |
| 密码保护 | ✅ 完成 |
| 日期/时间操作 | ✅ 完成 |

## 📄 许可证

本项目采用 [Apache 许可证 2.0](LICENSE) 授权。

## 🙏 致谢

本项目受 [Snap7](http://snap7.sourceforge.net/) 原项目启发，感谢 Davide Nardella 的贡献。

---

<div align="center">

**如有问题或建议，欢迎提交 Issue 或 PR！** 🎉

Made with ❤️ in Rust

</div>
