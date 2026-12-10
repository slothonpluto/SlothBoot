#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod model;
mod discovery;
mod planner;
mod storage;
mod disk_image;
mod app;
mod updater;
fn main()->eframe::Result<()> {let mut args=std::env::args().skip(1);if args.next().as_deref()==Some("--verify-build"){let expected=args.next().and_then(|s|s.parse::<u64>().ok());std::process::exit(if expected==Some(updater::installed_build())&&updater::installed_build()>0{0}else{1});}let _lock=match updater::lock_installation(){Ok(lock)=>lock,Err(e)=>{rfd::MessageDialog::new().set_title("SlothBoot").set_description(&e).set_level(rfd::MessageLevel::Warning).show();return Ok(())}};eframe::run_native("SlothBoot Studio",eframe::NativeOptions{viewport:eframe::egui::ViewportBuilder::default().with_inner_size([1100.0,820.0]).with_min_inner_size([650.0,520.0]),..Default::default()},Box::new(|_|Ok(Box::new(app::App::default()))))}
