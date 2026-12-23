"""Boot SlothBoot in an isolated QEMU VM and verify explicit EFI handoff."""
import pathlib, shutil, socket, subprocess, tempfile, time

source = pathlib.Path(__file__).resolve().parent / "out"
with tempfile.TemporaryDirectory() as temp:
    root = pathlib.Path(temp)
    esp = root / "esp"
    (esp / "EFI/BOOT").mkdir(parents=True)
    (esp / "EFI/SlothBoot").mkdir()
    shutil.copyfile(source / "BOOTX64.efi", esp / "EFI/BOOT/BOOTX64.EFI")
    shutil.copyfile(source / "hand-off-test.efi", esp / "EFI/SlothBoot/OS.EFI")
    shutil.copyfile("/usr/share/OVMF/OVMF_VARS_4M.fd", root / "vars.fd")
    monitor, log = root / "monitor", root / "debug.log"
    args = [
        "qemu-system-x86_64", "-machine", "q35", "-m", "256", "-display", "none",
        "-serial", "none", "-net", "none", "-no-reboot",
        "-drive", "if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd",
        "-drive", f"if=pflash,format=raw,file={root / 'vars.fd'}",
        "-drive", f"format=raw,file=fat:rw:{esp}",
        "-monitor", f"unix:{monitor},server=on,wait=off",
        "-debugcon", f"file:{log}", "-global", "isa-debugcon.iobase=0xe9",
    ]
    vm = subprocess.Popen(args)
    try:
        deadline = time.monotonic()+90
        with socket.socket(socket.AF_UNIX) as sock:
            while not monitor.exists() and time.monotonic() < deadline:
                if vm.poll() is not None:
                    raise RuntimeError("QEMU stopped before monitor appeared")
                time.sleep(.2)
            sock.connect(str(monitor))
            sock.settimeout(2)
            sock.recv(4096)
            # First give OVMF time to boot. The test app has one known child entry.
            time.sleep(12)
            if log.exists() and b"SLOTHBOOT_HANDOFF_OK" in log.read_bytes():
                raise RuntimeError("Unexpected automatic boot before selection")
            while time.monotonic() < deadline:
                if vm.poll() is not None:
                    raise RuntimeError("QEMU exited before EFI handoff")
                sock.sendall(b"sendkey ret\n")
                try:
                    sock.recv(4096)
                except socket.timeout:
                    pass
                time.sleep(2)
                if log.exists() and b"SLOTHBOOT_HANDOFF_OK" in log.read_bytes():
                    print("PASS: SlothBoot launched the selected EFI application")
                    break
            else:
                raise RuntimeError("Timed out waiting for selected-loader handoff")
    finally:
        vm.terminate()
        try:
            vm.wait(5)
        except subprocess.TimeoutExpired:
            vm.kill()
            vm.wait()
