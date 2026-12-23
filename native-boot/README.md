# SlothBoot native boot manager (0.1 experimental)

This is SlothBoot's own independent x64 UEFI boot application, not a Ventoy theme or fork. It uses standard UEFI firmware protocols and EDK II headers at build time. It discovers supported EFI loaders on firmware-visible partitions, displays their filesystem index and exact path, and starts a selected loader using LoadImage and StartImage. It does not change boot order, install operating systems, format drives, or write NVRAM. No automatic selection is made. The removable fallback path on SlothBoot's own partition is skipped to prevent self-launch.

## Controls
- Up / Down: select an entry (list scrolls in pages).
- Enter: hand off to the selected loader.
- R: rescan available EFI filesystems.
- Escape: return to firmware.
- An EFI application returning or a handoff being refused is reported with its firmware status code.

## Test in an isolated VM first
Run the Native UEFI boot manager workflow. Only a successful compilation, PE-header verification and QEMU handoff test produces the artifact. The artifact contains an unsigned x64 EFI application and SHA-256 checksum, not an installer.
Use an isolated x64 UEFI test VM with an empty FAT filesystem and copy its EFI folder to that test volume; do not overwrite an existing bootloader. Supply a compatible, trusted EFI application at EFI/SlothBoot/OS.EFI on that volume, or attach a separately prepared test OS drive with a recognizable loader. Select SlothBoot from the firmware boot picker. The workflow's test payload is for QEMU only and is not included in the artifact.

## Scope today
The named Windows/Linux candidates only appear when the corresponding loader file exists. Displayed volumes are firmware filesystem indices, not Windows disk numbers. Compatible, correctly installed OS loaders may be started; the presence of a file alone does not establish boot compatibility. The firmware's Secure Boot policy remains in effect. This prototype is unsigned and not intended for Secure Boot production systems; signing and trust enrollment need an explicit supported design.

No general ISO mounting/emulation, BIOS boot, ARM/Pi boot, NTFS/exFAT firmware driver, persistence, OS deployment, graphical/mouse/gamepad input or automatic drive installation is implemented. Existing Windows Studio's Ventoy-backed preview remains an optional legacy test path while the native engine is developed. Do not erase the WD drive for this prototype.

## Roadmap
1. Expand EFI discovery and device identification; add graphical GOP rendering and explicit boot-source groups.
2. Add a read-only ISO filesystem reader and verified platform-specific boot adapters. Windows/Linux images need different handoff strategies; support only tested formats.
3. Add safe USB creation with an EFI system partition and ISO/data library; integrate with Windows Studio when native functionality has been tested.
4. Add supported signing, VM matrix, real-hardware testing and recovery.
