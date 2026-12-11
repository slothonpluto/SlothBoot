//! Adapter for the stock ZimaOS 1.8.1 installer ISO.
use alloc::{format, string::String, vec::Vec};
use uefi::boot::{OpenProtocolAttributes, OpenProtocolParams};
use uefi::proto::media::{block::BlockIO, disk::DiskIo};
use uefi::{Handle, Status, boot};

pub const IMAGE_LEN: u64 = 1855707136;
const PAYLOAD_UUID: &str = "2026-04-21-21-05-00-00";

pub fn startup_options(volume: Handle, name: &str) -> Result<String, Status> {
    // Nonexclusive reads keep the firmware filesystem and partition drivers attached.
    // No disconnect or media-change operations are invoked while these handles live.
    let params = OpenProtocolParams {
        handle: volume,
        agent: boot::image_handle(),
        controller: None,
    };
    let block =
        unsafe { boot::open_protocol::<BlockIO>(params, OpenProtocolAttributes::GetProtocol) }
            .map_err(|e| e.status())?;
    let id = block.media().media_id();
    let params = OpenProtocolParams {
        handle: volume,
        agent: boot::image_handle(),
        controller: None,
    };
    let disk =
        unsafe { boot::open_protocol::<DiskIo>(params, OpenProtocolAttributes::GetProtocol) }
            .map_err(|e| e.status())?;
    let mut vbr = [0; 512];
    disk.read_disk(id, 0, &mut vbr).map_err(|e| e.status())?;
    let n = fat_serial(&vbr).ok_or(Status::UNSUPPORTED)?;
    Ok(format!(
        "console=tty0 console=ttyS0,115200n8 rdinit=/slothboot-zima-init slothboot_source={:04X}-{:04X} slothboot_iso={name} installer_payload_uuid={PAYLOAD_UUID}",
        n >> 16,
        n & 0xffff
    ))
}

fn fat_serial(vbr: &[u8; 512]) -> Option<u32> {
    if vbr[510..] != [0x55, 0xaa]
        || &vbr[82..90] != b"FAT32   "
        || vbr[17..19] != [0, 0]
        || vbr[22..24] != [0, 0]
        || vbr[66] != 0x29
    {
        return None;
    }
    let id = u32::from_le_bytes(vbr[67..71].try_into().ok()?);
    (id != 0).then_some(id)
}

pub fn append_adapter(initrd: &mut Vec<u8>) -> Result<(), Status> {
    let script = include_bytes!("zima-init.sh");
    initrd
        .try_reserve_exact(script.len() + 512)
        .map_err(|_| Status::OUT_OF_RESOURCES)?;
    pad(initrd);
    record(initrd, "slothboot-zima-init", 0o100755, 1, script);
    record(initrd, "TRAILER!!!", 0, 0, &[]);
    Ok(())
}

fn pad(out: &mut Vec<u8>) {
    out.resize((out.len() + 3) & !3, 0);
}

fn record(out: &mut Vec<u8>, name: &str, mode: u32, ino: u32, contents: &[u8]) {
    out.extend_from_slice(b"070701");
    for n in [
        ino,
        mode,
        0,
        0,
        1,
        0,
        contents.len() as u32,
        0,
        0,
        0,
        0,
        name.len() as u32 + 1,
        0,
    ] {
        out.extend_from_slice(format!("{n:08x}").as_bytes());
    }
    out.extend_from_slice(name.as_bytes());
    out.push(0);
    pad(out);
    out.extend_from_slice(contents);
    pad(out);
}
