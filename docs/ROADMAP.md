# Development roadmap and resume point

## v0.2 — Previous successful Windows CI prototype
Rust egui GUI with real dot-matrix logo/capacity, custom accent, dynamic volume editor, source image paths, profile import/export, read-only Windows disk discovery and boot menu preview. Windows portable and installer packaging via GitHub Actions. Static CRT linkage configured; clean Windows testing pending. No physical writes.

## v0.3 alpha — In progress
Added raw GPT test image creation with FAT32/unformatted partitions and internal verification, with no existing-file overwrite. Desktop boot preview now supports keyboard/mouse selection. New CI and external image validation pending. The raw .img is not a VHDX or bootable drive; physical provisioning is disabled.

## Next: v0.3 — Safe provisioning
1. Confirm latest CI result, download portable and setup artifacts, test both on clean Windows 10/11 without dev tools.
2. Validate UI against approved design; test resize, custom colors, partition editing and profile roundtrip.
3. Split planning and disk discovery into testable modules. Model logical volumes separately from physical partitions, using bytes and sector alignment.
4. Implement preflight validation: target identity, system/boot disk exclusions, source-image location, size and architecture, confirmation plan.
5. Implement a dry-run provisioning plan, then test a disposable VHD/VHDX backend with automated checks. Do not enable physical formatting until safety tests pass.
6. Implement supported storage partition formatting, verification and error handling.

## Later milestones
- v0.4: bundled multiboot integration, compatibility checks and ISO library.
- v0.5: actual bootable custom dashboard, keyboard/mouse, menu generation, handoff tests.
- v0.6: OS-specific full portable installations and persistence.
- v0.7: ARM native/emulated modes and controller navigation.
- v1.0: integrated tested release, licensing, documentation, compatibility matrix, packaging and recovery.

## Release checklist
Build and test on Windows CI; verify both executables on clean Windows; review unsigned binary warnings; test disposable virtual disks before hardware; document supported images and hardware; publish versioned artifacts only after validation. Tagged builds are configured to publish releases, but no release is assumed to exist until verified.

## Resume
Start with GitHub Actions and the latest commit. Do not start from scratch or remove the dynamic partition editor. Preserve the dot-matrix UI and user-configurable accent. User wants only the application and local OS images, no separate tool installs. Current blocker: provisioning/boot features are not implemented.
