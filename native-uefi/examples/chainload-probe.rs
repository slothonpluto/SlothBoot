#![no_std]
#![no_main]

use core::time::Duration;
use uefi::proto::media::{
    file::{File, FileAttribute, FileMode},
    fs::SimpleFileSystem,
};
use uefi::{Status, boot, cstr16, entry, helpers, proto::loaded_image::LoadedImage};

#[entry]
fn main() -> Status {
    if helpers::init().is_err() {
        return Status::ABORTED;
    }
    let Ok(loaded) = boot::open_protocol_exclusive::<LoadedImage>(boot::image_handle()) else {
        return Status::NOT_FOUND;
    };
    let Some(volume) = loaded.device() else {
        return Status::NOT_FOUND;
    };
    let Ok(mut fs) = boot::open_protocol_exclusive::<SimpleFileSystem>(volume) else {
        return Status::NOT_FOUND;
    };
    let Ok(mut root) = fs.open_volume() else {
        return Status::NOT_FOUND;
    };
    if let Ok(marker) = root.open(
        cstr16!("\\WINDOWS-VOLUME-MARKER"),
        FileMode::Read,
        FileAttribute::empty(),
    ) {
        drop(marker);
        uefi::println!("SLOTHBOOT_OTHER_DEVICE_CHAINLOAD_OK");
    } else if let Ok(marker) = root.open(
        cstr16!("\\SLOTHBOOT-TEST-VOLUME"),
        FileMode::Read,
        FileAttribute::empty(),
    ) {
        drop(marker);
        uefi::println!("SLOTHBOOT_USB_CHAINLOAD_OK");
    } else {
        return Status::NOT_FOUND;
    }
    boot::stall(Duration::from_secs(2));
    Status::SUCCESS
}
