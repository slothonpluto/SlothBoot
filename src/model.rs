//! Shared disk and profile data model.
use serde::{Serialize, Deserialize};
use std::path::PathBuf;
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub(crate) enum Purpose { IsoLibrary, PortablePc, Storage, Arm, PersistentLive, Recovery, Custom }
impl Purpose { pub(crate) const ALL: [Self;7] = [Self::IsoLibrary,Self::PortablePc,Self::Storage,Self::Arm,Self::PersistentLive,Self::Recovery,Self::Custom]; pub(crate) fn label(self)-> &'static str { match self { Self::IsoLibrary=>"Multiboot ISO library",Self::PortablePc=>"Portable PC",Self::Storage=>"File storage",Self::Arm=>"ARM environment",Self::PersistentLive=>"Persistent live OS",Self::Recovery=>"Recovery tools",Self::Custom=>"Custom partition" } } }
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Partition { pub(crate) name:String, pub(crate) purpose:Purpose, pub(crate) gib:u64, pub(crate) remaining:bool, pub(crate) filesystem:String, pub(crate) images:Vec<PathBuf> }
impl Default for Partition { fn default()->Self { Self{name:"New volume".into(),purpose:Purpose::Storage,gib:16,remaining:false,filesystem:"exFAT".into(),images:vec![]} } }
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all="PascalCase")]
pub(crate) struct Disk { pub(crate) number:u32, pub(crate) friendly_name:String, pub(crate) serial_number:Option<String>, #[serde(rename="UniqueId")] pub(crate) unique_id:Option<String>, pub(crate) size:u64, pub(crate) bus_type:String, pub(crate) is_boot:bool, pub(crate) is_system:bool }
#[derive(Serialize, Deserialize)]
pub(crate) struct Profile { pub(crate) partitions:Vec<Partition>, pub(crate) accent:[u8;3] }
