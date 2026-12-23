# SlothBoot Native UEFI: Ubuntu and ZimaOS ISO preview

A standalone x64 UEFI boot picker. It draws its own graphical cards and starts a selected EFI application through the firmware. It does not bundle or require Ventoy. It does not change disks, create partitions, or write to UEFI boot variables.

## Try it

Start in a VM. For a hardware test only use a spare FAT32 USB, never the populated WD drive. Copy the packaged `EFI` folder to the USB without replacing any existing `EFI/BOOT/BOOTX64.EFI`. When selecting the USB from a PC's one-time firmware menu, the stock x64 removable-media fallback path is `EFI/BOOT/BOOTX64.EFI`. This preview is unsigned. It is not suitable for a PC that only boots trusted executables; it does not change, bypass, or manage Secure Boot policy. Use a VM for the unsigned preview if your physical firmware would reject it.

In the graphical picker, select a card with arrow keys or the corresponding number, then press Enter. If the firmware exposes a mouse, click a card and then **Boot**. Press **R** to rescan or **Esc** to return from SlothBoot to the firmware. **Page Up** and **Page Down** navigate longer lists. If a graphical firmware console is unavailable, SlothBoot attempts a plain text menu.

- Standard loaders are detected on UEFI-readable partitions: Windows Boot Manager, Ubuntu/Zorin, Fedora, Debian, and systemd-boot. Distro shims are preferred where available. The menu doesn't rewrite any loader, change its configuration, or search unsupported filesystems.
- To add a compatible, trusted x64 UEFI app or Linux Unified Kernel Image, put its `.efi` file in `EFI/SlothBoot/Entries/` on the same USB. Use a short ASCII filename such as `Diagnostics.efi`. Automatic scanning deliberately avoids running arbitrary files on other drives or re-listing the fallback loader.
- The experimental **Linux live ISO** path is limited to Casper-based x64 ISOs with `/casper/vmlinuz` and `/casper/initrd`. It does not emulate a CD, boot Windows or Hiren’s ISOs, install persistent operating systems, or support legacy BIOS, ARM, or Raspberry Pi boot. Preview 8 of the separate Windows builder remains the broader ISO option.

### Try direct Linux ISO boot in a VM

1. Use a disposable virtual FAT32 USB containing the packaged `EFI` folder. Do not attach physical disks.
2. Download a trusted x64 Ubuntu Server 22.04.5 ISO from [Ubuntu](https://releases.ubuntu.com/jammy/) and compare its SHA-256 to the publisher's checksum. Keep the file intact. Copy it to `SlothBootISO/Ubuntu-Live.iso` on the same virtual USB.
3. Boot the virtual USB in x64 UEFI. Select the **Ubuntu-Live** card and press **Enter**. Stop at the installer if you are only testing the boot path.

Use ASCII letters, digits, hyphens, underscores, and dots in ISO filenames. Keep names at 80 characters or less and start with a letter or digit. FAT32 cannot store a file of 4 GiB or more. The ISO path refuses to boot unless firmware explicitly reports Secure Boot inactive; use a test VM with that firmware configuration rather than changing the settings on your everyday PC. SlothBoot does not authenticate an ISO or its initial RAM disk: verify the download before you place it on the boot device.

SlothBoot reads the kernel and initrd from ISO9660, starts the kernel through the [Linux EFI stub](https://docs.kernel.org/arch/x86/boot.html), and passes the ISO path to Casper so it can mount the live system after firmware exits. It does not need Ventoy or GRUB for this path.

### Deploy ZimaOS 1.8.1 from the ISO library

1. Start with a disposable VM with x64 UEFI and separate virtual installer and target disks. Do not attach physical disks.
2. Get the [official ZimaOS 1.8.1 release](https://github.com/IceWhaleTech/ZimaOS/releases/tag/1.8.1) and download `zimaos-x86_64-1.8.1_installer.iso` (not the IMG or RAUC update). Verify the published SHA-256: `f90a1982328bce0579adc448ae075772526f6bf416b534df3a6ee3452fb3eabf`.
3. Copy it intact to `SlothBootISO/` on the same FAT32 volume as SlothBoot. Start the VM from SlothBoot and select the ISO card. The stock ZimaOS installer opens and asks where to install. **Installing erases the selected target.** Do not select a drive containing data.
4. To boot the installed system after installation, disconnect the virtual installer USB and boot the target disk in UEFI mode.

This adapter is scoped to the tested 1.8.1 x64 ISO layout. It checks the source FAT volume and opens the ISO as a read-only Linux loop device so that the stock ZimaOS installer can find its own payload. It takes no install action itself, never chooses a target, and refuses to launch the installer if it cannot protect the source disk. Physical installs are not validated. Do not use the populated WD drive to test this preview.

## Build and smoke test

With stable Rust installed:

```sh
rustup target add x86_64-unknown-uefi
cargo build --manifest-path native-uefi/Cargo.toml --locked --target x86_64-unknown-uefi --release --bins --examples
```

The native binary is `native-uefi/target/x86_64-unknown-uefi/release/slothboot-uefi.efi`. The CI workflow uses QEMU/OVMF, and FAT image tools. It builds two disposable images, verifies the actual menu on screen, then starts a probe on the SlothBoot USB and a probe in the standard loader path on a second device. Those probes verify they were started with the expected device handle. The default fixture does not run Windows or Linux and doesn't validate physical PCs. An optional end-to-end integration test accepts the verified Ubuntu Server 22.04.5 ISO via `--ubuntu-iso`. Use the secure-capable OVMF CODE image with the **unprovisioned** OVMF VARS template for that test. The analogous `--zima-iso` option verifies that the stock installer init starts with the ISO exposed read-only. The smoke tests use only disposable images and have no network; they do not confirm an install target. The small ISO9660 parser tests can run on a host with `rustc --edition=2024 --test native-uefi/src/iso9660.rs -o /tmp/sloth-iso-tests && /tmp/sloth-iso-tests`.
