# SlothBoot Native UEFI 0.1

A standalone x64 UEFI boot picker. It draws its own graphical cards and starts a selected EFI application through the firmware. It does not bundle or require Ventoy. It does not change disks, create partitions, or write to UEFI boot variables.

## Try it

Start in a VM. For a hardware test only use a spare FAT32 USB, never the populated WD drive. Copy the packaged `EFI` folder to the USB without replacing any existing `EFI/BOOT/BOOTX64.EFI`. When selecting the USB from a PC's one-time firmware menu, the stock x64 removable-media fallback path is `EFI/BOOT/BOOTX64.EFI`. This preview is unsigned. It is not suitable for a PC that only boots trusted executables; it does not change, bypass, or manage Secure Boot policy. Use a VM for the unsigned preview if your physical firmware would reject it.

In the graphical picker, select a card with arrow keys or the corresponding number, then press Enter. If the firmware exposes a mouse, click a card and then **Boot**. Press **R** to rescan or **Esc** to return from SlothBoot to the firmware. **Page Up** and **Page Down** navigate longer lists. If a graphical firmware console is unavailable, SlothBoot attempts a plain text menu.

- Standard loaders are detected on UEFI-readable partitions: Windows Boot Manager, Ubuntu/Zorin, Fedora, Debian, and systemd-boot. Distro shims are preferred where available. The menu doesn't rewrite any loader, change its configuration, or search unsupported filesystems.
- To add a compatible, trusted x64 UEFI app or Linux Unified Kernel Image, put its `.efi` file in `EFI/SlothBoot/Entries/` on the same USB. Use a short ASCII filename such as `Diagnostics.efi`. Automatic scanning deliberately avoids running arbitrary files on other drives or re-listing the fallback loader.
- This preview does not boot arbitrary ISO files, emulate a virtual CD, install persistent operating systems, or support legacy BIOS, ARM, or Raspberry Pi boot. It is not a drop-in Ventoy replacement yet. Preview 8 of the separate Windows builder remains the interim ISO option.

## Build and smoke test

With stable Rust installed:

```sh
rustup target add x86_64-unknown-uefi
cargo build --manifest-path native-uefi/Cargo.toml --locked --target x86_64-unknown-uefi --release --bins --examples
```

The native binary is `native-uefi/target/x86_64-unknown-uefi/release/slothboot-uefi.efi`. The CI workflow uses QEMU/OVMF, FAT image tools and Tesseract. It builds two disposable images, verifies the actual menu on screen, then starts a probe on the SlothBoot USB and a probe in the standard loader path on a second device. Those probes verify they were started with the expected device handle. The fixture does not run Windows or Linux and doesn't validate boot on physical PCs.
