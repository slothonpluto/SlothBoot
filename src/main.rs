#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod model;
mod discovery;
mod planner;
mod storage;
mod disk_image;
mod app;
mod updater;
fn main()->eframe::Result<()> {eframe::run_native("SlothBoot Studio",eframe::NativeOptions{viewport:eframe::egui::ViewportBuilder::default().with_inner_size([1100.0,820.0]).with_min_inner_size([650.0,520.0]),..Default::default()},Box::new(|_|Ok(Box::new(app::App::default()))))}
