#!/usr/bin/env python3
"""Generate a tiny original SWF for the 3DS null-backend milestone."""

import struct
from pathlib import Path


class BitWriter:
    def __init__(self):
        self.bits = []

    def write(self, value: int, width: int) -> None:
        for shift in reversed(range(width)):
            self.bits.append((value >> shift) & 1)

    def to_bytes(self) -> bytes:
        while len(self.bits) % 8:
            self.bits.append(0)
        return bytes(
            sum(bit << (7 - offset) for offset, bit in enumerate(self.bits[i : i + 8]))
            for i in range(0, len(self.bits), 8)
        )


def short_tag(code: int, payload: bytes = b"") -> bytes:
    return struct.pack("<H", (code << 6) | len(payload)) + payload


def build_swf() -> bytes:
    width_twips = 400 * 20
    height_twips = 240 * 20
    # RECT fields are signed, so positive values need one extra bit.
    nbits = max(width_twips, height_twips).bit_length() + 1

    rect = BitWriter()
    rect.write(nbits, 5)
    rect.write(0, nbits)
    rect.write(width_twips, nbits)
    rect.write(0, nbits)
    rect.write(height_twips, nbits)

    body = rect.to_bytes()
    body += struct.pack("<HH", 12 << 8, 1)  # 12 fps, 1 frame
    body += short_tag(9, b"\xff\xff\xff")  # SetBackgroundColor: white
    body += short_tag(1)  # ShowFrame
    body += short_tag(0)  # End

    return b"FWS" + bytes([6]) + struct.pack("<I", 8 + len(body)) + body


if __name__ == "__main__":
    output = Path(__file__).with_name("tiny.swf")
    output.write_bytes(build_swf())
    print(f"wrote {output} ({output.stat().st_size} bytes)")
