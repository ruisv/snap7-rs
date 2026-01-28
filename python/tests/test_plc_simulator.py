#!/usr/bin/env python3
"""
snap7-rs PLC模拟器测试

验证Server作为PLC模拟器，Client连接并进行读写操作。
"""

import time
from snap7_rs_py import (
    Client, Server, 
    Area, ServerArea, 
    ConnectionType, CpuStatus,
    get_bool, set_bool,
    get_int, set_int,
    get_real, set_real,
    get_dint, set_dint,
)

def run_test():
    print("="*60)
    print("snap7-rs PLC模拟器测试")
    print("="*60)
    
    # 1. 创建并启动PLC模拟器
    print("\n[1] 启动PLC模拟器...")
    server = Server()
    server.register_area(ServerArea.DB, 1, 1024)
    server.register_area(ServerArea.MK, 0, 256)
    server.register_area(ServerArea.PA, 0, 128)
    server.register_area(ServerArea.PE, 0, 128)
    server.set_events_mask(0xFFFFFFFF)
    server.set_cpu_status(CpuStatus.Run)
    
    port = 11100
    server.start(port)
    time.sleep(0.3)
    print(f"  ✓ PLC模拟器在端口 {port} 启动")
    
    passed = 0
    total = 0
    
    try:
        # 2. 客户端连接
        print("\n[2] 客户端连接...")
        client = Client()
        client.set_connection_type(ConnectionType.PG)
        client.connect_to("127.0.0.1", 0, 2, port)
        
        if client.connected:
            print(f"  ✓ 连接成功，PDU: {client.pdu_length}")
            passed += 1
        else:
            print("  ✗ 连接失败")
        total += 1
        
        # 3. DB读写测试
        print("\n[3] DB读写测试...")
        test_data = bytes([0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08])
        client.db_write(1, 0, test_data)
        read_data = client.db_read(1, 0, 8)
        if read_data == test_data:
            print(f"  ✓ DB读写正常: {read_data.hex()}")
            passed += 1
        else:
            print(f"  ✗ DB读写失败: 写入{test_data.hex()}, 读取{read_data.hex()}")
        total += 1
        
        # 4. 数据类型测试
        print("\n[4] 数据类型测试...")
        try:
            # Bool - set_bool返回新的bytes，不是就地修改
            buffer = bytes(20)
            buffer = set_bool(buffer, 0, 0, True)  # 返回新buffer
            buffer = set_bool(buffer, 0, 7, True)
            client.db_write(1, 100, buffer[:10])
            result = client.db_read(1, 100, 10)  # 返回bytes
            assert get_bool(result, 0, 0) == True
            assert get_bool(result, 0, 7) == True
            print("  ✓ Bool类型正常")
            
            # Int
            buffer = bytes(20)
            buffer = set_int(buffer, 0, 12345)  # 返回新buffer
            client.db_write(1, 110, buffer[:10])
            result = client.db_read(1, 110, 10)
            assert get_int(result, 0) == 12345
            print("  ✓ Int类型正常")
            
            # Real  
            buffer = bytes(20)
            buffer = set_real(buffer, 0, 3.14159)
            client.db_write(1, 120, buffer[:10])
            result = client.db_read(1, 120, 10)
            assert abs(get_real(result, 0) - 3.14159) < 0.0001
            print("  ✓ Real类型正常")
            
            passed += 1
        except Exception as e:
            print(f"  ✗ 数据类型错误: {e}")
        total += 1
        
        # 5. 标志位测试
        print("\n[5] 标志位(MB)测试...")
        marker_data = bytes([0xFF, 0x00, 0xAA, 0x55])
        client.mb_write(0, marker_data)
        read_marker = client.mb_read(0, 4)
        if read_marker == marker_data:
            print(f"  ✓ 标志位读写正常: {read_marker.hex()}")
            passed += 1
        else:
            print(f"  ✗ 标志位读写失败")
        total += 1
        
        # 6. 输出区测试
        print("\n[6] 输出区(AB)测试...")
        out_data = bytes([0x11, 0x22, 0x33, 0x44])
        client.ab_write(0, out_data)
        read_out = client.ab_read(0, 4)
        if read_out == out_data:
            print(f"  ✓ 输出区读写正常: {read_out.hex()}")
            passed += 1
        else:
            print(f"  ✗ 输出区读写失败")
        total += 1
        
        # 7. 多变量读取
        print("\n[7] 多变量读取测试...")
        try:
            items = [
                (Area.DB, 1, 0, 10),
                (Area.MK, 0, 0, 4),
            ]
            results = client.read_multi_vars(items)
            if len(results) >= 1:
                print(f"  ✓ 多变量读取: 返回{len(results)}项")
                passed += 1
            else:
                print(f"  ✗ 多变量读取失败")
        except Exception as e:
            print(f"  ✗ 多变量读取错误: {e}")
        total += 1
        
        # 8. 事件系统测试
        print("\n[8] 事件系统测试...")
        events = server.get_all_events()
        print(f"  ✓ 收集到 {len(events)} 个事件")
        for evt in events[-3:]:
            code = evt['evt_code']
            print(f"    - 事件代码: 0x{code:08X}")
        passed += 1
        total += 1
        
        # 断开连接
        client.disconnect()
        print("\n  ✓ 客户端已断开")
        
    except Exception as e:
        import traceback
        print(f"\n✗ 测试出错: {e}")
        traceback.print_exc()
    finally:
        server.stop()
        print("  ✓ 服务器已停止")
    
    # 结果摘要
    print("\n" + "="*60)
    print(f"测试结果: {passed}/{total} 通过")
    print("="*60)
    
    return passed == total

if __name__ == "__main__":
    success = run_test()
    exit(0 if success else 1)
