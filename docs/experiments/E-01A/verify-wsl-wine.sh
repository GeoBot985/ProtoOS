#!/usr/bin/env bash
set -euo pipefail
root="$(git rev-parse --show-toplevel)"
src="$root/docs/experiments/E-01A/minimal_win64.c"
out="$(mktemp -d /tmp/protoos-e01a-wine.XXXXXX)"
prefix="$out/prefix"
printf "Wine: "; wine --version | tee "$out/wine-version.txt"
[[ "$(wine --version)" == wine-11.0 ]]
printf '%s\n' 'void __main(void) {}' > "$out/mingw-no-constructors.c"
x86_64-w64-mingw32-gcc -O1 -fno-stack-protector -nostdlib -Wl,-e,main -Wl,--subsystem,console -o "$out/e01a.exe" "$src" "$out/mingw-no-constructors.c" -lkernel32
x86_64-w64-mingw32-objdump -p "$out/e01a.exe" > "$out/imports.txt"
python3 - "$out/imports.txt" <<'PY'
import re,sys
s=open(sys.argv[1],encoding='utf-8',errors='replace').read()
dlls=re.findall(r'DLL Name: (.+)',s)
funcs=re.findall(r'^\s*[0-9a-fA-F]+\s+[0-9]+\s+([A-Za-z_][A-Za-z0-9_]*)\s*$',s,re.M)
expected={'GetStdHandle','WriteFile','VirtualAlloc','VirtualFree','QueryPerformanceCounter','QueryPerformanceFrequency','ExitProcess'}
assert dlls==['KERNEL32.dll'],f'Unexpected DLL imports: {dlls}'
assert set(funcs)==expected and len(funcs)==len(expected),f'Import mismatch: {funcs}'
print('PE imports PASS:',dlls[0],', '.join(sorted(funcs)))
PY
export WINEPREFIX="$prefix" WINEDEBUG=-all
expected='E-01A: stdout, allocation, timing, exit'
for n in 1 2 3; do
  set +e
  wine "$out/e01a.exe" > "$out/stdout-$n.txt" 2> "$out/stderr-$n.txt"
  rc=$?
  set -e
  normalized="$(tr -d '\r' < "$out/stdout-$n.txt")"
  [[ "$normalized" == "$expected" ]]
  [[ $rc -eq 0 ]]
  printf 'Run %s PASS; exit=%s; stdout=%q\n' "$n" "$rc" "$normalized"
  printf 'Run %s stderr bytes: %s\n' "$n" "$(wc -c < "$out/stderr-$n.txt")"
done
printf 'Artifacts: %s\n' "$out"




