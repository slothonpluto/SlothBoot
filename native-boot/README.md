# SlothBoot 0.2 · Green dot matrix

This experimental x64 UEFI picker uses the firmware graphics output protocol to draw a keyboard-driven boot menu. It keeps the current display mode. If graphics are unavailable, the display is below 800 × 600, or a frame cannot be drawn, the original console picker takes over. The text view has no tabs.

![The green UEFI boot menu with sample entries](preview/SlothBoot-Green.png)

Download [SlothBoot-Preview.html](preview/SlothBoot-Preview.html) and open it locally to simulate a boot. The six entries are examples. On a phone, tap the rows or use the on-screen keys. Choose **Empty list** to try the no-loader screen.

## Controls

| Key | Action |
| --- | --- |
| Left or Right | Switch among Main, Boot, Details, Help and Exit |
| Up or Down | Highlight a loader on the Boot tab |
| Page Up or Page Down | Move six entries at a time |
| Home or End | Jump to the first or last entry |
| Enter | Start the highlighted loader from Boot, return to Boot from an information tab, or leave SlothBoot from Exit |
| F1 | Open Help or return to Boot |
| R | Rescan and return to the first result |
| Esc | Return control to firmware |

The highlight alone never starts a loader. Details shows the firmware filesystem index, the source, and the loader path. Scan order determines volume numbers. The path line shows a status code if a loader returns or firmware refuses the request. Move the selection to clear the status.

## Scope

The picker scans for the project's existing Windows, Ubuntu or Zorin, Fedora, Debian, openSUSE and systemd-boot EFI paths, the custom path `EFI/SlothBoot/OS.EFI` and the removable fallback on other volumes. It skips its own removable fallback. A listed file still needs a working, compatible loader and any companion files. The picker opens files read-only, leaves boot order unchanged and asks firmware to load the selected EFI application. A program you launch has its own behavior.

This edition targets the native C boot manager. It has no ISO mounting, drive formatting, legacy BIOS, ARM, touchscreen, mouse or gamepad support. The phone controls belong to the separate HTML demonstration.

## Build and test

Use the MdePkg/Include directory from EDK II tag `edk2-stable202408.01`. Run these commands from the parent of `native-boot`. Supply the actual EDK II path.

On x86-64 Linux with GCC and GNU binutils supporting i386pep, build the preview and run its host tests.

```sh
bash native-boot/build-gcc.sh /path/to/edk2/MdePkg/Include
```

This produces `native-boot/out/BOOTX64.efi`, the host test, and a PPM render. The host-only program `native-boot/out/preview` accepts width, height, tab index, selected index, and sample count. Both indices start at zero. The preview entries live only in this tool.

To regenerate the PNG and HTML after the GCC build, run these commands from the repository root with Node.js and ImageMagick installed.

```sh
node native-boot/preview-source/make-preview.js
node native-boot/preview-source/offline-test.js
```

The existing Clang and LLD build also compiles the VM probe. With QEMU and OVMF installed on an isolated test host, run the existing smoke test.

```sh
bash native-boot/build.sh /path/to/edk2/MdePkg/Include
python3 native-boot/smoke.py
```

The smoke test uses a disposable virtual filesystem and a VM-only EFI test application. It checks the handoff after Enter. Keep that probe in the VM.

## Trying the unsigned build

Start with an isolated x64 UEFI VM and a new, empty FAT32 test volume. Keep physical disks detached. Place the packaged `EFI` directory at the test volume root. Add a trusted x64 EFI application at `EFI/SlothBoot/OS.EFI` if you want a selectable entry. With only SlothBoot present, an empty list is expected. Use a VM configured for unsigned test applications. Leave the trust settings and existing boot files on your regular PC alone.
