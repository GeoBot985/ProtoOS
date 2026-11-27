#!/usr/bin/env python3
"""Independent reference checks for the generated R10 LE specimen."""
from __future__ import annotations
import struct
import sys
import unittest
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent))
from generate_r10_fixture import OUT, main

class FixtureTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        main()
        cls.data = OUT.read_bytes()
        cls.header = struct.unpack_from("<I", cls.data, 0x3C)[0]

    def test_direct_mz_link_and_header(self) -> None:
        h=self.header
        self.assertEqual(self.data[:2],b"MZ")
        self.assertEqual(self.data[h:h+4],b"LE\0\0")
        self.assertEqual(struct.unpack_from("<H",self.data,h+8)[0],2)
        self.assertEqual(struct.unpack_from("<I",self.data,h+0x44)[0],2)

    def test_objects_pages_permissions_and_zero_fill(self) -> None:
        h=self.header; ot=h+struct.unpack_from("<I",self.data,h+0x40)[0]
        a=struct.unpack_from("<IIIIII",self.data,ot); b=struct.unpack_from("<IIIIII",self.data,ot+24)
        self.assertEqual((a[0],a[2],a[3],a[4]),(8192,5,1,2))
        self.assertEqual((b[0],b[2],b[3],b[4]),(8192,3,3,2))
        self.assertEqual(struct.unpack_from("<I",self.data,h+0x18)[0],1)
        self.assertEqual(self.data[-8192:-8184],b"R10-NOEX")
        self.assertEqual(self.data[-8192+16:-8192+20],b"CODE")
        self.assertEqual(self.data[-4096+20:-4096+24],b"DATA")

    def test_independent_runtime_relocations(self) -> None:
        h=self.header; fp=h+struct.unpack_from("<I",self.data,h+0x68)[0]
        fr=h+struct.unpack_from("<I",self.data,h+0x6c)[0]
        self.assertEqual([struct.unpack_from("<I",self.data,fp+i*4)[0] for i in range(5)],[0,9,18,27,27])
        records=[self.data[fr+i*9:fr+(i+1)*9] for i in range(3)]
        self.assertEqual([r[0] for r in records],[7,7,7])
        self.assertEqual([struct.unpack_from("<H",r,2)[0] for r in records],[4094,0xfffe,20])
        self.assertEqual([struct.unpack_from("<I",r,5)[0] for r in records],[8,8,40])
        self.assertEqual((0x40000000+0x10000+8).to_bytes(4,"little"),bytes.fromhex("08000140"))
        self.assertEqual((0x40000000+0x10000+40).to_bytes(4,"little"),bytes.fromhex("28000140"))

if __name__=="__main__":unittest.main(verbosity=2)
