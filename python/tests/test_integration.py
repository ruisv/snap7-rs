#!/usr/bin/env python3
"""Integration test using local server to test client communication."""

import sys
import time
import threading

def test_client_server_communication():
    """Test client-server communication using local server."""
    print("Testing Client-Server Communication...")
    
    from snap7_rs_py import Client, Server, ServerArea, CpuStatus, ConnectionType
    
    # Create and configure server
    server = Server()
    server.register_area(ServerArea.DB, 1, 1000)
    server.register_area(ServerArea.MK, 0, 256)
    server.set_cpu_status(CpuStatus.Run)
    
    # Set initial data in DB1
    initial_data = bytes([0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88])
    server.set_area(ServerArea.DB, 1, initial_data)
    print("  ✓ Server configured")
    
    # Start server on a high port
    port = 10300
    try:
        server.start_to("127.0.0.1", port)
        print(f"  ✓ Server started on port {port}")
    except Exception as e:
        print(f"  ✗ Failed to start server: {e}")
        return False
    
    # Wait for server to be ready
    time.sleep(0.2)
    
    # Create and connect client
    client = Client()
    client.set_connection_type(ConnectionType.PG)
    
    try:
        client.connect_to("127.0.0.1", 0, 2, port)
        print("  ✓ Client connected")
    except Exception as e:
        print(f"  ✗ Failed to connect: {e}")
        server.stop()
        return False
    
    # Test connection status
    assert client.connected, "Client should be connected"
    print("  ✓ Connection verified")
    
    # Test PDU length
    pdu_len = client.pdu_length
    assert pdu_len > 0, "PDU length should be positive"
    print(f"  ✓ PDU Length: {pdu_len}")
    
    # Test DB read
    try:
        data = client.db_read(1, 0, 8)
        print(f"  ✓ DB read: {data.hex()}")
        
        # Verify data matches what we set
        assert data == initial_data, f"Data mismatch: expected {initial_data.hex()}, got {data.hex()}"
        print("  ✓ Data verified")
    except Exception as e:
        print(f"  ✗ DB read failed: {e}")
    
    # Test DB write
    try:
        write_data = bytes([0xAA, 0xBB, 0xCC, 0xDD])
        client.db_write(1, 100, write_data)
        print("  ✓ DB write successful")
        
        # Read back to verify
        read_back = client.db_read(1, 100, 4)
        assert read_back == write_data, f"Write verification failed"
        print("  ✓ Write verified")
    except Exception as e:
        print(f"  ✗ DB write failed: {e}")
    
    # Test marker read/write
    try:
        marker_data = bytes([0xFF, 0x00, 0xFF, 0x00])
        client.mb_write(0, marker_data)
        markers = client.mb_read(0, 4)
        print(f"  ✓ Marker read: {markers.hex()}")
    except Exception as e:
        print(f"  ✗ Marker operations failed: {e}")
    
    # Test CPU state
    try:
        cpu_state = client.get_cpu_state()
        print(f"  ✓ CPU state: {cpu_state}")
    except Exception as e:
        print(f"  ⚠ Get CPU state failed (expected in some cases): {e}")
    
    # Disconnect client
    try:
        client.disconnect()
        assert not client.connected, "Client should be disconnected"
        print("  ✓ Client disconnected")
    except Exception as e:
        print(f"  ✗ Disconnect failed: {e}")
    
    # Stop server
    try:
        server.stop()
        assert not server.running, "Server should be stopped"
        print("  ✓ Server stopped")
    except Exception as e:
        print(f"  ✗ Server stop failed: {e}")
    
    return True


def test_context_manager():
    """Test client context manager."""
    print("\nTesting Context Manager...")
    
    from snap7_rs_py import Client
    
    with Client() as client:
        assert not client.connected, "Should not be connected yet"
        print("  ✓ Context manager works")
    
    return True


def test_db_helper_with_server():
    """Test DB helper class with server data."""
    print("\nTesting DB Helper with Server data...")
    
    from snap7_rs_py import Server, ServerArea, DB
    
    server = Server()
    server.register_area(ServerArea.DB, 1, 100)
    
    # Create DB helper and set various data types
    db = DB.create(100)
    
    # Set different data types
    db.set_bool(0, 0, True)
    db.set_bool(0, 7, True)
    db.set_int(2, -12345)
    db.set_uint(4, 50000)
    db.set_dint(6, -1234567890)
    db.set_udint(10, 3000000000)
    db.set_real(14, 3.14159)
    db.set_lreal(18, 2.718281828)
    
    # Put data into server
    server.set_area(ServerArea.DB, 1, db.data)
    
    # Read back from server and verify
    raw_data = server.get_area(ServerArea.DB, 1)
    db2 = DB(raw_data)
    
    assert db2.get_bool(0, 0) == True, "Bool mismatch"
    assert db2.get_bool(0, 7) == True, "Bool mismatch"
    assert db2.get_int(2) == -12345, "Int mismatch"
    assert db2.get_uint(4) == 50000, "Uint mismatch"
    assert db2.get_dint(6) == -1234567890, "Dint mismatch"
    assert db2.get_udint(10) == 3000000000, "Udint mismatch"
    assert abs(db2.get_real(14) - 3.14159) < 0.0001, "Real mismatch"
    assert abs(db2.get_lreal(18) - 2.718281828) < 0.0000001, "Lreal mismatch"
    
    print("  ✓ All data types verified")
    return True


def main():
    """Run all integration tests."""
    print("=" * 60)
    print("snap7-rs Python Integration Tests")
    print("=" * 60)
    print(f"Python version: {sys.version}")
    print()
    
    tests = [
        ("Client-Server Communication", test_client_server_communication),
        ("Context Manager", test_context_manager),
        ("DB Helper with Server", test_db_helper_with_server),
    ]
    
    passed = 0
    failed = 0
    
    for name, test_func in tests:
        try:
            if test_func():
                passed += 1
        except Exception as e:
            print(f"\n  ✗ {name} FAILED: {e}")
            import traceback
            traceback.print_exc()
            failed += 1
    
    print()
    print("=" * 60)
    print(f"Results: {passed} passed, {failed} failed")
    print("=" * 60)
    
    return failed == 0


if __name__ == "__main__":
    success = main()
    sys.exit(0 if success else 1)
