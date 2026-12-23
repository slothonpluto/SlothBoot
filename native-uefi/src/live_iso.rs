//! Start a Casper Linux kernel from a trusted ISO without GRUB or Ventoy.
use crate::{Entry, file_device_path, iso9660, zima};
use alloc::{boxed::Box, format, vec::Vec};
use core::{
    ffi::c_void,
    sync::atomic::{AtomicBool, Ordering},
};
use uefi::boot::LoadImageSource;
use uefi::proto::media::{
    file::{File, FileAttribute, FileInfo, FileMode, FileType},
    fs::SimpleFileSystem,
};
use uefi::proto::{device_path::DevicePath, loaded_image::LoadedImage};
use uefi::{CString16, Guid, Identify, Status, boot, cstr16, guid, runtime};

pub const DIR: &str = r"\SlothBootISO";
const LOAD_FILE2: Guid = guid!("4006c0c1-fcb3-403e-996d-4a6c8724e06d");
// Media vendor node for LINUX_EFI_INITRD_MEDIA_GUID, followed by End Entire.
static INITRD_PATH: [u8; 24] = [
    4, 3, 20, 0, 0x27, 0xe4, 0x68, 0x55, 0xfc, 0x68, 0x3d, 0x4f, 0xac, 0x74, 0xca, 0x55, 0x52,
    0x31, 0xcc, 0x68, 0x7f, 0xff, 4, 0,
];
static BUSY: AtomicBool = AtomicBool::new(false);

pub fn valid_name(name: &str) -> bool {
    name.len() > 4
        && name.len() <= 80
        && name.to_ascii_lowercase().ends_with(".iso")
        && name.as_bytes()[0].is_ascii_alphanumeric()
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}

#[repr(C)]
struct Initrd {
    // This field is the EFI_LOAD_FILE2_PROTOCOL interface.
    load: unsafe extern "efiapi" fn(*const Self, *const u8, u8, *mut usize, *mut c_void) -> Status,
    bytes: Vec<u8>,
}

unsafe extern "efiapi" fn load(
    this: *const Initrd,
    path: *const u8,
    policy: u8,
    size: *mut usize,
    out: *mut c_void,
) -> Status {
    if this.is_null() || path.is_null() || size.is_null() {
        return Status::INVALID_PARAMETER;
    }
    if policy != 0 {
        return Status::UNSUPPORTED;
    }
    // UEFI supplies a device path node, an aligned UINTN and (on the data call)
    // a separate caller-owned buffer. The path must be the terminal node.
    if unsafe { core::slice::from_raw_parts(path, 4) } != [0x7f, 0xff, 4, 0] {
        return Status::NOT_FOUND;
    }
    let bytes = unsafe { &(*this).bytes };
    if out.is_null() || unsafe { *size } < bytes.len() {
        unsafe { *size = bytes.len() };
        return Status::BUFFER_TOO_SMALL;
    }
    unsafe {
        out.cast::<u8>()
            .copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
        *size = bytes.len();
    }
    Status::SUCCESS
}

fn status(err: iso9660::Error) -> Status {
    match err {
        iso9660::Error::Read => Status::DEVICE_ERROR,
        iso9660::Error::Invalid => Status::VOLUME_CORRUPTED,
        iso9660::Error::Unsupported => Status::UNSUPPORTED,
        iso9660::Error::Memory => Status::OUT_OF_RESOURCES,
    }
}

pub fn launch(entry: &Entry, name: &str) -> Result<(), Status> {
    if !valid_name(name) {
        return Err(Status::INVALID_PARAMETER);
    }
    // A raw ISO's initrd is not authenticated by firmware. Never use this path
    // unless firmware explicitly reports Secure Boot inactive.
    let mut secure = [0xff];
    match runtime::get_variable(
        cstr16!("SecureBoot"),
        &runtime::VariableVendor::GLOBAL_VARIABLE,
        &mut secure,
    ) {
        Ok(([0], _)) => {}
        _ => return Err(Status::SECURITY_VIOLATION),
    }
    if BUSY.swap(true, Ordering::AcqRel) {
        return Err(Status::ALREADY_STARTED);
    }
    let result = launch_inner(entry, name);
    BUSY.store(false, Ordering::Release);
    result
}

fn launch_inner(entry: &Entry, name: &str) -> Result<(), Status> {
    let (profile, kernel, mut initrd) = {
        let mut fs = boot::open_protocol_exclusive::<SimpleFileSystem>(entry.volume)
            .map_err(|e| e.status())?;
        let mut root = fs.open_volume().map_err(|e| e.status())?;
        let handle = root
            .open(&entry.path, FileMode::Read, FileAttribute::empty())
            .map_err(|e| e.status())?;
        let FileType::Regular(mut file) = handle.into_type().map_err(|e| e.status())? else {
            return Err(Status::UNSUPPORTED);
        };
        let length = file
            .get_boxed_info::<FileInfo>()
            .map_err(|e| e.status())?
            .file_size();
        let mut read = |offset, bytes: &mut [u8]| {
            file.set_position(offset)
                .map_err(|_| iso9660::Error::Read)?;
            (file.read(bytes).map_err(|_| iso9660::Error::Read)? == bytes.len())
                .then_some(())
                .ok_or(iso9660::Error::Read)
        };
        let (profile, kernel, initrd) = iso9660::live_files(length, &mut read).map_err(status)?;
        if profile == iso9660::Profile::Zima && length != zima::IMAGE_LEN {
            return Err(Status::UNSUPPORTED);
        }
        (
            profile,
            iso9660::read_extent(&mut read, kernel, 96 * 1024 * 1024).map_err(status)?,
            iso9660::read_extent(&mut read, initrd, 384 * 1024 * 1024).map_err(status)?,
        )
    };
    let options = match profile {
        iso9660::Profile::Casper => format!(
            "boot=casper iso-scan/filename=/SlothBootISO/{name} noprompt noeject console=ttyS0,115200 console=tty0 ---"
        ),
        iso9660::Profile::Zima => {
            zima::append_adapter(&mut initrd)?;
            zima::startup_options(entry.volume, name)?
        }
    };
    let options = CString16::try_from(options.as_str()).map_err(|_| Status::INVALID_PARAMETER)?;
    // The EFI image must also have the x86 Linux boot-protocol signature.
    if kernel.get(..2) != Some(b"MZ") || kernel.get(0x202..0x206) != Some(b"HdrS") {
        return Err(Status::UNSUPPORTED);
    }
    let path = file_device_path(entry)?;
    let image = boot::load_image(
        boot::image_handle(),
        LoadImageSource::FromBuffer {
            buffer: &kernel,
            file_path: Some(&path),
        },
    )
    .map_err(|e| e.status())?;
    drop(kernel);
    let setup = (|| {
        let mut loaded =
            boot::open_protocol_exclusive::<LoadedImage>(image).map_err(|e| e.status())?;
        // The UTF-16 buffer lasts until StartImage returns and includes its terminator.
        unsafe {
            loaded.set_load_options(options.as_bytes().as_ptr(), options.as_bytes().len() as u32)
        };
        Ok(())
    })();
    if let Err(e) = setup {
        let _ = boot::unload_image(image);
        return Err(e);
    }
    let initrd = Box::new(Initrd {
        load,
        bytes: initrd,
    });
    let interface = core::ptr::from_ref(initrd.as_ref()).cast();
    let device_path = INITRD_PATH.as_ptr().cast();
    // Both addresses remain valid through StartImage and protocol removal.
    let result = unsafe {
        match boot::install_protocol_interface(None, &DevicePath::GUID, device_path) {
            Err(e) => {
                let _ = boot::unload_image(image);
                Err(e.status())
            }
            Ok(handle) => {
                let result =
                    match boot::install_protocol_interface(Some(handle), &LOAD_FILE2, interface) {
                        Ok(_) => {
                            let result = boot::start_image(image).map_err(|e| e.status());
                            let _ = boot::unload_image(image);
                            if boot::uninstall_protocol_interface(handle, &LOAD_FILE2, interface)
                                .is_err()
                            {
                                // Never return to firmware with an installed function pointer
                                // into SlothBoot. Keep the interface alive until manual restart.
                                core::mem::forget(initrd);
                                cleanup_failed();
                            }
                            result
                        }
                        Err(e) => {
                            let _ = boot::unload_image(image);
                            Err(e.status())
                        }
                    };
                if boot::uninstall_protocol_interface(handle, &DevicePath::GUID, device_path)
                    .is_err()
                {
                    cleanup_failed();
                }
                result
            }
        }
    };
    result
}

fn cleanup_failed() -> ! {
    uefi::println!("SlothBoot could not release the Linux boot interface. Restart the computer.");
    loop {
        boot::stall(core::time::Duration::from_secs(1));
    }
}
