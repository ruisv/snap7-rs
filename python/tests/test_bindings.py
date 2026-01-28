#!/usr/bin/env python3
"""Test script for snap7-rs Python bindings."""

import sys

def test_imports():
    """Test that all modules can be imported."""
    print("Testing imports...")
    
    from snap7_rs_py import (
        Client, Server, DB,
        Area, Block, ConnectionType, CpuStatus, ServerArea,
        CpuInfo, OrderCode, BlocksList, BlockInfo, Protection,
        get_bool, set_bool, get_int, set_int, get_real, set_real, get_string, set_string
    )
    
    print("  ✓ All imports successful")
    return True

def test_client():
    """Test Client class."""
    print("\nTesting Client class...")
    
    from snap7_rs_py import Client, ConnectionType
    
    # Create client
    client = Client()
    print("  ✓ Client created")
    
    # Check initial state
    assert not client.connected, "Client should not be connected initially"
    print("  ✓ Initial state correct")
    
    # Set connection type
    client.set_connection_type(ConnectionType.PG)
    print("  ✓ Connection type set")
    
    return True

def test_server():
    """Test Server class."""
    print("\nTesting Server class...")
    
    from snap7_rs_py import Server, ServerArea, CpuStatus
    
    # Create server
    server = Server()
    print("  ✓ Server created")
    
    # Check initial state
    assert not server.running, "Server should not be running initially"
    print("  ✓ Initial state correct")
    
    # Register areas
    server.register_area(ServerArea.DB, 1, 1000)
    server.register_area(ServerArea.DB, 2, 500)
    server.register_area(ServerArea.MK, 0, 256)
    print("  ✓ Areas registered")
    
    # Set and get area data
    test_data = bytes([0x01, 0x02, 0x03, 0x04, 0x05])
    server.set_area(ServerArea.DB, 1, test_data)
    retrieved = server.get_area(ServerArea.DB, 1)
    assert retrieved[:5] == test_data, "Area data mismatch"
    print("  ✓ Area data read/write works")
    
    # Set CPU status
    server.set_cpu_status(CpuStatus.Run)
    print("  ✓ CPU status set")
    
    # Test event functions
    server.set_events_mask(0xFFFFFFFF)
    assert server.get_events_mask() == 0xFFFFFFFF, "Events mask mismatch"
    print("  ✓ Event mask works")
    
    return True

def test_db_helper():
    """Test DB helper class."""
    print("\nTesting DB helper class...")
    
    from snap7_rs_py import DB
    
    # Create from data
    data = bytes(100)
    db = DB(data)
    assert db.size == 100, "Size mismatch"
    print("  ✓ DB created from data")
    
    # Create empty
    db2 = DB.create(50)
    assert db2.size == 50, "Size mismatch"
    print("  ✓ DB created empty")
    
    # Test bool operations
    db.set_bool(0, 0, True)
    db.set_bool(0, 7, True)
    assert db.get_bool(0, 0) == True, "Bool read/write failed"
    assert db.get_bool(0, 7) == True, "Bool read/write failed"
    assert db.get_bool(0, 1) == False, "Bool read/write failed"
    print("  ✓ Bool operations work")
    
    # Test int operations
    db.set_int(2, 12345)
    assert db.get_int(2) == 12345, "Int read/write failed"
    print("  ✓ Int operations work")
    
    # Test uint operations
    db.set_uint(4, 65000)
    assert db.get_uint(4) == 65000, "Uint read/write failed"
    print("  ✓ Uint operations work")
    
    # Test dint operations
    db.set_dint(6, -123456789)
    assert db.get_dint(6) == -123456789, "Dint read/write failed"
    print("  ✓ Dint operations work")
    
    # Test real operations
    db.set_real(10, 3.14159)
    val = db.get_real(10)
    assert abs(val - 3.14159) < 0.0001, "Real read/write failed"
    print("  ✓ Real operations work")
    
    # Test repr
    repr_str = repr(db)
    assert "DB(size=" in repr_str, "Repr failed"
    print("  ✓ Repr works")
    
    return True

def test_utility_functions():
    """Test utility functions."""
    print("\nTesting utility functions...")
    
    from snap7_rs_py import get_bool, set_bool, get_int, set_int, get_real, set_real
    
    # Test bool
    data = bytes(10)
    data = set_bool(data, 0, 0, True)
    assert get_bool(data, 0, 0) == True, "Bool failed"
    print("  ✓ Bool functions work")
    
    # Test int
    data = bytes(10)
    data = set_int(data, 0, -12345)
    assert get_int(data, 0) == -12345, "Int failed"
    print("  ✓ Int functions work")
    
    # Test real
    data = bytes(10)
    data = set_real(data, 0, 3.14)
    val = get_real(data, 0)
    assert abs(val - 3.14) < 0.01, "Real failed"
    print("  ✓ Real functions work")
    
    return True

def test_enums():
    """Test enum types."""
    print("\nTesting enum types...")
    
    from snap7_rs_py import Area, Block, ConnectionType, CpuStatus, ServerArea
    
    # Test Area enum - PyO3 enums don't have .value, just check they exist
    assert Area.DB is not None
    assert Area.MK is not None
    assert Area.PE is not None
    assert Area.PA is not None
    print("  ✓ Area enum works")
    
    # Test Block enum
    assert Block.DB is not None
    assert Block.OB is not None
    assert Block.FB is not None
    assert Block.FC is not None
    print("  ✓ Block enum works")
    
    # Test ConnectionType enum
    assert ConnectionType.PG is not None
    assert ConnectionType.OP is not None
    assert ConnectionType.Basic is not None
    print("  ✓ ConnectionType enum works")
    
    # Test CpuStatus enum
    assert CpuStatus.Run is not None
    assert CpuStatus.Stop is not None
    assert CpuStatus.Unknown is not None
    print("  ✓ CpuStatus enum works")
    
    # Test ServerArea enum
    assert ServerArea.DB is not None
    assert ServerArea.MK is not None
    print("  ✓ ServerArea enum works")
    
    return True

def main():
    """Run all tests."""
    print("=" * 60)
    print("snap7-rs Python Bindings Test Suite")
    print("=" * 60)
    print(f"Python version: {sys.version}")
    print()
    
    tests = [
        ("Imports", test_imports),
        ("Client", test_client),
        ("Server", test_server),
        ("DB Helper", test_db_helper),
        ("Utility Functions", test_utility_functions),
        ("Enums", test_enums),
    ]
    
    passed = 0
    failed = 0
    
    for name, test_func in tests:
        try:
            if test_func():
                passed += 1
        except Exception as e:
            print(f"\n  ✗ {name} FAILED: {e}")
            failed += 1
    
    print()
    print("=" * 60)
    print(f"Results: {passed} passed, {failed} failed")
    print("=" * 60)
    
    return failed == 0

if __name__ == "__main__":
    success = main()
    sys.exit(0 if success else 1)
