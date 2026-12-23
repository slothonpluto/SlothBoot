#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
includes="${1:?Pass path to EDK II MdePkg/Include}"
out="${2:-out}"
mkdir -p "$out"
build() {
  clang --target=x86_64-pc-windows-msvc -ffreestanding -fshort-wchar -fno-stack-protector \
    -fno-builtin -mno-red-zone -O2 -Wall -Wextra -I "$includes" -I "$includes/X64" \
    -c "$1" -o "$out/$2.obj"
  lld-link /subsystem:efi_application /entry:efi_main /nodefaultlib /machine:x64 \
    /out:"$out/$2.efi" "$out/$2.obj"
}
build main.c BOOTX64
build hand-off-test.c hand-off-test
python3 - "$out/BOOTX64.efi" "$out/hand-off-test.efi" <<'PY'
import struct, sys
for path in sys.argv[1:]:
    with open(path, 'rb') as f:
        data=f.read()
    assert data[:2] == b'MZ'
    p=struct.unpack_from('<I',data,0x3c)[0]
    assert data[p:p+4] == b'PE\0\0'
    assert struct.unpack_from('<H',data,p+4)[0] == 0x8664
    assert struct.unpack_from('<H',data,p+24)[0] == 0x20b
    assert struct.unpack_from('<H',data,p+24+68)[0] == 10
    print(path, 'verified x64 EFI application')
PY
