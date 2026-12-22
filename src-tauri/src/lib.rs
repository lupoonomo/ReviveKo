mod spotify;

#[tauri::command]
async fn pick_audio_files() -> Vec<String> {
  #[cfg(target_os = "windows")]
  {
    tauri::async_runtime::spawn_blocking(|| {
      use windows::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, OFN_ALLOWMULTISELECT, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR,
        OPENFILENAMEW,
      };
      use windows::core::PCWSTR;

      let mut buf = vec![0u16; 32768];
      let filter: Vec<u16> = "Audio Files\0*.mp3;*.wav;*.ogg;*.m4a;*.flac;*.aac;*.webm\0All Files\0*.*\0\0"
        .encode_utf16()
        .collect();

      let mut ofn = OPENFILENAMEW::default();
      ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
      ofn.lpstrFilter = PCWSTR(filter.as_ptr());
      ofn.lpstrFile = windows::core::PWSTR(buf.as_mut_ptr());
      ofn.nMaxFile = buf.len() as u32;
      ofn.Flags = OFN_ALLOWMULTISELECT | OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR;

      let ok = unsafe { GetOpenFileNameW(&mut ofn).as_bool() };
      if !ok {
        return Vec::new();
      }

      let parts: Vec<String> = buf
        .split(|&c| c == 0)
        .take_while(|s| !s.is_empty())
        .map(String::from_utf16_lossy)
        .collect();

      if parts.is_empty() {
        Vec::new()
      } else if parts.len() == 1 {
        parts
      } else {
        let dir = std::path::Path::new(&parts[0]);
        parts[1..]
          .iter()
          .map(|name| dir.join(name).to_string_lossy().into_owned())
          .collect()
      }
    })
    .await
    .unwrap_or_default()
  }

  #[cfg(not(target_os = "windows"))]
  {
    Vec::new()
  }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  tauri::Builder::default()
    .plugin(tauri_plugin_process::init())
    .invoke_handler(tauri::generate_handler![
      spotify::get_spotify_state,
      spotify::spotify_control,
      spotify::set_loopback_active,
      pick_audio_files
    ])
    .on_window_event(|window, event| {
      match event {
        tauri::WindowEvent::Resized(_) | tauri::WindowEvent::Focused(_) => {
          let minimized = window.is_minimized().unwrap_or(false);
          spotify::set_window_minimized(minimized);
        }
        _ => {}
      }
    })
    .setup(|app| {
      #[cfg(desktop)]
      app.handle().plugin(tauri_plugin_updater::Builder::new().build())?;

      spotify::start_spotify_services(app.handle().clone());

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
