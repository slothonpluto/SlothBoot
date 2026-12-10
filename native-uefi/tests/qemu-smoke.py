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
        handle.truncate(128 * 1024 * 1024)
    command("mkfs.fat", "-F", "32", str(file))
    for destination, source in files.items():
        dirs = destination.strip("/").split("/")[:-1]
        for i in range(len(dirs)):
            directory = "/".join(dirs[:i + 1])
            if directory not in unique_dirs:
                command("mmd", "-i", str(file), "::/" + directory)
                unique_dirs.add(directory)
        command("mcopy", "-i", str(file), str(source), "::" + destination)


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--loader", required=True, type=Path)
    p.add_argument("--probe", required=True, type=Path)
    p.add_argument("--ovmf-code", required=True, type=Path)
    p.add_argument("--ovmf-vars", required=True, type=Path)
    p.add_argument("--bios-directory", type=Path)
    p.add_argument("--screenshot", type=Path)
    args = p.parse_args()

    with tempfile.TemporaryDirectory(prefix="slothboot-test-") as temp:
        work = Path(temp)
        marker = work / "marker"
        marker.write_text("Disposable QEMU test fixture.")
        usb = work / "usb.raw"
        other = work / "other.raw"
        fat_image(usb, {
            "/EFI/BOOT/BOOTX64.EFI": args.loader,
            "/EFI/SlothBoot/Entries/USB Diagnostics.efi": args.probe,
            "/SLOTHBOOT-TEST-VOLUME": marker,
        })
        fat_image(other, {
            "/EFI/Microsoft/Boot/bootmgfw.efi": args.probe,
            "/WINDOWS-VOLUME-MARKER": marker,
        })
        vars_file = work / "vars.fd"
        shutil.copy(args.ovmf_vars, vars_file)
        serial = work / "serial.log"
        cmd = ["qemu-system-x86_64", "-machine", "q35,accel=tcg", "-m", "512", "-nic", "none",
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
                key("right")
                key("ret")
                wait_for_marker("SLOTHBOOT_OTHER_DEVICE_CHAINLOAD_OK")
                print("EFI application started from the SlothBoot USB and from a second volume.")
            finally:
                vm.terminate()
                vm.wait(timeout=8)


if __name__ == "__main__":
    main()
