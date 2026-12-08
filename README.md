# SlothBoot Studio 1.0.0-preview.1

Experimental Windows drive creator, Rust + egui. **Not a stable or complete v1.0 release.** This preview includes a WD-specific physical drive test and optional Ventoy-based multiboot installation. The custom pre-OS dashboard, full portable OS deployment and controller runtime are not implemented.

## Download and install
[Precompiled Windows releases](https://github.com/slothonpluto/SlothBoot/releases) or [Windows CI artifacts](https://github.com/slothonpluto/SlothBoot/actions). Download SlothBoot-Setup.exe or SlothBoot-Portable.exe from a successful build. No Rust, Visual Studio, API key or separate Ventoy installation is required for end users. The optional Ventoy mode downloads its pinned engine over the internet on each build; Windows 10/11 and compatible graphics drivers are required. Packages are unsigned; clean-machine testing is pending.

## First WD multiboot hardware test
1. Back up the drive. Disconnect other external drives. Keep the executable and local ISO files on the Windows system volume, not the target; do not use cloud placeholders or junctions.
2. Run SlothBoot as administrator from the Windows system drive and select the live WD Game Drive. Its expected size is 2000365289472 bytes; verify serial and disk number.
3. In Layout, use Load WD starter layout (empty profile), then edit as needed: first ISO Library 200 GiB, Portable PC 256 GiB reserved unformatted, My Files uses remaining space as exFAT. Use simple filesystem labels no longer than 11 ASCII characters. The 2 GiB allowance is provisional.
4. In Images, select one or more nonempty ISO files for the first library. Leave Portable PC images empty: full OS deployment is unsupported.
5. Review the layout, enable WD erase mode and optional Install Ventoy multiboot engine. The latter requires exactly one ISO Library as first volume, at least 4 GiB. Click Build and approve the target-specific Yes/No dialog. This erases all existing data on that WD drive. Do not disconnect the drive or close the application while the build runs.
6. The program preflights source paths, lengths, duplicate names, available capacity and SHA-256 hashes, checks disk identity and system protections, downloads the pinned upstream Ventoy 1.1.18 Windows ZIP and verifies its published SHA-256 before running the documented Windows CLI. No USB safety bypass or Secure Boot disable flag is used. It reserves space for additional partitions, verifies the resulting GPT layout, and copies selected ISO files with readback checks. The Ventoy library size is approximate and its volume label stays Ventoy. The temporary engine directory is retained for logs.
7. Inspect Disk Management, check files, reboot using the firmware's one-time USB boot menu, and test a compatible ISO. Secure Boot may require upstream Ventoy key enrollment, depending on hardware; see the official documentation. Stop and report errors or partial completion rather than bypassing safety checks. This mode has not been verified on physical hardware or a boot VM.
8. If Ventoy mode is unchecked, the ISO library is an exFAT file archive only and is not bootable. The storage-only mode supports NTFS, exFAT and FAT32 up to 32 GiB. Non-WD USB disks must be empty; the destructive erase option is WD model/capacity restricted, with live serial/unique-ID checks.

## Known limitations
- No custom bootable SlothBoot GUI yet; experimental boot mode uses upstream Ventoy's menu.
- No automatic full Linux/Windows installation, ARM deployment, persistent live setup, or controller support.
- Physical storage and Ventoy installation must be tested; CI tests logic and script syntax, not an actual USB drive.
- No generic destructive formatting of existing partitions on other disks. No silent overwrite of existing images.
- Local test image builder supports new raw nonbootable GPT images, 3–32 GiB in GUI, with FAT32 or unformatted volumes.
- No in-app updater yet. Successful builds are configured to publish private GitHub prereleases with executable SHA-256 checksums; users must be authorized to access the repository. Release creation is not a claim of hardware validation.

## Developer notes
Build.cmd builds the portable EXE and optionally Inno Setup installer. CI compiles, tests, packages and publishes prereleases. The official Ventoy engine is fetched on demand rather than included in our distributed executables. See [Ventoy Windows CLI](https://www.ventoy.net/en/doc_windows_cli.html), [GPT layout](https://www.ventoy.net/en/doc_disk_layout_gpt.html), [upstream releases](https://github.com/ventoy/Ventoy/releases) and [license](https://www.ventoy.net/en/doc_license.html).
- [Product specification](docs/PRODUCT-SPEC.md)
- [Roadmap](docs/ROADMAP.md)
