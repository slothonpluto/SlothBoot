//! Pure allocation planner.
use crate::model::Partition;
pub(crate) fn allocation(cap:u64, parts:&[Partition])->Result<Vec<u64>,String>{
 let available=cap.checked_sub(2).ok_or("Drive too small")?;
 let fixed=parts.iter().filter(|p|!p.remaining).try_fold(0u64,|a,p|a.checked_add(p.gib)).ok_or("Size overflow")?;
 let free=available.checked_sub(fixed).ok_or("Partitions exceed capacity")?;
 let count=parts.iter().filter(|p|p.remaining).count() as u64;
 let mut n=0; let mut result=vec![];
 for p in parts { let size=if p.remaining {n+=1;free/count+u64::from(n<=free%count)} else {p.gib}; if size==0 || p.name.trim().is_empty(){return Err("Each volume needs a name and positive capacity".into())} result.push(size); }
 if parts.is_empty(){return Err("Add at least one partition".into())} Ok(result)
}
#[cfg(test)] mod tests {use super::*;#[test]fn rejects_overflow(){let p=Partition{gib:100,..Default::default()};assert!(allocation(32,&[p]).is_err());}#[test]fn splits_remaining(){let p=Partition{remaining:true,..Default::default()};assert_eq!(allocation(101,&[p.clone(),p]).unwrap(),vec![50,49]);}#[test]fn fixed(){assert_eq!(allocation(32,&[Partition::default()]).unwrap(),vec![16]);}}
