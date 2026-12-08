#!/usr/bin/env bash
set -euo pipefail
export PATH="${HOME}/.cargo/bin:/usr/lib/llvm-18/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
OUT="${M04_ARTIFACT_DIR:-$HOME/.cache/protoos-m04/artifacts/apps}"
mkdir -p "$OUT"
CLANG_VERSION="$(clang --version | head -n1)"
[[ "$CLANG_VERSION" == "Ubuntu clang version 18.1.3 (1ubuntu1)" ]] || { echo "unexpected clang: $CLANG_VERSION" >&2; exit 1; }
RUST_SYSROOT="$(rustc --print sysroot)"
LLD="$RUST_SYSROOT/lib/rustlib/x86_64-unknown-linux-gnu/bin/gcc-ld/ld.lld"
[[ -x "$LLD" ]] || { echo "pinned ld.lld not found: $LLD" >&2; exit 1; }
LLD_VERSION="$("$LLD" --version | head -n1)"
[[ "$LLD_VERSION" == "LLD 23.1.5 "* ]] || { echo "unexpected linker: $LLD_VERSION" >&2; exit 1; }
for app in a1 a2 fault; do
  clang -target x86_64-unknown-none-elf -std=c11 -O2 -ffreestanding -fno-builtin -fno-stack-protector -fno-pic -fno-pie -fno-asynchronous-unwind-tables -fno-unwind-tables -c "$ROOT/apps/$app.c" -o "$OUT/$app.o"
  "$LLD" -m elf_x86_64 -static -nostdlib --build-id=none -z noexecstack -T "$ROOT/apps/linker.ld" -e _start "$OUT/$app.o" -o "$OUT/$app.elf"
done
for app in a1 a2 fault; do
  readelf -h "$OUT/$app.elf" | grep -Eq "Type:[[:space:]]+EXEC"
  readelf -h "$OUT/$app.elf" | grep -Eq "Machine:[[:space:]]+Advanced Micro Devices X86-64"
  ! readelf -l "$OUT/$app.elf" | grep -Eq "INTERP|DYNAMIC"
  readelf -l "$OUT/$app.elf"
done
sha256sum "$OUT"/*.elf
printf "ARTIFACT_DIR=%s\n" "$OUT"
