//! Read-only public GitHub release check; no credentials or executable launch.
use serde::Deserialize;
pub(crate) const RELEASES:&str="https://github.com/slothonpluto/SlothBoot/releases";
const API:&str="https://api.github.com/repos/slothonpluto/SlothBoot/releases?per_page=30";
#[derive(Deserialize)]
struct Release { tag_name:String, draft:bool, assets:Vec<Asset> }
#[derive(Deserialize)]
struct Asset { name:String, browser_download_url:String }
#[derive(Clone)]
pub(crate) struct Update { pub(crate) build:u64, pub(crate) url:String }
pub(crate) fn installed_build()->u64 {option_env!("SLOTHBOOT_BUILD_NUMBER").and_then(|s|s.parse().ok()).unwrap_or(0)}
fn select(releases:Vec<Release>,current:u64)->Option<Update>{
 releases.into_iter().filter_map(|r|{
  if r.draft{return None}
  let tag=r.tag_name.strip_prefix("preview-")?;
  if tag.is_empty()||!tag.bytes().all(|b|b.is_ascii_digit()){return None}
  let n=tag.parse::<u64>().ok()?;
  if n<=current{return None}
  let prefix=format!("https://github.com/slothonpluto/SlothBoot/releases/download/{}/",r.tag_name);
  for name in ["SlothBoot-Setup.exe","SlothBoot-Portable.exe","SHA256SUMS.txt"] {
   if !r.assets.iter().any(|a|a.name==name&&a.browser_download_url==format!("{prefix}{name}")){return None}
  }
  Some(Update{build:n,url:format!("{RELEASES}/tag/{}",r.tag_name)})
 }).max_by_key(|r|r.build)
}
pub(crate) fn check()->Result<Option<Update>,String>{
 if !cfg!(windows){return Err("Windows update check unavailable".into())}
 let root=std::env::var_os("SystemRoot").ok_or("Windows directory unavailable")?;
 let exe=std::path::PathBuf::from(root).join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe");
 let script=format!("$ErrorActionPreference='Stop'; [Console]::OutputEncoding=[System.Text.UTF8Encoding]::new($false); [Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12; $r=Invoke-WebRequest -UseBasicParsing -TimeoutSec 12 -Uri '{}' -Headers @{{'User-Agent'='SlothBoot-Studio';'Accept'='application/vnd.github+json'}}; [Console]::Write($r.Content)",API);
 let mut cmd=std::process::Command::new(exe);
 cmd.args(["-NoProfile","-NonInteractive","-Command",&script]);
 #[cfg(windows)] {use std::os::windows::process::CommandExt;cmd.creation_flags(0x08000000);}
 let output=cmd.output().map_err(|e|e.to_string())?;
 if !output.status.success(){return Err("Release check unavailable (offline, rate limited, or repository still private).".into())}
 let releases:Vec<Release>=serde_json::from_slice(&output.stdout).map_err(|_|"GitHub release metadata could not be read.".to_string())?;
 Ok(select(releases,installed_build()))
}
#[cfg(test)] mod tests{
 use super::*;
 fn release(n:u64)->Release{Release{tag_name:format!("preview-{n}"),draft:false,assets:["SlothBoot-Setup.exe","SlothBoot-Portable.exe","SHA256SUMS.txt"].iter().map(|name|Asset{name:name.to_string(),browser_download_url:format!("https://github.com/slothonpluto/SlothBoot/releases/download/preview-{n}/{name}")}).collect()}}
 #[test]fn selects_newest(){assert_eq!(select(vec![release(5),release(7),release(4)],4).unwrap().build,7)}
 #[test]fn no_downgrade(){assert!(select(vec![release(4)],5).is_none())}
 #[test]fn rejects_incomplete(){let mut r=release(9);r.assets.pop();assert!(select(vec![r],3).is_none())}
 #[test]fn rejects_wrong_url(){let mut r=release(9);r.assets[0].browser_download_url="https://example.com/file.exe".into();assert!(select(vec![r],3).is_none())}
}
