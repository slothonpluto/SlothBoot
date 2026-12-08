# SlothBoot Studio 0.3.0-alpha.1 — Dot Matrix Edition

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

## Limitations
The previous 0.2 Windows CI build passed and produced both packages; this alpha needs its own CI and clean-machine tests. Real formatting, bootloader installation, ARM deployment and controller runtime remain disabled/unimplemented. No physical disk writes. The boot screen is a preview. Dot-matrix rendering is currently limited to the logo and numeric capacity. This version does not include an animated mascot or custom executable icon.
