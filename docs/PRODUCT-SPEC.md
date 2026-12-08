# SlothBoot product specification

## Goal
One Windows application to build a customizable bootable drive using local ISO and disk images. No Rust, Visual Studio, Inno Setup, or separately installed boot tools for end users. Distribute a portable EXE and a normal setup EXE. Windows 10/11 x64 first; other host platforms are future work.

## User workflow
Select a physical drive; add, remove, rename, reorder and resize user-defined volumes; assign a purpose and source images; customize the boot dashboard; preview the exact physical layout; validate; explicitly authorize erasure; build and verify. No fixed OS or fixed user partition layout. Allow multiple portable desktops, data volumes and ISO collections where supported. Support fixed sizes and remaining-space allocations. Separate user-facing names from filesystem labels and persistent internal IDs.

## Partition purposes
- ISO library: supported multiboot images, initially via Ventoy integration.
- Portable PC: full persistent OS installation via OS-specific deployment modules (Linux Mint, Zorin, other supported distributions; Windows optional).
- File storage: user-selected supported filesystem, exFAT default.
- Persistent live OS: supported live-image persistence mechanism.
- ARM environment: architecture-specific native Raspberry Pi boot where compatible, or QEMU emulation on x86; do not assume an ARM image can boot on x86.
- Recovery tools: supported diagnostic images.
- Custom: advanced filesystem and layout settings within validated constraints.

A logical volume may require multiple physical partitions. The system-managed boot infrastructure is sized by the engine. The current 2 GiB allowance is a planning placeholder, not a finalized layout. An arbitrary ISO cannot be automatically installed as a full OS without a compatible module. Validate compatibility and report unsupported modes before any destructive operation.

## Visual identity
Original Nothing-inspired modern GUI, not a clone: OLED black, rounded panels, real dot-matrix headings and capacity digits, readable body text, segmented allocation bars, green #39FF78 default, selectable arbitrary RGB accent, optional animations and subtle glow. Apply theme to Studio and boot dashboard, save settings on the drive. Boot menu uses user-chosen titles, only presents valid boot targets, and supports configurable ordering/default/countdown. Keyboard, mouse and wired Xbox/generic controller first; other controllers and Bluetooth later. Include keyboard fallback.

## Safety requirements
No raw disk writes until independently tested on disposable virtual media. Block active OS, boot and system disks; identify target by stable device identity, size and serial where available; recheck immediately before writes; reject source images stored on target; show destructive plan and require explicit target-specific confirmation. Validate sector alignment, filesystem/partition constraints, image sizes, architecture and space. Log actions, handle interruptions, verify final layout and files. Never silently overwrite a different drive. Non-destructive edits only when supported and tested; no universal compatibility claims.

## Architecture
Rust/egui desktop; separate pure planning, Windows provisioning, image analysis and deployment modules; lightweight Linux/Rust graphical boot environment (SDL3 candidate) with a UEFI fallback; investigate Ventoy integration, GRUB/UEFI handoff and QEMU. Booting from the graphical environment may require controlled reboot; Secure Boot and hardware compatibility remain open engineering questions. Audit licenses and redistribution requirements for bundled third-party components before shipping. Use verified upstream artifacts and checksums.
