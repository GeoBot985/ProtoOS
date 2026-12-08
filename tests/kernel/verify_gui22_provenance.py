#!/usr/bin/env python3
"""Validate a retained GUI-22 execution provenance manifest offline."""
import argparse
import json
from pathlib import Path
from verify_gui22_desktop_lifecycle import validate_execution_manifest


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('manifest', type=Path)
    parser.add_argument('--source-sha', required=True)
    parser.add_argument('--source-tree', required=True)
    parser.add_argument('--mode', default='gui22-desktop')
    args = parser.parse_args()
    try:
        manifest = json.loads(args.manifest.read_text(encoding='utf-8'))
        validate_execution_manifest(manifest, args.source_sha, args.source_tree, args.mode, base=args.manifest.resolve().parent)
    except (OSError, ValueError, KeyError, TypeError) as error:
        parser.exit(1, f'provenance validation failed: {error}\n')
    print('provenance validation passed')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
