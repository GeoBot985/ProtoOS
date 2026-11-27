import argparse, hashlib, json, struct
from pathlib import Path

def inspect(b):
    def check(off, size):
        if off < 0 or size < 0 or off + size > len(b): raise ValueError('structure extends beyond file')
    def u16(off):
        check(off, 2); return struct.unpack_from('<H', b, off)[0]
    def u32(off):
        check(off, 4); return struct.unpack_from('<I', b, off)[0]
    check(0, 28)
    if b[:2] != b'MZ': raise ValueError('not MZ')
    last, pages, relocs, paragraphs, ss, sp, ip, cs, reloc_off = [u16(i) for i in (2,4,6,8,14,16,20,22,24)]
    if not pages or last > 511: raise ValueError('bad MZ size')
    mz_size = (pages-1)*512+(last or 512)
    check(0, mz_size); check(reloc_off, relocs*4)
    if reloc_off+relocs*4 > paragraphs*16 or paragraphs*16 > mz_size: raise ValueError('invalid MZ relocation/header bounds')
    hits = []
    for pos in range(len(b)-196):
        if b[pos:pos+4] != b'LE\0\0': continue
        obj, count = u32(pos+0x40), u32(pos+0x44)
        if not 0 < count <= 256: continue
        try:
            check(pos+obj, count*24)
            objects = [dict(virtual_size=u32(pos+obj+i*24), base=u32(pos+obj+i*24+4), flags=u32(pos+obj+i*24+8), page_index=u32(pos+obj+i*24+12), page_count=u32(pos+obj+i*24+16)) for i in range(count)]
            entry_obj, entry_off, stack_obj, stack_off = [u32(pos+i) for i in (0x18,0x1c,0x20,0x24)]
            if not (1 <= entry_obj <= count and 1 <= stack_obj <= count and entry_off < objects[entry_obj-1]['virtual_size'] and stack_off <= objects[stack_obj-1]['virtual_size']): continue
            page_count, page_size, fixup_size = u32(pos+0x14),u32(pos+0x28),u32(pos+0x30)
            if not 0 < page_count <= 65536 or page_size != 4096: continue
            check(pos+u32(pos+0x48), page_count*4)
            check(pos+u32(pos+0x68), (page_count+1)*4)
            check(pos+u32(pos+0x68), fixup_size)
            if any(x['page_count'] and (x['page_index'] < 1 or x['page_index']+x['page_count']-1 > page_count) for x in objects): continue
            hits.append(dict(offset=pos, pages=page_count, page_size=page_size, entry_object=entry_obj, entry_offset=entry_off, stack_object=stack_obj, stack_offset=stack_off, object_table_offset=pos+obj, page_map_offset=pos+u32(pos+0x48), fixup_page_offset=pos+u32(pos+0x68), fixup_record_offset=pos+u32(pos+0x6c), fixup_size=fixup_size, data_pages_offset=u32(pos+0x80), objects=objects))
        except ValueError: continue
    return dict(bytes=len(b),sha256=hashlib.sha256(b).hexdigest(),mz=dict(file_bytes=mz_size,header_bytes=paragraphs*16,relocations=relocs,relocation_offset=reloc_off,cs=cs,ip=ip,ss=ss,sp=sp, next_bytes=b[mz_size:mz_size+4].hex()),le_candidates=hits, markers={s.decode('ascii'): [i for i in range(len(b)) if b.startswith(s,i)] for s in (b'DOS/4G',b'DOS4GW',b'DPMI')})

def main():
    p=argparse.ArgumentParser(); p.add_argument('file',type=Path); a=p.parse_args()
    try: print(json.dumps(inspect(a.file.read_bytes()),indent=2))
    except ValueError as e: p.exit(1,str(e)+'\n')
if __name__=='__main__': main()
