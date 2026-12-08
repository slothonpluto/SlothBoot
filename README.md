# SlothBoot Studio 0.3.0-alpha.4 — Dot Matrix Edition

Windows Rust source update. The logo and capacity are drawn as actual 5x7 grids of circles; the UI uses dark rounded surfaces, larger controls, and the existing editable accent color. Profile import/export is supported; compatibility with earlier profiles requires testing.

## Project documentation
- [Product specification](docs/PRODUCT-SPEC.md)
- [Development roadmap and resume point](docs/ROADMAP.md)
- [Windows build status](https://github.com/slothonpluto/SlothBoot/actions)

## Install and run (end users)
Download SlothBoot-Setup.exe from a successful GitHub build or release and run the installation wizard. Alternatively, run SlothBoot-Portable.exe directly. Rust, Visual Studio and Inno Setup are build-machine tools only; end users should not need them. Windows MSVC builds are configured for static CRT linkage. Windows 10/11 and compatible graphics drivers are still required. Standalone operation on a clean Windows system has not yet been verified. Packages are unsigned.

## Build and package (developers only)
1. On Windows, install Rust and the Visual Studio C++ build tools if not already installed.
2. For the optional setup installer, install Inno Setup 6 (https://jrsoftware.org/isinfo.php).
3. Double-click Build.cmd. It runs the tests, builds release, copies the portable EXE to dist, and invokes Inno Setup if present.
4. Outputs: dist/SlothBoot-Portable.exe and (with Inno Setup) dist/SlothBoot-Setup.exe.

Portable means no installer is required; the Windows runtime and graphics support are still required. Profiles are saved to locations the user chooses. The installer is per-user and includes Start menu and optional desktop shortcuts plus uninstall support. Packages are unsigned.

## Experimental test disk image
The 0.3 alpha adds a file-only GPT builder, using 512-byte sectors and 1 MiB alignment, with FAT32 formatting and readback checks. In Layout choose Simulated drive and set 3–32 GiB, add Storage or Custom volumes, and choose FAT32 or Unformatted. In Review choose Create New Test Image and save a new .img path. The file may require its full capacity on the host. Existing files are refused. Incomplete new files can remain on failure. The provisional 2 GiB allowance is left unallocated; no boot partition is installed. No raw physical disks are written. This image is not bootable. Automated tests cover allocation, invalid layouts, creating and reopening a FAT32 image and refusing an existing output. New CI results and independent image inspection are pending.

The boot preview now includes keyboard up/down and mouse selection with a selected-entry details panel. It is not a pre-OS runtime.

## Experimental physical storage builder
Select a detected empty USB disk, configure 1–16 storage/custom volumes with NTFS, exFAT or FAT32 (FAT32 limited to 32 GiB), use labels of at most 11 ASCII characters, and open Review. Run as administrator. Read the target details and click Create Storage Partitions and confirm the Yes/No disk and layout dialog. The backend rechecks disk identity, size, system flags and absence of existing partitions, initializes GPT if RAW, creates and formats new partitions, and verifies the filesystem. The default mode refuses existing partitions. A separate WD-only erase test can clear existing partitions after explicit authorization. It may leave new partitions after an interruption. This is experimental, not bootable, and has not been tested on physical hardware. Back up data and use a disposable empty USB drive for the first hardware test. For the WD-specific test, use the instructions below; never bypass a safety rejection.

## WD hardware test (alpha.4)
The opt-in erase mode is restricted to a USB disk reporting WD Game Drive and exactly 2000365289472 bytes, with nonempty serial and unique ID. The current runtime device identity is checked again before clearing, initializing and creating partitions. System/boot and active pagefile disks are rejected. The matching model and capacity alone are not proof of a particular serial number: disconnect other external disks and check the live target before confirming.
1. Run the new portable EXE from the Windows system drive as administrator. Select the WD Game Drive.
2. Create three File Storage volumes: TEST_NTFS 16 GiB NTFS, TEST_FAT32 8 GiB FAT32, and TEST_DATA exFAT using remaining space.
3. In Review enable the WD erase test, verify the disk number and capacity, and click Erase WD and Build Storage, and approve the Yes/No dialog after reviewing the disk identity and layout. All existing partitions and files on the selected WD disk will be lost.
4. Do not unplug the disk or close the app while it runs.
5. Verify in Windows Disk Management, and copy/read/delete a test file on each new volume. Record any error; do not bypass a safety rejection or blindly repeat after a partial failure. The 2 GiB allowance and any sub-GiB remainder stay unallocated. No bootloader is installed.
Windows CI tests planning logic and script syntax; no physical erase has been executed or verified by the author. This build is experimental and not a complete bootable-drive creator.

## Mixed-layout preparation
In WD erase mode, a Portable PC partition without assigned images can be created as unformatted reserved space alongside formatted storage partitions. It does not contain an OS, cannot boot, and is not assigned a drive letter by SlothBoot. Remove assigned image paths before this test; no image deployment is attempted. The final native Yes/No confirmation replaces manual typing, and shows the target serial, capacity, filesystem and planned sizes. The underlying checks and separate erase toggle remain.

## Limitations
The previous 0.2 Windows CI build passed and produced both packages; this alpha needs its own CI and clean-machine tests. General-purpose existing-partition erasure, bootloader installation, ARM deployment and controller runtime remain disabled/unimplemented. Physical writes are restricted to experimental empty USB storage creation and the opt-in WD-specific erase test. The boot screen is a preview. Dot-matrix rendering is currently limited to the logo and numeric capacity. This version does not include an animated mascot or custom executable icon.
