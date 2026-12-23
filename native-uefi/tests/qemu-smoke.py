#!/usr/bin/env python3
"""Boot the native picker in OVMF; only disposable virtual FAT image files are written."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import time


def command(*args):
    return subprocess.run(args, check=True, capture_output=True)


def fat_image(file, files):
    unique_dirs = set()
    with open(file, "xb") as handle:
        handle.truncate(128 * 1024 * 1024 + sum(source.stat().st_size for source in files.values()))
    command("mkfs.fat", "-F", "32", str(file))
    for destination, source in files.items():
        dirs = destination.strip("/").split("/")[:-1]
        for i in range(len(dirs)):
            directory = "/".join(dirs[:i + 1])
            if directory not in unique_dirs:
                command("mmd", "-i", str(file), "::/" + directory)
                unique_dirs.add(directory)
        command("mcopy", "-i", str(file), str(source), "::" + destination)


def live_system_started(log_text, iso_bytes):
    return (
        f"loop0: detected capacity change from 0 to {iso_bytes // 512}\n" in log_text
        and "Loaded initrd from LINUX_EFI_INITRD_MEDIA_GUID" in log_text
        and "iso-scan/filename=/SlothBootISO/Ubuntu-Live.iso" in log_text
        and "systemd[1]: systemd " in log_text
        and "running in system mode" in log_text
    )


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--loader", required=True, type=Path)
    p.add_argument("--probe", required=True, type=Path)
    p.add_argument("--ovmf-code", required=True, type=Path)
    p.add_argument("--ovmf-vars", required=True, type=Path)
    p.add_argument("--bios-directory", type=Path)
    p.add_argument("--screenshot", type=Path)
    iso = p.add_mutually_exclusive_group()
    iso.add_argument("--ubuntu-iso", type=Path, help="Optional stock Casper ISO integration test")
    iso.add_argument("--zima-iso", type=Path, help="Optional stock ZimaOS 1.8.1 installer ISO smoke test")
    p.add_argument("--serial-output", type=Path, help="Save serial output for diagnosing integration failures")
    p.add_argument("--live-screenshot", type=Path, help="Refresh a debug screenshot while waiting for Ubuntu")
    args = p.parse_args()

    with tempfile.TemporaryDirectory(prefix="slothboot-test-") as temp:
        work = Path(temp)
        marker = work / "marker"
        marker.write_text("Disposable QEMU test fixture.")
        usb = work / "usb.raw"
        other = work / "other.raw"
        usb_files = {
            "/EFI/BOOT/BOOTX64.EFI": args.loader,
            "/EFI/SlothBoot/Entries/USB Diagnostics.efi": args.probe,
            "/SLOTHBOOT-TEST-VOLUME": marker,
        }
        if args.ubuntu_iso:
            usb_files["/SlothBootISO/Ubuntu-Live.iso"] = args.ubuntu_iso
        if args.zima_iso:
            usb_files["/SlothBootISO/ZimaOS-1.8.1.iso"] = args.zima_iso
        fat_image(usb, usb_files)
        fat_image(other, {
            "/EFI/Microsoft/Boot/bootmgfw.efi": args.probe,
            "/WINDOWS-VOLUME-MARKER": marker,
        })
        vars_file = work / "vars.fd"
        shutil.copy(args.ovmf_vars, vars_file)
        serial = work / "serial.log"
        cmd = ["qemu-system-x86_64", "-machine", "q35,accel=tcg", "-m", "4096" if args.ubuntu_iso or args.zima_iso else "512", "-nic", "none",
               "-display", "none", "-no-reboot", "-serial", "file:" + str(serial),
               "-drive", f"if=pflash,format=raw,readonly=on,file={args.ovmf_code.resolve()}",
               "-drive", f"if=pflash,format=raw,file={vars_file}",
               "-device", "qemu-xhci,id=xhci", "-device", "usb-mouse,bus=xhci.0",
               "-drive", f"file={usb},format=raw,if=none,id=stick,snapshot=on",
               "-device", "usb-storage,bus=xhci.0,drive=stick,bootindex=1",
               "-drive", f"file={other},format=raw,if=none,id=other,snapshot=on",
               "-device", "usb-storage,bus=xhci.0,drive=other,bootindex=2",
               "-qmp", "stdio"]
        if args.bios_directory:
            cmd[1:1] = ["-L", str(args.bios_directory.resolve())]
        with (work / "qemu.log").open("w+") as log:
            vm = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=log)
            try:
                def receive():
                    line = vm.stdout.readline()
                    if not line:
                        log.seek(0)
                        raise RuntimeError(log.read())
                    return json.loads(line)

                def qmp(op, **data):
                    vm.stdin.write((json.dumps({"execute": op, "arguments": data}) + "\n").encode())
                    vm.stdin.flush()
                    while True:
                        result = receive()
                        if "return" in result:
                            return result["return"]
                        if "error" in result:
                            raise RuntimeError(result["error"])

                def screen(name):
                    location = work / name
                    qmp("screendump", filename=str(location))
                    return location

                def key(code):
                    qmp("send-key", keys=[{"type": "qcode", "data": code}])
                    time.sleep(0.15)

                def wait_for_marker(mark):
                    for _ in range(25):
                        time.sleep(0.4)
                        if serial.exists() and mark in serial.read_text(errors="replace"):
                            return
                    raise AssertionError(f"Missing chainload marker: {mark}")

                receive()
                qmp("qmp_capabilities")
                # Check the distinctive accent band and a panel color, rather than
                # letting different OCR/font versions affect keyboard timing.
                for _ in range(24):
                    time.sleep(1)
                    location = screen("menu.ppm")
                    header, width, height, depth, pixels = location.read_bytes().split(None, 4)
                    accent = bytes((88, 245, 170))
                    selected_card = bytes((24, 61, 52))
                    if (
                        header == b"P6" and depth == b"255" and
                        int(width) >= 640 and int(height) >= 400 and
                        pixels[:int(width)*3] == accent * int(width) and
                        pixels.count(selected_card) > 1000
                    ):
                        print("Native graphical picker rendered.", flush=True)
                        if args.screenshot:
                            shutil.copy(location, args.screenshot)
                        break
                else:
                    if args.screenshot:
                        shutil.copy(location, args.screenshot)
                    console = serial.read_text(errors="replace")[-1800:] if serial.exists() else ""
                    raise AssertionError(f"Menu not seen. Firmware: {console!r}")
                key("1")
                key("ret")
                wait_for_marker("SLOTHBOOT_USB_CHAINLOAD_OK")
                time.sleep(2.5)
                key("3" if args.ubuntu_iso or args.zima_iso else "2")
                key("ret")
                wait_for_marker("SLOTHBOOT_OTHER_DEVICE_CHAINLOAD_OK")
                print("EFI application started from the SlothBoot USB and from a second volume.")
                if args.ubuntu_iso:
                    time.sleep(2.5)
                    key("2")
                    key("ret")
                    # A kernel banner alone is not sufficient. After Casper mounts
                    # the full ISO, Ubuntu's live root switches to system-mode PID 1.
                    live_ready = False
                    deadline = time.monotonic() + 260
                    while time.monotonic() < deadline:
                        time.sleep(1)
                        log_text = serial.read_text(errors="replace")
                        if args.live_screenshot:
                            shutil.copy(screen("iso-current.ppm"), args.live_screenshot)
                        if live_system_started(log_text, args.ubuntu_iso.stat().st_size):
                            live_ready = True
                            print("Ubuntu booted from the ISO file on the virtual USB.", flush=True)
                            break
                        if "Unable to find a medium" in log_text or "Kernel panic" in log_text:
                            break
                    else:
                        log_text = serial.read_text(errors="replace")
                    if not live_ready:
                        if args.screenshot:
                            shutil.copy(screen("iso-failure.ppm"), args.screenshot.with_suffix(".failure.ppm"))
                        raise AssertionError(f"Ubuntu live boot not verified: {log_text[-3500:]!r}")
                if args.zima_iso:
                    time.sleep(2.5)
                    key("2")
                    key("ret")
                    deadline = time.monotonic() + 120
                    while time.monotonic() < deadline:
                        time.sleep(1)
                        log_text = serial.read_text(errors="replace")
                        if ("SLOTHBOOT_ZIMA_MEDIA_READY:" in log_text and "(read-only)" in log_text
                                and "starting eudev" in log_text):
                            print("Stock ZimaOS init started with the ISO exposed read-only.", flush=True)
                            break
                        if "SlothBoot ZimaOS:" in log_text or "Kernel panic" in log_text:
                            raise AssertionError(f"ZimaOS boot failed: {log_text[-3500:]!r}")
                    else:
                        raise AssertionError(f"ZimaOS handoff not verified: {log_text[-3500:]!r}")
            finally:
                if args.serial_output and serial.exists():
                    shutil.copy(serial, args.serial_output)
                vm.terminate()
                vm.wait(timeout=8)


if __name__ == "__main__":
    main()
