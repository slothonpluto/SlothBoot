//! Experimental physical storage builder. WD-only explicitly confirmed erase test.
use super::{Disk,Partition,Purpose};
use serde::{Serialize,Deserialize};
#[derive(Serialize)]
#[serde(rename_all="PascalCase")]
pub struct Volume { label:String, file_system:String, bytes:u64 }
#[derive(Serialize)]
#[serde(rename_all="PascalCase")]
pub struct Plan { number:u32, friendly_name:String, serial_number:String, unique_id:String, size:u64, confirmation:String, erase_wd:bool, volumes:Vec<Volume> }
pub fn make_plan(d:&Disk,parts:&[Partition],sizes:&[u64],confirmation:&str,erase_wd:bool)->Result<Plan,String>{
 if d.is_boot||d.is_system||!d.bus_type.eq_ignore_ascii_case("USB"){return Err("Only non-system USB disks are supported.".into());}
 let serial=d.serial_number.as_deref().filter(|s|!s.trim().is_empty()).ok_or("Disk has no serial number")?;
 let uid=d.unique_id.as_deref().filter(|s|!s.trim().is_empty()).ok_or("Disk has no unique ID")?;
 if erase_wd && (d.friendly_name.trim()!="WD Game Drive"||d.size!=2_000_365_289_472){return Err("Erase test is restricted to the specified WD Game Drive, exact capacity 2000365289472 bytes.".into());}
 let expected=if erase_wd{format!("ERASE WD GAME DRIVE {}",d.number)}else{format!("CREATE DISK {}",d.number)};
 if confirmation!=expected{return Err("Enter the exact confirmation text.".into());}
 if parts.is_empty()||parts.len()>16||parts.len()!=sizes.len(){return Err("Choose 1–16 supported volumes.".into());}
 let mut total=0u64;let mut volumes=Vec::new();
 for (p,n) in parts.iter().zip(sizes){
 if !matches!(p.purpose,Purpose::Storage|Purpose::Custom)||!p.images.is_empty(){return Err("Only storage/custom volumes without source images are supported.".into());}
 if !matches!(p.filesystem.as_str(),"NTFS"|"exFAT"|"FAT32"){return Err("Select NTFS, exFAT or FAT32.".into());}
 if p.name.trim().is_empty()||p.name.len()>11||!p.name.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b' '|b'_'|b'-')){return Err("Use filesystem labels of 1–11 ASCII letters, digits, spaces, underscores or hyphens.".into());}
 if *n==0||(p.filesystem=="FAT32"&&*n>32){return Err("FAT32 supports 1–32 GiB in this builder.".into());}
 let bytes=n.checked_mul(1<<30).ok_or("Size overflow")?;
 total=total.checked_add(bytes).ok_or("Size overflow")?;
 volumes.push(Volume{label:p.name.clone(),file_system:p.filesystem.clone(),bytes});
 }
 if total.checked_add(2<<30).ok_or("Size overflow")?>d.size{return Err("Insufficient capacity.".into());}
 Ok(Plan{number:d.number,friendly_name:d.friendly_name.clone(),serial_number:serial.into(),unique_id:uid.into(),size:d.size,confirmation:confirmation.into(),erase_wd,volumes})
}
#[derive(Deserialize)]
struct Response { #[serde(rename="Message")] message:String }
pub fn execute(plan:Plan)->Result<String,String>{
 if !cfg!(windows){return Err("Windows required.".into());}
 let root=std::env::var_os("SystemRoot").ok_or("SystemRoot unavailable")?;
 let exe=std::path::PathBuf::from(root).join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe");
 let mut cmd=std::process::Command::new(exe);
 cmd.args(["-NoProfile","-NonInteractive","-Command",include_str!("storage_builder.ps1")]).env("SLOTHBOOT_STORAGE_PLAN",serde_json::to_string(&plan).map_err(|e|e.to_string())?).env("SLOTHBOOT_APP_PATH",std::env::current_exe().map_err(|e|e.to_string())?);
 #[cfg(windows)] {use std::os::windows::process::CommandExt;cmd.creation_flags(0x08000000);}
 let output=cmd.output().map_err(|e|e.to_string())?;
 if !output.status.success(){return Err(format!("{} Some new partitions may remain if a build was interrupted.",String::from_utf8_lossy(&output.stderr).trim()));}
 let r:Response=serde_json::from_slice(&output.stdout).map_err(|e|format!("Could not verify build response: {e}"))?;
 Ok(r.message)
}
#[cfg(test)] mod tests{
 use super::*;
 fn disk()->Disk{Disk{number:1,friendly_name:"Test USB".into(),serial_number:Some("123".into()),unique_id:Some("abc".into()),size:64<<30,bus_type:"USB".into(),is_boot:false,is_system:false}}
 #[test]fn valid(){assert!(make_plan(&disk(),&[Partition::default()],&[16],"CREATE DISK 1",false).is_ok());}
 #[test]fn protects_system(){let mut d=disk();d.is_boot=true;assert!(make_plan(&d,&[Partition::default()],&[16],"CREATE DISK 1",false).is_err());}
 #[test]fn rejects_wrong_confirmation(){assert!(make_plan(&disk(),&[Partition::default()],&[16],"CREATE DISK 0",false).is_err());}
 #[test]fn rejects_bootable_purpose(){let p=Partition{purpose:Purpose::PortablePc,..Default::default()};assert!(make_plan(&disk(),&[p],&[16],"CREATE DISK 1",false).is_err());}
 #[test]fn wd_guard(){let mut d=disk();d.friendly_name="WD Game Drive".into();d.size=2_000_365_289_472;assert!(make_plan(&d,&[Partition::default()],&[16],"ERASE WD GAME DRIVE 1",true).is_ok());d.size-=512;assert!(make_plan(&d,&[Partition::default()],&[16],"ERASE WD GAME DRIVE 1",true).is_err());}
 #[test]fn erase_requires_distinct_confirmation(){assert!(make_plan(&disk(),&[Partition::default()],&[16],"CREATE DISK 1",true).is_err());}
 #[test]fn rejects_overflow(){assert!(make_plan(&disk(),&[Partition::default()],&[64],"CREATE DISK 1",false).is_err());}
}
