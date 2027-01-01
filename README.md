# SlothBoot Studio — 1.0 preview 8
Clean source-tree rebuild of the Windows-first Rust drive creator. This is an experimental release, not a complete or hardware-validated v1.0.

## Native SlothBoot · Green dot matrix

The [native x64 UEFI picker](native-boot/README.md) shows the EFI loaders your firmware can read. Use the arrow keys to select one and inspect its volume and path. Press Enter to start it.

![SlothBoot boot menu with Ubuntu and Zorin highlighted in green](native-boot/preview/SlothBoot-Green.png)

[Open the offline preview file](native-boot/preview/SlothBoot-Preview.html) and choose **Download raw file**. Open the saved HTML in a browser to try the tabs and six sample entries with touch or a keyboard. The demo cannot start an OS.

The [native build workflow](https://github.com/slothonpluto/SlothBoot/actions/workflows/native-boot.yml) packages the unsigned EFI application and preview after testing. Try it first in an isolated UEFI virtual machine. The Studio installer below still uses the Preview 8 Ventoy menu.

## Download
Use [GitHub Releases](https://github.com/slothonpluto/SlothBoot/releases) for successful precompiled builds. Portable and installer EXEs are packaged by CI. No API key, Rust compiler or separate development-tool installation is needed by end users. The repository is public. Unsigned builds require manual installation. SlothBoot checks for updates on every normal startup; unattended installation is available only for releases signed by the configured trusted publisher.

## What works in source
- Green dot-matrix GUI, customizable accent, editable volume layout, profile import/export, and read-only Windows drive detection.
- GPT test-image creation, FAT32 formatting, and internal readback.
- Experimental physical storage creation (empty USB, or separately confirmed WD-only erase test). NTFS, exFAT, FAT32 up to 32 GiB, and unformatted reservation.
- ISO archive copying and SHA-256 verification; optional Ventoy-based multiboot mode for a blank USB or a separately confirmed WD rebuild, using pinned upstream Ventoy 1.1.18 downloaded on demand. The CLI and archive checksum are documented upstream; integration has not been hardware-tested.
- USB firmware boot opens a SlothBoot-themed menu powered by Ventoy. The Windows app previews the assigned ISO filenames.

## Hardware testing
See [test checklist](docs/TESTING.md). Physical writes are experimental; the application does not erase a disk without a target-specific Yes/No confirmation and a separate WD erase toggle. No destructive operation runs during CI. No persistent portable OS deployment, ARM deployment, or controller support. The custom theme runs on Ventoy; it is not a separate bootloader.

## Source layout
- src/main.rs: application entrypoint
- src/app.rs: desktop UI
- src/model.rs: profile and disk types
- src/planner.rs: partition sizing and tests
- src/discovery.rs: read-only device detection
- src/storage.rs: validated physical build plan and execution
- src/storage_builder.ps1: guarded Windows backend
- src/disk_image.rs: file-only GPT/FAT32 builder
- .github/workflows/windows-build.yml: automated test, build, package and prerelease
- Build.cmd / SlothBoot.iss: local developer packaging

See [product specification](docs/PRODUCT-SPEC.md) and [roadmap](docs/ROADMAP.md). Prior source is retained in Git history and the archive/pre-clean-rebuild branch.

## Preview 3: image assignment fix
If Review reports Portable PC images are blocking the build, click Move Portable ISOs to ISO Library. This changes profile assignments only, does not delete source files or change sizes, and leaves non-ISO files for manual review. Full portable OS installation is not implemented. New image browsing is enabled only for ISO Library.

## Preview 4: Windows permissions
The executable requests administrator privileges through its embedded Windows manifest at startup. Approve the UAC prompt; physical disk operations require elevation. The installer remains per-user and launches the application through the Windows shell. If you decline elevation, SlothBoot cannot start. The automatic prompt is pending CI and Windows launch verification.

## Preview 5: startup updates and storage diagnostics
SlothBoot automatically checks published public GitHub preview releases on launch. No token is used. Builds embed the CI run number and the checker only offers higher-numbered complete releases with portable, setup and checksum assets. While a build is active the update download link is disabled. Unsigned executables are not silently installed by the elevated application; click Get update to open the release and install manually. Secure unattended installation requires a trusted signing and update-verification setup. The repository must be publicly readable for the anonymous check. Multi-partition diagnostics now identify the failing stage and verified volumes; formatting and boot success still require hardware testing.

## Preview 6: complete WD layout and storage readback
The WD preset now reserves 200 GiB for ISOs, 256 GiB each for Windows and Zorin, 64 GiB for Pi OS, and the remaining allocatable space for exFAT files. Windows, Zorin and Pi partitions are unformatted reservations only. The Windows backend now checks required Storage cmdlet parameters before writing, waits for partition metadata without repeating destructive operations, and verifies every requested partition at the end. Hardware and boot validation still required. No portable OS or ARM deployment in this preview.

## Preview 7: installer and startup updates
Install once using Setup to the standard protected Program Files directory. If upgrading from the old per-user preview, uninstall the old copy and install the new setup manually; profiles saved separately remain untouched. Portable copies still check for updates but cannot self-install. Setup never forcibly closes a running disk tool. Normal launches check releases before enabling disk operations. When the app has a pinned trusted publisher certificate, the updater can download a newer installer, verify SHA-256 and Authenticode, wait for the app to exit, acquire its exclusive installation lock, run setup silently, verify the new executable, and restart. Failed updates attempt to restore the previous application binary and skip one check on relaunch; this is not a full system/installer rollback. Unsigned releases cannot be auto-installed. Hardware validation and actual signed-update end-to-end validation are outstanding.

## Preview 8: USB boot menu (hardware test required)

The Windows app now builds a branded SlothBoot menu with the Ventoy boot engine. A normal storage build does not install it. The menu lists supported boot images on the USB's `ISO` folder, with no automatic boot timeout. Windows setup, Linux live and recovery images are booted as images, not deployed as persistent desktop operating systems.

1. Leave your existing WD drive unplugged for the first test. Plug in a disposable **blank USB with no partitions**, ideally 16 GiB or larger.
2. Select that USB in SlothBoot, load **Load blank USB boot layout**, then add a trusted local ISO under **Images**. Use a source on your Windows system drive.
3. In **Review**, select **Install SlothBoot USB menu** and **Build Bootable USB (Test)**. Review the drive identity before confirming. Do not enable WD erase mode for this test.
4. Once the build reports verified menu files, use your PC's one-time UEFI boot picker to select the USB. Select an ISO with the arrow keys, press Enter, and verify it reaches its setup, live or recovery screen. Do not proceed with an OS install during this test.

An existing data-only WD layout is not converted in place. To rebuild it with Ventoy under SlothBoot, first back up its files: the separate WD erase mode is destructive. The Windows, Zorin and Raspberry Pi placeholders are not boot targets. Secure Boot support depends on firmware configuration; consult [Ventoy's Secure Boot guide](https://www.ventoy.net/en/doc_secure.html) if the USB is rejected. Do not skip mandatory checks or disable Secure Boot just to get through a test.
