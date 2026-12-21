#[cfg(target_os = "windows")]
fn trim_process_working_set() {
  unsafe extern "system" {
    fn GetCurrentProcess() -> *mut core::ffi::c_void;
    fn SetProcessWorkingSetSize(
      h_process: *mut core::ffi::c_void,
      dw_minimum_working_set_size: usize,
      dw_maximum_working_set_size: usize,
    ) -> i32;
  }
  unsafe {
    let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
  }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  tauri::Builder::default()
    .plugin(tauri_plugin_process::init())
    .on_window_event(|window, event| {
      #[cfg(target_os = "windows")]
      if let tauri::WindowEvent::Resized(_) = event {
        if window.is_minimized().unwrap_or(false) {
          trim_process_working_set();
        }
      }
    })
    .setup(|app| {
      #[cfg(desktop)]
      app.handle().plugin(tauri_plugin_updater::Builder::new().build())?;

      if cfg!(debug_assertions) {
        app.handle().plugin(
          tauri_plugin_log::Builder::default()
            .level(log::LevelFilter::Info)
            .build(),
        )?;
      }

      #[cfg(all(desktop, not(debug_assertions)))]
      {
        let handle = app.handle().clone();
        tauri::async_runtime::spawn(async move {
          if let Err(err) = check_and_apply_update(handle).await {
            log::warn!("Silent auto-update check skipped: {}", err);
          }
        });
      }

      Ok(())
    })
    .run(tauri::generate_context!())
    .expect("error while building tauri application");
}

#[cfg(all(desktop, not(debug_assertions)))]
async fn check_and_apply_update(app: tauri::AppHandle) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
  use tauri_plugin_updater::UpdaterExt;

  let updater = app.updater()?;
  if let Some(update) = updater.check().await? {
    log::info!("Update {} found, downloading silently...", update.version);
    update
      .download_and_install(|_chunk, _total| {}, || {})
      .await?;
    log::info!("Update installed, restarting ReviveKo...");
    app.restart();
  }
  Ok(())
}
