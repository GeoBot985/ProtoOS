from __future__ import annotations

import hashlib
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from le_image_layout import build_load_plan


def main() -> None:
    out = Path(__file__).with_name("gui15_le_two_object.bin")
    data = out.read_bytes()
    # Independent fixture-writer checks: every declared table/payload fits the
    # emitted bytes; this code does not call the production parser.
    h = 64
    num_pages = int.from_bytes(data[h + 0x14:h + 0x18], "little")
    obj_off = int.from_bytes(data[h + 0x40:h + 0x44], "little")
    obj_count = int.from_bytes(data[h + 0x44:h + 0x48], "little")
    map_off = int.from_bytes(data[h + 0x48:h + 0x4C], "little")
    fixpage = int.from_bytes(data[h + 0x68:h + 0x6C], "little")
    data_pages = int.from_bytes(data[h + 0x80:h + 0x84], "little")
    page_size = int.from_bytes(data[h + 0x28:h + 0x2C], "little")
    last_page = int.from_bytes(data[h + 0x2C:h + 0x30], "little")
    assert h + 0xC4 <= len(data)
    assert h + obj_off + obj_count * 24 <= len(data)
    assert h + map_off + num_pages * 4 <= len(data)
    assert h + fixpage + (num_pages + 1) * 4 <= len(data)
    entries = [data[h + map_off + i * 4:h + map_off + i * 4 + 4] for i in range(num_pages)]
    file_pages = [int.from_bytes(row[:3], "big") for row in entries if row[3] == 0]
    max_file_page = max(file_pages, default=0)
    assert data_pages + (max_file_page - 1) * page_size + last_page == len(data)
    assert hashlib.sha256(data).hexdigest()
    plan = build_load_plan(data, out.name)
    assert plan["status"] == "VALID_SUPPORTED_LAYOUT"
    print(json.dumps({"fixture": out.name, "size_bytes": len(data),
                      "sha256": hashlib.sha256(data).hexdigest(),
                      "independent_bounds": "PASS", "production_status": plan["status"]}, sort_keys=True))


if __name__ == "__main__":
    main()
