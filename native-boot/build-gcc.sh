#!/usr/bin/env bash
# Linux x86-64 alternative to the project's existing clang / lld-link workflow.
set -euo pipefail
include="$(realpath "${1:?Pass path to EDK II MdePkg/Include}")"
cd "$(dirname "$0")"
out="${2:-out}"
mkdir -p "$out"
headers=(-I "$include" -I "$include/X64")
gcc -std=c11 -ffreestanding -fshort-wchar -fno-stack-protector -fno-builtin \
    -mno-red-zone -mabi=ms -maccumulate-outgoing-args -O2 -Wall -Wextra -Werror \
    "${headers[@]}" -fno-asynchronous-unwind-tables -fno-ident -fpie -c main.c -o "$out/menu.o"
ld -mi386pep -e efi_main --subsystem 10 --image-base 0x10000000 --enable-reloc-section \
    --no-insert-timestamp -s -o "$out/BOOTX64.efi" "$out/menu.o"
# Only build the firmware file above. These next two binaries are local host tools.
gcc -std=c11 -O2 -Wall -Wextra -Werror -fshort-wchar "${headers[@]}" menu-test.c -o "$out/menu-test"
gcc -std=c11 -O2 -Wall -Wextra -Werror -fshort-wchar "${headers[@]}" preview.c -o "$out/preview"
"$out/menu-test"
"$out/preview" > "$out/preview.ppm"
