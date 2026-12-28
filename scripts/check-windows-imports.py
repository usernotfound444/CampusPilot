"""Check Windows PE imports for synchronization functions linked to the wrong DLL."""

import struct
import sys
from pathlib import Path


def imports(path):
    data = Path(path).read_bytes()

    def u16(offset):
        return struct.unpack_from("<H", data, offset)[0]

    def u32(offset):
        return struct.unpack_from("<I", data, offset)[0]

    def u64(offset):
        return struct.unpack_from("<Q", data, offset)[0]

    def string(offset):
        return data[offset : data.index(b"\0", offset)].decode("ascii")

    pe = u32(0x3C)
    if data[pe : pe + 4] != b"PE\0\0":
        raise ValueError("Invalid PE signature")
    section_count = u16(pe + 6)
    optional_size = u16(pe + 20)
    optional = pe + 24
    if u16(optional) != 0x20B:
        raise ValueError("Expected a 64-bit PE executable")
    sections = optional + optional_size

    def offset_for(rva):
        if rva < u32(optional + 60):
            return rva
        for index in range(section_count):
            section = sections + 40 * index
            size = max(u32(section + 8), u32(section + 16))
            start = u32(section + 12)
            if start <= rva < start + size:
                return u32(section + 20) + rva - start
        raise ValueError(f"Unmapped RVA {rva:x}")

    import_rva = u32(optional + 112 + 8)
    if not import_rva:
        return
    descriptor = offset_for(import_rva)
    while any(data[descriptor : descriptor + 20]):
        dll = string(offset_for(u32(descriptor + 12))).lower()
        thunk = offset_for(u32(descriptor) or u32(descriptor + 16))
        while u64(thunk):
            value = u64(thunk)
            if not value & (1 << 63):
                yield dll, string(offset_for(value) + 2)
            thunk += 8
        descriptor += 20


def main():
    watched = {"WaitOnAddress", "WakeByAddressAll", "WakeByAddressSingle"}
    found = [(dll, name) for dll, name in imports(sys.argv[1]) if name in watched]
    for dll, name in found:
        print(f"{name}: {dll}")
    if any(dll == "vertdll.dll" for dll, _ in found):
        raise SystemExit("Synchronization functions must not import from vertdll.dll")


if __name__ == "__main__":
    main()
