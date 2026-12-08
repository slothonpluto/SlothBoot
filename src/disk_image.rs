//! Experimental GPT/FAT32 disk image writer. Never opens an existing destination.
use std::{fs::OpenOptions, io::{self, Read, Seek, SeekFrom, Write}, path::Path};
use uuid::Uuid;
use fatfs::{FatType, FormatVolumeOptions};
use fscommon::StreamSlice;
const MIB:u64=1024*1024;
const SECTOR:u64=512;
const ALIGN:u64=MIB/SECTOR;
const ENTRIES:usize=128;
const ENTRY_BYTES:usize=128;
const TABLE_SECTORS:u64=(ENTRIES*ENTRY_BYTES) as u64/SECTOR;
const BASIC_DATA:[u8;16]=[0xa2,0xa0,0xd0,0xeb,0xe5,0xb9,0x33,0x44,0x87,0xc0,0x68,0xb6,0xb7,0x26,0x99,0xc7];

pub struct Volume { pub name:String, pub bytes:u64, pub fat32:bool }
fn invalid(msg:&str)->io::Error {io::Error::new(io::ErrorKind::InvalidInput,msg)}
fn put32(b:&mut [u8], at:usize, x:u32){b[at..at+4].copy_from_slice(&x.to_le_bytes());}
fn put64(b:&mut [u8], at:usize, x:u64){b[at..at+8].copy_from_slice(&x.to_le_bytes());}
fn at(f:&mut std::fs::File,lba:u64,bytes:&[u8])->io::Result<()> { f.seek(SeekFrom::Start(lba*SECTOR))?;f.write_all(bytes) }
fn header(current:u64,backup:u64,first:u64,last:u64,table:u64,table_crc:u32,guid:[u8;16])->[u8;512]{
 let mut b=[0u8;512];b[..8].copy_from_slice(b"EFI PART");put32(&mut b,8,0x00010000);put32(&mut b,12,92);put64(&mut b,24,current);put64(&mut b,32,backup);put64(&mut b,40,first);put64(&mut b,48,last);b[56..72].copy_from_slice(&guid);put64(&mut b,72,table);put32(&mut b,80,ENTRIES as u32);put32(&mut b,84,ENTRY_BYTES as u32);put32(&mut b,88,table_crc);let crc=crc32fast::hash(&b[..92]);put32(&mut b,16,crc);b
}
fn plan(cap:u64,vols:&[Volume])->io::Result<Vec<(u64,u64)>>{
 if !(128*MIB..=32*1024*MIB).contains(&cap)||cap%MIB!=0 {return Err(invalid("Image size must be aligned and between 128 MiB and 32 GiB"));}
 if vols.is_empty()||vols.len()>ENTRIES{return Err(invalid("Select 1 to 128 volumes"));}
 let mut next=ALIGN;let last=cap/SECTOR-2-TABLE_SECTORS;let mut ranges=Vec::new();
 for v in vols {
 if v.name.trim().is_empty()||v.name.encode_utf16().count()>36||v.name.contains('\0'){return Err(invalid("GPT names must contain 1–36 UTF-16 code units and no NUL"));}
 if v.bytes==0||v.bytes%MIB!=0||v.fat32&&v.bytes<64*MIB{return Err(invalid("Volumes must align to 1 MiB; FAT32 requires at least 64 MiB"));}
 let end=next.checked_add(v.bytes/SECTOR).ok_or_else(||invalid("Size overflow"))?;
 if end-1>last{return Err(invalid("Volumes do not fit within usable GPT space"));}
 ranges.push((next,end));next=end;
 }
 Ok(ranges)
}
pub fn create_image(path:&Path,cap:u64,vols:&[Volume])->io::Result<()>{
 let ranges=plan(cap,vols)?;
 if !path.extension().and_then(|s|s.to_str()).is_some_and(|s|s.eq_ignore_ascii_case("img")){return Err(invalid("Choose a new .img file"));}
 // Never accept a raw device namespace or alternate data stream as the output.
 #[cfg(windows)] {
 use std::path::{Component,Prefix};
 let mut components=path.components();
 if !matches!(components.next(),Some(Component::Prefix(p)) if matches!(p.kind(),Prefix::Disk(_)|Prefix::VerbatimDisk(_)))||!matches!(components.next(),Some(Component::RootDir))||components.any(|c|!matches!(c,Component::Normal(n) if !n.to_string_lossy().contains(':'))){return Err(invalid("Choose a normal absolute local file path"));}
 }
 let mut f=OpenOptions::new().read(true).write(true).create_new(true).open(path)?;
 if !f.metadata()?.is_file(){return Err(invalid("Destination must be a regular file"));}
 f.set_len(cap)?;
 let last=cap/SECTOR-1;let backup_table=last-TABLE_SECTORS;
 let mut mbr=[0u8;512];mbr[446+4]=0xee; mbr[446+1..446+4].copy_from_slice(&[0,2,0]);mbr[446+5..446+8].copy_from_slice(&[255,255,255]);put32(&mut mbr,454,1);put32(&mut mbr,458,(last.min(u32::MAX as u64)) as u32);mbr[510]=0x55;mbr[511]=0xaa;
 let mut table=vec![0u8;ENTRIES*ENTRY_BYTES];
 for (i,(v,(start,end))) in vols.iter().zip(ranges.iter()).enumerate(){
 let e=&mut table[i*ENTRY_BYTES..(i+1)*ENTRY_BYTES];e[..16].copy_from_slice(&BASIC_DATA);e[16..32].copy_from_slice(&Uuid::new_v4().to_bytes_le());put64(e,32,*start);put64(e,40,*end-1);
 for (j,u) in v.name.encode_utf16().enumerate(){e[56+j*2..58+j*2].copy_from_slice(&u.to_le_bytes());}
 }
 let crc=crc32fast::hash(&table);let guid=Uuid::new_v4().to_bytes_le();
 let primary=header(1,last,2+TABLE_SECTORS,backup_table-1,2,crc,guid);
 let backup=header(last,1,2+TABLE_SECTORS,backup_table-1,backup_table,crc,guid);
 at(&mut f,0,&mbr)?;at(&mut f,2,&table)?;at(&mut f,1,&primary)?;at(&mut f,backup_table,&table)?;at(&mut f,last,&backup)?;
 for (v,(start,end)) in vols.iter().zip(ranges.iter()){
 if v.fat32{
 let slice=StreamSlice::new(&mut f,start*SECTOR,end*SECTOR)?;
 fatfs::format_volume(slice,FormatVolumeOptions::new().fat_type(FatType::Fat32))?;
 let slice=StreamSlice::new(&mut f,start*SECTOR,end*SECTOR)?;
 let fs=fatfs::FileSystem::new(slice,fatfs::FsOptions::new())?;
 if fs.fat_type()!=FatType::Fat32{return Err(io::Error::new(io::ErrorKind::InvalidData,"FAT32 verification failed"));}
 fs.unmount()?;
 }
 }
 f.sync_all()?;
 for (lba,expected) in [(1,primary.as_slice()),(2,table.as_slice()),(backup_table,table.as_slice()),(last,backup.as_slice())]{
 f.seek(SeekFrom::Start(lba*SECTOR))?;let mut actual=vec![0;expected.len()];f.read_exact(&mut actual)?;if actual!=expected{return Err(io::Error::new(io::ErrorKind::InvalidData,"GPT readback mismatch"));}
 }
 Ok(())
}
#[cfg(test)] mod tests{
 use super::*;
 #[test]fn reject_overflow(){assert!(plan(128*MIB,&[Volume{name:"too large".into(),bytes:128*MIB,fat32:false}]).is_err());}
 #[test]fn reject_long_name(){assert!(plan(128*MIB,&[Volume{name:"x".repeat(37),bytes:64*MIB,fat32:false}]).is_err());}
 #[test]fn writes_and_verifies_gpt_fat32(){
 let p=std::env::temp_dir().join(format!("slothboot-{}.img",Uuid::new_v4()));
 let vols=[Volume{name:"Data".into(),bytes:64*MIB,fat32:true},Volume{name:"Blank".into(),bytes:16*MIB,fat32:false}];
 create_image(&p,128*MIB,&vols).unwrap();
 assert_eq!(std::fs::metadata(&p).unwrap().len(),128*MIB);
 assert!(create_image(&p,128*MIB,&vols).is_err());
 std::fs::remove_file(p).unwrap();
 }
}
