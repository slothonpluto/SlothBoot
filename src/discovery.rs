//! Read-only Windows device enumeration.
use crate::model::Disk;
use std::process::Command;
// Read-only enumeration. CIM is a diagnostic fallback, never a trusted provisioning source.
pub(crate) struct ScanResult { pub(crate) disks:Vec<Disk>, pub(crate) message:String }
fn ps_json<T:serde::de::DeserializeOwned>(script:&str)->Result<T,String>{
 let prefix="$ErrorActionPreference='Stop'; [Console]::OutputEncoding=[System.Text.UTF8Encoding]::new($false); ";
 let root=std::env::var_os("SystemRoot").ok_or("SystemRoot unavailable")?;
 let exe=std::path::PathBuf::from(root).join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe");
 let mut command=Command::new(exe);
 command.args(["-NoProfile","-NonInteractive","-Command"]).arg(format!("{prefix}{script}"));
 #[cfg(windows)] { use std::os::windows::process::CommandExt; command.creation_flags(0x08000000); }
 let out=command.output().map_err(|e|format!("PowerShell launch failed: {e}"))?;
 if !out.status.success(){return Err(format!("PowerShell exit {}: {}",out.status,String::from_utf8_lossy(&out.stderr).trim()));}
 let json=String::from_utf8_lossy(&out.stdout);
 serde_json::from_str(json.trim_start_matches('\u{feff}').trim()).map_err(|e|format!("Disk response could not be parsed: {e}"))
}
pub(crate) fn scan()->Result<ScanResult,String>{
 if !cfg!(windows){return Err("Physical drive discovery requires Windows.".into());}
 let primary=r#"$d=@(Get-Disk -ErrorAction Stop | ForEach-Object { [pscustomobject]@{Number=[uint32]$_.Number;FriendlyName=[string]$_.FriendlyName;SerialNumber=[string]$_.SerialNumber;UniqueId=[string]$_.UniqueId;Size=[uint64]$_.Size;BusType=[string]$_.BusType;IsBoot=($_.IsBoot -ne $false);IsSystem=($_.IsSystem -ne $false)} }); ConvertTo-Json -InputObject $d -Depth 4 -Compress"#;
 let fallback=r#"$d=@(Get-CimInstance -ClassName Win32_DiskDrive -ErrorAction Stop | ForEach-Object {[pscustomobject]@{Number=[uint32]$_.Index;FriendlyName=[string]$_.Model;SerialNumber=[string]$_.SerialNumber;UniqueId=[string]$_.PNPDeviceID;Size=[uint64]$_.Size;BusType=[string]$_.InterfaceType;IsBoot=$true;IsSystem=$true}}); ConvertTo-Json -InputObject $d -Depth 4 -Compress"#;
 let problem=match ps_json::<Vec<Disk>>(primary){
 Ok(disks) if !disks.is_empty()=>{let n=disks.len();return Ok(ScanResult{disks,message:format!("{n} physical disk(s) detected by Windows Storage. System disks are protected.")});}
 Ok(_)=>"Windows Storage returned no disks".to_owned(),
 Err(e)=>e,
 };
 match ps_json::<Vec<Disk>>(fallback){
 Ok(disks)=>{let n=disks.len();Ok(ScanResult{disks,message:format!("Windows Storage detection failed: {problem}. CIM found {n} disk(s), listed for diagnosis only. Retry as administrator.")})},
 Err(e)=>Err(format!("Windows Storage: {problem}. CIM fallback: {e}"))
 }
}
