//! Experimental physical storage builder. WD-only explicitly confirmed erase test.
use crate::model::{Disk,Partition,Purpose};
use serde::{Serialize,Deserialize};
#[derive(Serialize)]
#[serde(rename_all="PascalCase")]
pub struct Volume { label:String, file_system:String, bytes:u64, iso_library:bool, images:Vec<std::path::PathBuf> }
#[derive(Serialize)]
#[serde(rename_all="PascalCase")]
pub struct Plan { number:u32, friendly_name:String, serial_number:String, unique_id:String, size:u64, confirmation:String, erase_wd:bool, ventoy:bool, volumes:Vec<Volume> }
pub fn make_plan(d:&Disk,parts:&[Partition],sizes:&[u64],confirmation:&str,erase_wd:bool,ventoy:bool)->Result<Plan,String>{
 if d.is_boot||d.is_system||!d.bus_type.eq_ignore_ascii_case("USB"){return Err("Only non-system USB disks are supported.".into());}
 let serial=d.serial_number.as_deref().filter(|s|!s.trim().is_empty()).ok_or("Disk has no serial number")?;
 let uid=d.unique_id.as_deref().filter(|s|!s.trim().is_empty()).ok_or("Disk has no unique ID")?;
 if erase_wd && (d.friendly_name.trim()!="WD Game Drive"||d.size!=2_000_365_289_472){return Err("Erase test is restricted to the specified WD Game Drive, exact capacity 2000365289472 bytes.".into());}
 let expected=if erase_wd{format!("ERASE WD GAME DRIVE {}",d.number)}else{format!("CREATE DISK {}",d.number)};
 if confirmation!=expected{return Err("Enter the exact confirmation text.".into());}
 if parts.is_empty()||parts.len()>16||parts.len()!=sizes.len(){return Err("Choose 1–16 supported volumes.".into());}
 if ventoy && (parts.first().map(|p|p.purpose)!=Some(Purpose::IsoLibrary) || parts.iter().filter(|p|p.purpose==Purpose::IsoLibrary).count()!=1 || sizes[0]<4 || parts[0].images.is_empty()){return Err("USB boot needs exactly one ISO Library first, at least 4 GiB, with at least one local ISO.".into());}
 let mut total=0u64;let mut volumes=Vec::new();
 for (p,n) in parts.iter().zip(sizes){
 let fs=match p.purpose {
 Purpose::PortablePc if erase_wd && p.images.is_empty()=> "Unformatted",
 Purpose::IsoLibrary if erase_wd || ventoy=> "exFAT",
 Purpose::Storage|Purpose::Custom if p.images.is_empty()=>p.filesystem.as_str(),
 Purpose::PortablePc=>return Err("Portable PC preparation is available in WD test mode only, without assigned images. Remove source images before preparing; no OS is installed.".into()),
 _=>return Err("This preview supports file storage, WD ISO file archives, and WD Portable PC placeholders only.".into()),
 };
 if !matches!(fs,"NTFS"|"exFAT"|"FAT32"|"Unformatted"){return Err("Select NTFS, exFAT, FAT32 or Unformatted.".into());}
 if p.name.trim().is_empty()||p.name.len()>11||!p.name.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b' '|b'_'|b'-')){return Err("Use filesystem labels of 1–11 ASCII letters, digits, spaces, underscores or hyphens.".into());}
 if *n==0||(fs=="FAT32"&&*n>32){return Err("FAT32 supports 1–32 GiB in this builder.".into());}
 let bytes=n.checked_mul(1<<30).ok_or("Size overflow")?;
 total=total.checked_add(bytes).ok_or("Size overflow")?;
 volumes.push(Volume{label:p.name.clone(),file_system:fs.into(),bytes,iso_library:p.purpose==Purpose::IsoLibrary,images:p.images.clone()});
 }
 if total.checked_add(2<<30).ok_or("Size overflow")?>d.size{return Err("Insufficient capacity.".into());}
 Ok(Plan{number:d.number,friendly_name:d.friendly_name.clone(),serial_number:serial.into(),unique_id:uid.into(),size:d.size,confirmation:confirmation.into(),erase_wd,ventoy,volumes})
}
#[derive(Deserialize)]
struct Response { #[serde(rename="Message")] message:String }
impl Plan {
 pub fn summary(&self)->String{
 let mut text=format!("Disk {} — {}\nSerial: {}\nCapacity: {} bytes\n\n",self.number,self.friendly_name,self.serial_number,self.size);
 for v in &self.volumes{text.push_str(&format!("{} — {} GiB — {} — {} ISO files\n",v.label,v.bytes>>30,v.file_system,v.images.len()));}
 text.push_str(if self.erase_wd{"\nALL existing partitions and files on this WD drive will be erased."}else{"\nRequires a blank USB disk with no partitions. An existing partitioned USB is refused."});
 text.push_str(if self.ventoy{"\nInstall the SlothBoot USB menu using Ventoy and copy verified ISO files. The first volume may be slightly larger than planned. Portable OS partitions remain empty; this does not install Windows, Zorin or Pi OS. Internet required. Continue?"}else{"\nUnformatted partitions are reserved space only. ISO files are copied as data only. No OS or bootloader is installed. Continue?"});
 text
 }
}
pub fn execute(plan:Plan)->Result<String,String>{
 if !cfg!(windows){return Err("Windows required.".into());}
 let root=std::env::var_os("SystemRoot").ok_or("SystemRoot unavailable")?;
 let exe=std::path::PathBuf::from(root).join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe");
 let mut cmd=std::process::Command::new(exe);
 cmd.args(["-NoProfile","-NonInteractive","-Command",include_str!("storage_builder.ps1")]).env("SLOTHBOOT_STORAGE_PLAN",serde_json::to_string(&plan).map_err(|e|e.to_string())?).env("SLOTHBOOT_APP_PATH",std::env::current_exe().map_err(|e|e.to_string())?)
    .env("SLOTHBOOT_VENTOY_CONFIG", include_str!("boot/ventoy.json"))
    .env("SLOTHBOOT_VENTOY_THEME", include_str!("boot/theme.txt"));
 #[cfg(windows)] {use std::os::windows::process::CommandExt;cmd.creation_flags(0x08000000);}
 let output=cmd.output().map_err(|e|e.to_string())?;
 if !output.status.success(){return Err(format!("{} Some new partitions may remain if a build was interrupted.",String::from_utf8_lossy(&output.stderr).trim()));}
 let r:Response=serde_json::from_slice(&output.stdout).map_err(|e|format!("Could not verify build response: {e}"))?;
 Ok(r.message)
}
#[cfg(test)] mod tests{
 use super::*;
 fn disk()->Disk{Disk{number:1,friendly_name:"Test USB".into(),serial_number:Some("123".into()),unique_id:Some("abc".into()),size:64<<30,bus_type:"USB".into(),is_boot:false,is_system:false}}
 #[test]fn valid(){assert!(make_plan(&disk(),&[Partition::default()],&[16],"CREATE DISK 1",false,false).is_ok());}
 #[test]fn protects_system(){let mut d=disk();d.is_boot=true;assert!(make_plan(&d,&[Partition::default()],&[16],"CREATE DISK 1",false,false).is_err());}
 #[test]fn rejects_wrong_confirmation(){assert!(make_plan(&disk(),&[Partition::default()],&[16],"CREATE DISK 0",false,false).is_err());}
 #[test]fn rejects_bootable_purpose(){let p=Partition{purpose:Purpose::PortablePc,..Default::default()};assert!(make_plan(&disk(),&[p],&[16],"CREATE DISK 1",false,false).is_err());}
 #[test]fn wd_guard(){let mut d=disk();d.friendly_name="WD Game Drive".into();d.size=2_000_365_289_472;assert!(make_plan(&d,&[Partition::default()],&[16],"ERASE WD GAME DRIVE 1",true,false).is_ok());d.size-=512;assert!(make_plan(&d,&[Partition::default()],&[16],"ERASE WD GAME DRIVE 1",true,false).is_err());}
 #[test]fn erase_requires_distinct_confirmation(){assert!(make_plan(&disk(),&[Partition::default()],&[16],"CREATE DISK 1",true,false).is_err());}
 #[test]fn wd_prepares_portable_placeholder(){let mut d=disk();d.friendly_name="WD Game Drive".into();d.size=2_000_365_289_472;let p=Partition{purpose:Purpose::PortablePc,..Default::default()};let plan=make_plan(&d,&[p],&[16],"ERASE WD GAME DRIVE 1",true,false).unwrap();assert_eq!(plan.volumes[0].file_system,"Unformatted");}
 #[test]fn wd_iso_archive(){let mut d=disk();d.friendly_name="WD Game Drive".into();d.size=2_000_365_289_472;let p=Partition{purpose:Purpose::IsoLibrary,images:vec!["C:\\ISO\\mint.iso".into()],..Default::default()};let plan=make_plan(&d,&[p],&[16],"ERASE WD GAME DRIVE 1",true,false).unwrap();assert_eq!(plan.volumes[0].file_system,"exFAT");assert_eq!(plan.volumes[0].images.len(),1);}
 #[test]
 fn ventoy_requires_first_library_with_image() {
   let image = Partition { purpose: Purpose::IsoLibrary, images: vec!["mint.iso".into()], ..Default::default() };
   let empty = Partition { images: vec![], ..image.clone() };
   assert!(make_plan(&disk(), &[image.clone()], &[16], "CREATE DISK 1", false, true).is_ok());
   assert!(make_plan(&disk(), &[image.clone()], &[3], "CREATE DISK 1", false, true).is_err());
   assert!(make_plan(&disk(), &[empty], &[16], "CREATE DISK 1", false, true).is_err());
   assert!(make_plan(&disk(), &[Partition::default(), image], &[16,16], "CREATE DISK 1", false, true).is_err());
 }
 #[test]
 fn boot_assets_define_a_manual_iso_menu() {
   let cfg: serde_json::Value = serde_json::from_str(include_str!("boot/ventoy.json")).unwrap();
   assert_eq!(cfg["theme"]["file"], "/ventoy/slothboot/theme.txt");
   let settings = cfg["control"].as_array().unwrap();
   assert!(settings.iter().any(|v| v["VTOY_DEFAULT_SEARCH_ROOT"] == "/ISO"));
   assert!(settings.iter().all(|v| v.get("VTOY_MENU_TIMEOUT").is_none()));
   assert!(settings.iter().any(|v| v["VTOY_SECURE_BOOT_POLICY"] == "1"));
   let theme = include_str!("boot/theme.txt");
   assert!(theme.contains("+ boot_menu {") && theme.contains("Enter: boot"));
 }
 #[test]fn rejects_overflow(){assert!(make_plan(&disk(),&[Partition::default()],&[64],"CREATE DISK 1",false,false).is_err());}
}
