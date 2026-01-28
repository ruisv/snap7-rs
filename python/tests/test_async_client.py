#!/usr/bin/env python3
"""
AsyncClient完整测试

验证snap7-rs的AsyncClient所有主要功能。
"""

import asyncio
import time
from snap7_rs_py import (
    AsyncClient, Server, 
    ServerArea, ConnectionType, CpuStatus,
)


class PLCSimulator:
    """PLC模拟器包装类"""
    
    def __init__(self, port: int = 11400):
        self.server = Server()
        self.port = port
        
    def setup(self):
        """配置并启动模拟器"""
        # 注册内存区域
        self.server.register_area(ServerArea.DB, 1, 1024)  # DB1
        self.server.register_area(ServerArea.DB, 2, 512)   # DB2
        self.server.register_area(ServerArea.MK, 0, 256)   # Markers
        self.server.register_area(ServerArea.PA, 0, 128)   # Outputs
        self.server.register_area(ServerArea.PE, 0, 128)   # Inputs
        
        # 设置CPU状态
        self.server.set_cpu_status(CpuStatus.Run)
        
        # 启动
        self.server.start(self.port)
        time.sleep(0.3)
        
    def stop(self):
        """停止模拟器"""
        self.server.stop()


async def test_connection():
    """测试连接和断开"""
    print("\n[1] 测试连接/断开")
    
    sim = PLCSimulator(11401)
    sim.setup()
    
    try:
        client = AsyncClient()
        client.set_connection_type(ConnectionType.PG)
        
        # 连接
        await client.connect_to("127.0.0.1", 0, 2, 11401)
        assert client.connected, "应该已连接"
        assert client.pdu_length > 0, "PDU长度应大于0"
        print(f"  ✓ 连接成功, PDU: {client.pdu_length}")
        
        # 断开
        await client.disconnect()
        assert not client.connected, "应该已断开"
        print("  ✓ 断开成功")
        
        return True
    except Exception as e:
        print(f"  ✗ 错误: {e}")
        return False
    finally:
        sim.stop()


async def test_db_read_write():
    """测试DB块读写"""
    print("\n[2] 测试DB块读写")
    
    sim = PLCSimulator(11402)
    sim.setup()
    
    try:
        client = AsyncClient()
        client.set_connection_type(ConnectionType.PG)
        await client.connect_to("127.0.0.1", 0, 2, 11402)
        
        # 写入测试数据
        test_data = bytes(range(0, 100))
        await client.db_write(1, 0, test_data)
        print(f"  ✓ 写入DB1: {len(test_data)} bytes")
        
        # 读取并验证
        read_data = await client.db_read(1, 0, 100)
        assert read_data == test_data, "数据不匹配"
        print(f"  ✓ 读取DB1: {len(read_data)} bytes")
        print("  ✓ 数据验证通过")
        
        # 测试部分读写
        await client.db_write(1, 50, bytes([0xFF, 0xEE, 0xDD, 0xCC]))
        partial = await client.db_read(1, 50, 4)
        assert partial == bytes([0xFF, 0xEE, 0xDD, 0xCC])
        print("  ✓ 部分读写测试通过")
        
        await client.disconnect()
        return True
    except Exception as e:
        print(f"  ✗ 错误: {e}")
        import traceback
        traceback.print_exc()
        return False
    finally:
        sim.stop()


async def test_memory_areas():
    """测试不同内存区域"""
    print("\n[3] 测试不同内存区域")
    
    sim = PLCSimulator(11403)
    sim.setup()
    
    try:
        client = AsyncClient()
        client.set_connection_type(ConnectionType.PG)
        await client.connect_to("127.0.0.1", 0, 2, 11403)
        
        # MB (Markers)
        mb_data = bytes([0x11, 0x22, 0x33, 0x44])
        await client.mb_write(0, mb_data)
        mb_read = await client.mb_read(0, 4)
        assert mb_read == mb_data
        print(f"  ✓ MB读写: {mb_data.hex()}")
        
        # AB (Outputs)
        ab_data = bytes([0xAA, 0xBB, 0xCC, 0xDD])
        await client.ab_write(0, ab_data)
        ab_read = await client.ab_read(0, 4)
        assert ab_read == ab_data
        print(f"  ✓ AB读写: {ab_data.hex()}")
        
        # EB (Inputs)
        eb_read = await client.eb_read(0, 4)
        print(f"  ✓ EB读取: {eb_read.hex()}")
        
        await client.disconnect()
        return True
    except Exception as e:
        print(f"  ✗ 错误: {e}")
        import traceback
        traceback.print_exc()
        return False
    finally:
        sim.stop()


async def test_concurrent_operations():
    """测试并发操作"""
    print("\n[4] 测试并发操作")
    
    sim = PLCSimulator(11404)
    sim.setup()
    
    try:
        client = AsyncClient()
        client.set_connection_type(ConnectionType.PG)
        await client.connect_to("127.0.0.1", 0, 2, 11404)
        
        # 先写入数据
        await client.db_write(1, 0, bytes(range(100)))
        await client.db_write(2, 0, bytes(range(100, 200)))
        
        # 并发读取多个DB块
        results = await asyncio.gather(
            client.db_read(1, 0, 50),
            client.db_read(1, 50, 50),
        )
        
        combined = results[0] + results[1]
        assert combined == bytes(range(100))
        print("  ✓ 并发读取成功")
        
        await client.disconnect()
        return True
    except Exception as e:
        print(f"  ✗ 错误: {e}")
        import traceback
        traceback.print_exc()
        return False
    finally:
        sim.stop()


async def main():
    """运行所有测试"""
    print("=" * 60)
    print("AsyncClient 完整测试套件")
    print("=" * 60)
    
    results = {
        "连接/断开": await test_connection(),
        "DB读写": await test_db_read_write(),
        "内存区域": await test_memory_areas(),
        "并发操作": await test_concurrent_operations(),
    }
    
    print("\n" + "=" * 60)
    print("测试结果汇总")
    print("=" * 60)
    
    passed = 0
    for name, result in results.items():
        status = "✓ 通过" if result else "✗ 失败"
        print(f"  {name}: {status}")
        if result:
            passed += 1
    
    print(f"\n总计: {passed}/{len(results)} 通过")
    print("=" * 60)
    
    return passed == len(results)


if __name__ == "__main__":
    success = asyncio.run(main())
    exit(0 if success else 1)
