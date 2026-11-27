import struct
import unittest

from e11_le_probe import FormatError, inspect


def minimal_le() -> bytes:
    data = bytearray(544)
    data[:2] = b"MZ"
    struct.pack_into("<H", data, 2, 128)  # MZ image size is 128 bytes
    struct.pack_into("<H", data, 4, 1)
    struct.pack_into("<H", data, 8, 4)
    struct.pack_into("<I", data, 0x3C, 128)
    h = 128
    data[h:h + 4] = b"LE\0\0"
    struct.pack_into("<HH", data, h + 8, 2, 1)  # 386, OS/2
    vals = {
        0x14: 1, 0x18: 1, 0x1C: 0, 0x20: 1, 0x24: 16,
        0x28: 4096, 0x2C: 16, 0x30: 8, 0x38: 0,
        0x40: 0xC4, 0x44: 1, 0x48: 0xDC, 0x4C: 0,
        0x50: 0, 0x54: 0, 0x58: 0, 0x5C: 0,
        0x60: 0, 0x64: 0, 0x68: 0xE0, 0x6C: 0xE8,
        0x70: 0, 0x74: 0, 0x78: 0, 0x7C: 0,
        0x80: 400, 0x84: 0, 0x88: 0, 0x8C: 0,
        0x98: 0, 0x9C: 0,
    }
    for off, value in vals.items():
        struct.pack_into("<I", data, h + off, value)
    struct.pack_into("<IIIIII", data, h + 0xC4, 16, 0x1000, 5, 1, 1, 0)
    data[h + 0xDC:h + 0xE0] = b"\0\0\1\0"  # physical page 1, valid
    struct.pack_into("<II", data, h + 0xE0, 0, 0)  # no fixups on page 1
    data[400:416] = b"E11-LE-SAMPLE!!!"
    return bytes(data)


class ProbeTests(unittest.TestCase):
    def test_valid_layout_reconstructs_zero_filled_object(self):
        result = inspect(minimal_le())
        self.assertEqual(result["entry"]["file_offset"], 400)
        self.assertEqual(result["entry"]["bytes_hex"], b"E11-LE-SAMPLE!!!".hex())
        self.assertTrue(result["host_reconstruction"]["performed"])
        self.assertFalse(result["host_reconstruction"]["relocations_applied"])

    def test_truncated_input_rejected(self):
        with self.assertRaises(FormatError):
            inspect(minimal_le()[:63])

    def test_out_of_bounds_page_data_rejected(self):
        data = bytearray(minimal_le())
        struct.pack_into("<I", data, 128 + 0x80, 0xFFFF_FFF0)
        with self.assertRaises(FormatError):
            inspect(bytes(data))

    def test_malformed_fixup_page_offsets_rejected(self):
        data = bytearray(minimal_le())
        struct.pack_into("<II", data, 128 + 0xE0, 4, 0)
        with self.assertRaises(FormatError):
            inspect(bytes(data))


if __name__ == "__main__":
    unittest.main()
