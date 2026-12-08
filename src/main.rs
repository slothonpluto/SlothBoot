#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod disk_image;
mod storage;
use eframe::egui::{self, Color32, RichText};
use serde::{Serialize, Deserialize};
use std::{path::PathBuf, process::Command};
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
enum Purpose { IsoLibrary, PortablePc, Storage, Arm, PersistentLive, Recovery, Custom }
impl Purpose { const ALL: [Self;7] = [Self::IsoLibrary,Self::PortablePc,Self::Storage,Self::Arm,Self::PersistentLive,Self::Recovery,Self::Custom]; fn label(self)-> &'static str { match self { Self::IsoLibrary=>"Multiboot ISO library",Self::PortablePc=>"Portable PC",Self::Storage=>"File storage",Self::Arm=>"ARM environment",Self::PersistentLive=>"Persistent live OS",Self::Recovery=>"Recovery tools",Self::Custom=>"Custom partition" } } }
#[derive(Clone, Serialize, Deserialize)]
struct Partition { name:String, purpose:Purpose, gib:u64, remaining:bool, filesystem:String, images:Vec<PathBuf> }
impl Default for Partition { fn default()->Self { Self{name:"New volume".into(),purpose:Purpose::Storage,gib:16,remaining:false,filesystem:"exFAT".into(),images:vec![]} } }
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all="PascalCase")]
struct Disk { number:u32, friendly_name:String, serial_number:Option<String>, #[serde(rename="UniqueId")] unique_id:Option<String>, size:u64, bus_type:String, is_boot:bool, is_system:bool }
#[derive(Serialize, Deserialize)]
struct Profile { partitions:Vec<Partition>, accent:[u8;3] }
struct App { profile:Profile, disks:Vec<Disk>, selected:Option<usize>, capacity:u64, status:String, tab:usize, boot_selected:usize, image_job:Option<std::sync::mpsc::Receiver<Result<(),String>>>, scan_job:Option<std::sync::mpsc::Receiver<Result<ScanResult,String>>>, scan_started:bool, scan_status:String, erase_wd:bool, ventoy:bool, storage_job:Option<std::sync::mpsc::Receiver<Result<String,String>>> }
// Read-only enumeration. CIM is a diagnostic fallback, never a trusted provisioning source.
struct ScanResult { disks:Vec<Disk>, message:String }
fn ps_json<T:serde::de::DeserializeOwned>(script:&str)->Result<T,String>{
 let prefix="$ErrorActionPreference='Stop'; [Console]::OutputEncoding=[System.Text.UTF8Encoding]::new($false); ";
 let mut command=Command::new("powershell.exe");
 command.args(["-NoProfile","-NonInteractive","-Command"]).arg(format!("{prefix}{script}"));
 #[cfg(windows)] { use std::os::windows::process::CommandExt; command.creation_flags(0x08000000); }
 let out=command.output().map_err(|e|format!("PowerShell launch failed: {e}"))?;
 if !out.status.success(){return Err(format!("PowerShell exit {}: {}",out.status,String::from_utf8_lossy(&out.stderr).trim()));}
 let json=String::from_utf8_lossy(&out.stdout);
 serde_json::from_str(json.trim_start_matches('\u{feff}').trim()).map_err(|e|format!("Disk response could not be parsed: {e}"))
}
fn scan()->Result<ScanResult,String>{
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
fn allocation(cap:u64, parts:&[Partition])->Result<Vec<u64>,String>{
 let available=cap.checked_sub(2).ok_or("Drive too small")?;
 let fixed=parts.iter().filter(|p|!p.remaining).try_fold(0u64,|a,p|a.checked_add(p.gib)).ok_or("Size overflow")?;
 let free=available.checked_sub(fixed).ok_or("Partitions exceed capacity")?;
 let count=parts.iter().filter(|p|p.remaining).count() as u64;
 let mut n=0; let mut result=vec![];
 for p in parts { let size=if p.remaining {n+=1;free/count+u64::from(n<=free%count)} else {p.gib}; if size==0 || p.name.trim().is_empty(){return Err("Each volume needs a name and positive capacity".into())} result.push(size); }
 if parts.is_empty(){return Err("Add at least one partition".into())} Ok(result)
}
impl Default for App { fn default()->Self { Self{profile:Profile{partitions:vec![],accent:[57,255,120]},disks:vec![],selected:None,capacity:1862,status:"Ready — select a drive and configure partitions.".into(),tab:0,boot_selected:0,image_job:None,scan_job:None,scan_started:false,scan_status:"Not scanned".into(),erase_wd:false,ventoy:false,storage_job:None} } }
fn dot_text(ui: &mut egui::Ui, text: &str, pitch: f32, color: Color32) {
 let (r, _) = ui.allocate_exact_size(egui::vec2(text.chars().count() as f32 * 6.0 * pitch, 8.0*pitch), egui::Sense::hover());
 for (i,c) in text.to_ascii_uppercase().chars().enumerate() {
 let rows: [u8;7] = match c {
 'S'=>[15,16,16,14,1,1,30], 'L'=>[16,16,16,16,16,16,31],
 'O'=>[14,17,17,17,17,17,14], 'T'=>[31,4,4,4,4,4,4],
 'H'=>[17,17,17,31,17,17,17], 'B'=>[30,17,17,30,17,17,30],
 '0'=>[14,17,19,21,25,17,14], '1'=>[4,12,4,4,4,4,14],
 '2'=>[14,17,1,2,4,8,31], '3'=>[30,1,1,14,1,1,30],
 '4'=>[2,6,10,18,31,2,2], '5'=>[31,16,16,30,1,1,30],
 '6'=>[14,16,16,30,17,17,14], '7'=>[31,1,2,4,8,8,8],
 '8'=>[14,17,17,14,17,17,14], '9'=>[14,17,17,15,1,1,14],
 _=>[0;7]};
 for (y,row) in rows.iter().enumerate() { for x in 0..5 { if (*row & (1 << (4-x))) != 0 { ui.painter().circle_filled(egui::pos2(r.left()+(i as f32*6.0+x as f32+0.5)*pitch,r.top()+(y as f32+0.5)*pitch),pitch*0.38,color); } } }
 }
}
fn surface() -> egui::Frame { egui::Frame::new().fill(Color32::from_rgb(20,24,21)).corner_radius(14).inner_margin(egui::Margin::same(14)) }
impl App {
 fn start_scan(&mut self){
 if self.scan_job.is_some(){return;}
 self.erase_wd=false;self.ventoy=false;self.selected=None;self.disks.clear();self.scan_started=true;self.scan_status="Detecting physical drives...".into();
 let(tx,rx)=std::sync::mpsc::channel();self.scan_job=Some(rx);
 std::thread::spawn(move||{let _=tx.send(scan());});
 }
}
impl eframe::App for App { fn update(&mut self,ctx:&egui::Context,_:&mut eframe::Frame){
 if !self.scan_started {self.start_scan();}
 if let Some(job)=&self.storage_job {match job.try_recv(){Ok(result)=>{self.status=result.unwrap_or_else(|e|format!("Storage build failed: {e}"));self.storage_job=None;self.start_scan();},Err(std::sync::mpsc::TryRecvError::Disconnected)=>{self.status="Storage worker stopped; inspect target before retrying".into();self.storage_job=None;},Err(std::sync::mpsc::TryRecvError::Empty)=>ctx.request_repaint_after(std::time::Duration::from_millis(150))}}
 if let Some(job)=&self.scan_job{match job.try_recv(){
 Ok(result)=>{match result{Ok(r)=>{self.disks=r.disks;self.scan_status=r.message;},Err(e)=>{self.scan_status=e;}}self.scan_job=None;},
 Err(std::sync::mpsc::TryRecvError::Disconnected)=>{self.scan_status="Drive scan worker stopped".into();self.scan_job=None;},
 Err(std::sync::mpsc::TryRecvError::Empty)=>ctx.request_repaint_after(std::time::Duration::from_millis(150))
 }}
 if let Some(job)=&self.image_job { match job.try_recv() {
 Ok(result)=>{self.status=match result{Ok(())=>"Test image created and verified (not bootable)".into(),Err(e)=>format!("Image build failed: {e}. An incomplete new file may remain.")};self.image_job=None;},
 Err(std::sync::mpsc::TryRecvError::Disconnected)=>{self.status="Image worker stopped unexpectedly".into();self.image_job=None;},
 Err(std::sync::mpsc::TryRecvError::Empty)=>{ctx.request_repaint_after(std::time::Duration::from_millis(150));}
 }}
 let accent=Color32::from_rgb(self.profile.accent[0],self.profile.accent[1],self.profile.accent[2]);
 let mut visuals=egui::Visuals::dark();visuals.panel_fill=Color32::from_rgb(9,11,10);visuals.selection.bg_fill=accent.gamma_multiply(0.3);
 visuals.widgets.inactive.bg_fill=Color32::from_rgb(30,37,32);
 visuals.widgets.hovered.bg_fill=accent.gamma_multiply(0.22);
 visuals.widgets.active.bg_fill=accent.gamma_multiply(0.35);
 visuals.widgets.inactive.corner_radius=egui::CornerRadius::same(8);
 visuals.widgets.hovered.corner_radius=egui::CornerRadius::same(8);
 visuals.widgets.active.corner_radius=egui::CornerRadius::same(8);
 ctx.set_visuals(visuals);
 let mut style=(*ctx.style()).clone(); style.spacing.item_spacing=egui::vec2(10.0,10.0); style.spacing.button_padding=egui::vec2(12.0,8.0); style.spacing.interact_size.y=32.0; ctx.set_style(style);
 egui::CentralPanel::default().show(ctx,|ui|{egui::ScrollArea::vertical().auto_shrink([false,false]).show(ui,|ui|{
 let pitch=(ui.available_width()/54.0).min(6.0).max(2.0);dot_text(ui,"SLOTHBOOT",pitch,accent); ui.label(RichText::new("D R I V E   S T U D I O  /  1.0 PREVIEW / WD TEST").color(accent).monospace());
 ui.separator();ui.horizontal_wrapped(|ui|{for (i,t) in ["01  Layout","02  Images","03  Boot preview","04  Review"].iter().enumerate(){ui.selectable_value(&mut self.tab,i,*t);} });
 surface().show(ui,|ui|{
 ui.set_min_width(ui.available_width());
 ui.horizontal_wrapped(|ui|{if ui.add_enabled(self.scan_job.is_none()&&self.storage_job.is_none(),egui::Button::new("Detect / refresh drives")).clicked(){self.start_scan();}if self.scan_job.is_some(){ui.spinner();}ui.color_edit_button_srgb(&mut self.profile.accent);ui.label("Accent color");});
 ui.label(&self.scan_status);
 if ui.button("Copy drive diagnostics").clicked(){let listing=self.disks.iter().map(|d|format!("Disk {}: {} | {} bytes | {} | protected={}",d.number,d.friendly_name,d.size,d.bus_type,d.is_boot||d.is_system)).collect::<Vec<_>>().join("\n");ui.ctx().copy_text(format!("{}\n{}",self.scan_status,listing));}
 egui::ComboBox::from_id_salt("disk").selected_text(self.selected.and_then(|i|self.disks.get(i)).map(|d|format!("Disk {} — {}",d.number,d.friendly_name)).unwrap_or("Simulated drive".into())).show_ui(ui,|ui|{ui.selectable_value(&mut self.selected,None,"Simulated drive");for (i,d) in self.disks.iter().enumerate(){if ui.add_enabled(!d.is_boot&&!d.is_system,egui::Button::new(format!("Disk {} — {} — {} GiB — {}",d.number,d.friendly_name,d.size>>30,format!("{}{}",d.bus_type,if d.is_boot||d.is_system{" [protected / diagnostic only]"}else{""})))).clicked(){self.selected=Some(i);}}});
 if let Some(d)=self.selected.and_then(|i|self.disks.get(i)){self.capacity=d.size>>30;ui.label(format!("Serial: {}",d.serial_number.as_deref().unwrap_or("Unavailable")));}else{ui.add(egui::DragValue::new(&mut self.capacity).range(3..=100000).suffix(" GiB simulated"));}
 ui.horizontal(|ui|{dot_text(ui,&self.capacity.to_string(),5.0,accent);ui.label(RichText::new("GiB").size(22.0).color(accent));});
 ui.label("2 GiB provisional system allowance");
 });
 let sizes=allocation(self.capacity,&self.profile.partitions);
 let (r,_)=ui.allocate_exact_size(egui::vec2(ui.available_width(),24.0),egui::Sense::hover());
 let segments=80; let w=r.width()/segments as f32;
 for j in 0..segments {let pos=(j as f32+0.5)/segments as f32*self.capacity as f32;let mut end=2.0;let mut shade=if pos<end {0.95} else {0.12};if let Ok(s)=&sizes {for (i,n) in s.iter().enumerate(){let start=end;end+=*n as f32;if pos>=start&&pos<end{shade=[0.9,0.65,0.4][i%3];break}}}ui.painter().rect_filled(egui::Rect::from_min_size(egui::pos2(r.left()+j as f32*w,r.top()),egui::vec2((w-2.0).max(0.0),24.0)),2.0,accent.gamma_multiply(shade));}
 if let Err(e)=&sizes {ui.colored_label(Color32::LIGHT_RED,e);}
 match self.tab {
 0=>{ui.heading("Partition layout"); if self.profile.partitions.is_empty()&&ui.button("Load WD starter layout").clicked(){self.profile.partitions=vec![Partition{name:"ISO Library".into(),purpose:Purpose::IsoLibrary,gib:200,remaining:false,filesystem:"exFAT".into(),images:vec![]},Partition{name:"Portable PC".into(),purpose:Purpose::PortablePc,gib:256,remaining:false,filesystem:"Unformatted".into(),images:vec![]},Partition{name:"My Files".into(),purpose:Purpose::Storage,gib:1,remaining:true,filesystem:"exFAT".into(),images:vec![]}];} if self.profile.partitions.is_empty(){ui.label("Start by adding a partition. You can choose its purpose, size and name.");} if ui.add(egui::Button::new(RichText::new("+  ADD VOLUME").color(accent))).clicked(){self.profile.partitions.push(Partition::default());}let mut action=None;let len=self.profile.partitions.len();for (i,p) in self.profile.partitions.iter_mut().enumerate(){ui.push_id(i,|ui|{surface().show(ui,|ui|{ui.horizontal(|ui|{ui.text_edit_singleline(&mut p.name);if ui.add_enabled(i>0,egui::Button::new("↑")).clicked(){action=Some((i,1));}if ui.add_enabled(i+1<len,egui::Button::new("↓")).clicked(){action=Some((i,2));}if ui.button("Remove").clicked(){action=Some((i,0));}});egui::ComboBox::from_id_salt("purpose").selected_text(p.purpose.label()).show_ui(ui,|ui|{for t in Purpose::ALL{ui.selectable_value(&mut p.purpose,t,t.label());}});ui.horizontal(|ui|{ui.checkbox(&mut p.remaining,"Use remaining space");ui.add_enabled(!p.remaining,egui::DragValue::new(&mut p.gib).range(1..=100000).suffix(" GiB"));});if matches!(p.purpose,Purpose::Storage|Purpose::Custom){egui::ComboBox::from_id_salt("fs").selected_text(&p.filesystem).show_ui(ui,|ui|{for f in ["exFAT","NTFS","FAT32","ext4","Unformatted"]{ui.selectable_value(&mut p.filesystem,f.into(),f);}});}else{ui.label(match p.purpose{Purpose::IsoLibrary=>"exFAT — optional Ventoy ISO boot or data archive",Purpose::PortablePc=>"Unformatted — reserved space, no OS",_=>"Deployment not yet supported"});}});});}if let Some((i,a))=action{match a{0=>{self.profile.partitions.remove(i);},1=>self.profile.partitions.swap(i,i-1),_=>self.profile.partitions.swap(i,i+1)}}},
 1=>{if !self.profile.partitions.iter().any(|p|!matches!(p.purpose,Purpose::Storage|Purpose::Custom)){ui.label("No image-based partitions yet. Add a Portable PC or ISO Library in Layout first.");if ui.button("Go to Layout").clicked(){self.tab=0;}}for (i,p) in self.profile.partitions.iter_mut().enumerate(){if matches!(p.purpose,Purpose::Storage|Purpose::Custom){continue}ui.push_id(i,|ui|{ui.heading(&p.name);ui.label(match p.purpose{Purpose::IsoLibrary=>"ISO files for optional Ventoy boot. Keep source files on C: (no junctions/cloud placeholders).",Purpose::PortablePc=>"OS deployment pending; leave empty for partition preparation.",_=>"Image assignment preview; deployment not supported."});if ui.button("Browse local images").clicked(){if let Some(paths)=rfd::FileDialog::new().add_filter("Images",if p.purpose==Purpose::IsoLibrary{&["iso"][..]}else{&["iso","img","xz","zip","wim"][..]}).pick_files(){p.images.extend(paths);}}let mut remove=None;for (j,path) in p.images.iter().enumerate(){ui.horizontal(|ui|{ui.label(path.display().to_string());if ui.button("Remove").clicked(){remove=Some(j);}});}if let Some(j)=remove{p.images.remove(j);}});}},
 2=>{
 ui.heading(RichText::new("BOOT DASHBOARD / DESIGN PREVIEW").color(accent));
 let entries:Vec<_>=self.profile.partitions.iter().filter(|p|!matches!(p.purpose,Purpose::Storage|Purpose::Custom)).collect();
 if entries.is_empty(){ui.label("Add an OS or ISO library to preview the menu.");}else{
 self.boot_selected=self.boot_selected.min(entries.len()-1);
 if ui.input(|i|i.key_pressed(egui::Key::ArrowDown)){self.boot_selected=(self.boot_selected+1)%entries.len();}
 if ui.input(|i|i.key_pressed(egui::Key::ArrowUp)){self.boot_selected=(self.boot_selected+entries.len()-1)%entries.len();}
 ui.columns(2,|cols|{
 for (i,p) in entries.iter().enumerate(){
 let selected=i==self.boot_selected;
 let width=cols[0].available_width();
 let response=cols[0].add_sized([width,56.0],egui::Button::new(RichText::new(format!("{}   {}",if selected{"▶"}else{" "},p.name)).size(19.0).color(if selected{accent}else{Color32::LIGHT_GRAY})).fill(if selected{accent.gamma_multiply(0.20)}else{Color32::from_rgb(20,24,21)}));
 if response.clicked(){self.boot_selected=i;}
 }
 surface().show(&mut cols[1],|ui|{
 let p=entries[self.boot_selected];ui.heading(RichText::new(&p.name).color(accent));ui.label(p.purpose.label());ui.label(format!("Filesystem: {}",p.filesystem));ui.label(format!("Source images: {}",p.images.len()));ui.label("Preview — boot not installed");
 for img in &p.images{ui.label(img.file_name().unwrap_or_default().to_string_lossy());}
 ui.add_enabled(false,egui::Button::new("BOOT"));
 });
 });
 }
 ui.label("↑ ↓ Navigate   •   Mouse: select   •   Controller support planned");
 ui.label("No operating system can be launched from this desktop preview.");
 },
 _=>{match &sizes{Ok(s)=>{for (p,n) in self.profile.partitions.iter().zip(s){ui.label(format!("{} | {} | {} GiB",p.name,p.purpose.label(),n));}},Err(e)=>{ui.colored_label(Color32::LIGHT_RED,e);}}ui.label("WD preview: storage and ISO archives, optional Ventoy boot engine, and unformatted Portable PC reservation.");
 ui.separator();ui.heading("Create a disposable test disk image");
 ui.label("Choose Simulated drive, 3–32 GiB. Storage/custom volumes only, FAT32 or Unformatted. The new .img file may occupy its full capacity on your computer. The 2 GiB allowance remains unallocated; no bootloader is installed.");
 let can_create=self.selected.is_none()&&(3..=32).contains(&self.capacity)&&sizes.is_ok()&&self.image_job.is_none()&&self.storage_job.is_none()&&self.profile.partitions.iter().all(|p|matches!(p.purpose,Purpose::Storage|Purpose::Custom)&&matches!(p.filesystem.as_str(),"FAT32"|"Unformatted")&&p.images.is_empty()&&p.name.encode_utf16().count()<=36);
 if ui.add_enabled(can_create,egui::Button::new("CREATE NEW TEST IMAGE")).clicked(){
 if let Some(path)=rfd::FileDialog::new().add_filter("Raw disk image",&["img"]).set_file_name("slothboot-test.img").save_file(){
 if let Ok(s)=&sizes{
 let volumes=self.profile.partitions.iter().zip(s).map(|(p,n)|disk_image::Volume{name:p.name.clone(),bytes:*n<<30,fat32:p.filesystem=="FAT32"}).collect::<Vec<_>>();
 let capacity=self.capacity<<30;let (tx,rx)=std::sync::mpsc::channel();self.image_job=Some(rx);self.status="Creating and verifying new image...".into();
 std::thread::spawn(move||{let _=tx.send(disk_image::create_image(&path,capacity,&volumes).map_err(|e|e.to_string()));});
 }
 }
 }
 if self.image_job.is_some(){ui.spinner();}
 ui.separator();
 ui.heading("Build physical storage (experimental)");
 ui.label("Run as administrator. Select WD erase mode to rebuild the approved drive. Portable PC placeholders must have no assigned source images. ISO library uses local ISO files from the Windows system volume. Ventoy is an optional unverified boot engine; no full OS installation.");
 if let Some(d)=self.selected.and_then(|i|self.disks.get(i)){
 ui.label(format!("Target: Disk {} — {} — {} GiB",d.number,d.friendly_name,d.size>>30));
 let wd=d.friendly_name.trim()=="WD Game Drive"&&d.size==2_000_365_289_472&&d.bus_type.eq_ignore_ascii_case("USB")&&!d.is_boot&&!d.is_system;
 if !wd{self.erase_wd=false;self.ventoy=false;}
 ui.add_enabled(wd&&self.storage_job.is_none(),egui::Checkbox::new(&mut self.erase_wd,"ERASE AND REBUILD WD GAME DRIVE (test mode)"));
 if !self.erase_wd{self.ventoy=false;}
 ui.add_enabled(self.erase_wd&&self.storage_job.is_none(),egui::Checkbox::new(&mut self.ventoy,"Install Ventoy multiboot engine (experimental, internet required)"));
 if self.ventoy{ui.label("Requires one ISO Library as first partition; uses upstream Ventoy menu, not the custom SlothBoot dashboard. Library size is approximate.");}
 let phrase=if self.erase_wd{format!("ERASE WD GAME DRIVE {}",d.number)}else{format!("CREATE DISK {}",d.number)};
 if self.erase_wd{ui.colored_label(Color32::LIGHT_RED,"ALL partitions and files on the selected WD drive will be lost. Disconnect other USB disks. Run SlothBoot from the Windows system drive.");}
 ui.label("Click Build and confirm the displayed drive and layout. No typing required.");
 let plan=match &sizes{Ok(s)=>storage::make_plan(d,&self.profile.partitions,s,&phrase,self.erase_wd,self.ventoy),Err(e)=>Err(e.clone())};
 if let Err(e)=&plan{ui.label(e);}
 if ui.add_enabled(plan.is_ok()&&self.storage_job.is_none()&&self.image_job.is_none()&&self.scan_job.is_none(),egui::Button::new(if self.ventoy{"BUILD MULTIBOOT DRIVE (TEST)"}else if self.erase_wd{"ERASE WD AND BUILD STORAGE"}else{"CREATE STORAGE PARTITIONS"})).clicked(){
 if let Ok(plan)=plan{
 let result=rfd::MessageDialog::new().set_title("Confirm SlothBoot drive build").set_level(rfd::MessageLevel::Warning).set_description(&plan.summary()).set_buttons(rfd::MessageButtons::YesNo).show();
 if result==rfd::MessageDialogResult::Yes{let(tx,rx)=std::sync::mpsc::channel();self.storage_job=Some(rx);self.status="Checking target and creating storage volumes... Do not unplug the disk.".into();std::thread::spawn(move||{let _=tx.send(storage::execute(plan));});}else{self.status="Build cancelled. Nothing written.".into();}
 }
 }
 }else{ui.label("Select a detected physical USB disk first.");}
 if self.storage_job.is_some(){ui.spinner();ui.label("Storage operation running. Do not disconnect or close.");}}
 }
 ui.separator();ui.horizontal(|ui|{if ui.button("Save profile").clicked(){if let Some(p)=rfd::FileDialog::new().set_file_name("slothboot.json").save_file(){self.status=match serde_json::to_vec_pretty(&self.profile).map_err(|e|e.to_string()).and_then(|b|std::fs::write(p,b).map_err(|e|e.to_string())){Ok(())=>"Profile saved".into(),Err(e)=>e};}}if ui.button("Load profile").clicked(){if let Some(p)=rfd::FileDialog::new().add_filter("Profile",&["json"]).pick_file(){match std::fs::read(p).map_err(|e|e.to_string()).and_then(|b|serde_json::from_slice::<Profile>(&b).map_err(|e|e.to_string())){Ok(p)=>{self.profile=p;self.status="Profile loaded".into()},Err(e)=>self.status=e}}}});ui.label(&self.status);
 }); }); }}
fn main()->eframe::Result<()> {eframe::run_native("SlothBoot Studio",eframe::NativeOptions{viewport:egui::ViewportBuilder::default().with_inner_size([1100.0,820.0]).with_min_inner_size([650.0,520.0]),..Default::default()},Box::new(|_|Ok(Box::new(App::default()))))}
#[cfg(test)] mod tests {use super::*;#[test]fn rejects_overflow(){let p=Partition{gib:100,..Default::default()};assert!(allocation(32,&[p]).is_err());}#[test]fn splits_remaining(){let p=Partition{remaining:true,..Default::default()};assert_eq!(allocation(101,&[p.clone(),p]).unwrap(),vec![50,49]);}#[test]fn fixed(){assert_eq!(allocation(32,&[Partition::default()]).unwrap(),vec![16]);}}
