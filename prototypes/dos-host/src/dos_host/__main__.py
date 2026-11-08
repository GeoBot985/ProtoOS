from __future__ import annotations

import argparse
import sys

from .runner import DosExecutionError, run_com


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(prog="dos-host")
    subparsers = parser.add_subparsers(dest="command", required=True)
    run_parser = subparsers.add_parser("run", help="execute a .COM guest")
    run_parser.add_argument("image")
    args = parser.parse_args(argv)
    try:
        result = run_com(args.image)
    except (DosExecutionError, OSError, ValueError) as exc:
        print(f"dos-host: {exc}", file=sys.stderr)
        return 2
    return result.exit_code


if __name__ == "__main__":
    raise SystemExit(main())
