#!/usr/bin/env python3
"""Reject a packaged executable that would create a Windows console."""

import argparse
import struct
from pathlib import Path


def require_windows_gui(path: Path) -> None:
    with path.open("rb") as file:
        dos = file.read(64)
        if len(dos) != 64 or dos[:2] != b"MZ":
            raise ValueError(f"{path}: missing DOS header")
        pe_offset = struct.unpack_from("<I", dos, 0x3C)[0]
        if pe_offset < 64 or pe_offset > path.stat().st_size - 94:
            raise ValueError(f"{path}: invalid PE header offset")
        file.seek(pe_offset)
        pe = file.read(24)
        if pe[:4] != b"PE\0\0":
            raise ValueError(f"{path}: missing PE signature")
        machine, optional_header_size = struct.unpack_from("<H14xH", pe, 4)
        if machine != 0x8664 or optional_header_size < 70:
            raise ValueError(f"{path}: expected an x64 PE optional header")
        optional_header = file.read(optional_header_size)
        if len(optional_header) != optional_header_size:
            raise ValueError(f"{path}: truncated PE optional header")
        if struct.unpack_from("<H", optional_header)[0] != 0x20B:
            raise ValueError(f"{path}: expected PE32+")
        subsystem = struct.unpack_from("<H", optional_header, 68)[0]
        if subsystem != 2:
            raise ValueError(f"{path}: PE Subsystem={subsystem}; expected 2 (WINDOWS_GUI)")
        print(f"{path}: PE32+ x64 Subsystem=2 (WINDOWS_GUI)")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    require_windows_gui(parser.parse_args().executable)
