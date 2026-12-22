mod spotify;

use std::sync::{Arc, Mutex};
use tauri::Manager;

#[derive(Clone, serde::Deserialize)]
struct HitRect {
  left: f64,
  top: f64,
  right: f64,
  bottom: f64,
}

impl HitRect {
  fn contains(&self, x: f64, y: f64) -> bool {
    x >= self.left && x <= self.right && y >= self.top && y <= self.bottom
  }
}

#[derive(Default)]
struct HitRegion {
  minimal_bg: bool,
  mask_rect: Option<HitRect>,
  mask_w: usize,
  mask_h: usize,
  mask_bits: Vec<u8>,
  extra_rects: Vec<HitRect>,
}

impl HitRegion {
  fn is_hittable(&self, x: f64, y: f64) -> bool {
    if !self.minimal_bg {
      return true;
    }
    if self.extra_rects.iter().any(|r| r.contains(x, y)) {
      return true;
    }
    if let Some(ref r) = self.mask_rect {
      if r.contains(x, y) {
        let w = r.right - r.left;
        let h = r.bottom - r.top;
        if w > 0.0 && h > 0.0 && self.mask_w > 0 && self.mask_h > 0 && self.mask_bits.len() == self.mask_w * self.mask_h {
          let col = (((x - r.left) / w) * self.mask_w as f64).floor().clamp(0.0, (self.mask_w - 1) as f64) as usize;
          let row = (((y - r.top) / h) * self.mask_h as f64).floor().clamp(0.0, (self.mask_h - 1) as f64) as usize;
          return self.mask_bits[row * self.mask_w + col] != 0;
        }
        return true;
      }
    }
    false
  }
}

#[tauri::command]
fn update_hit_region(
  state: tauri::State<'_, Arc<Mutex<HitRegion>>>,
  minimal_bg: bool,
  mask_rect: Option<HitRect>,
  mask_w: usize,
  mask_h: usize,
  mask_bits: Vec<u8>,
  extra_rects: Vec<HitRect>,
) {
  if let Ok(mut guard) = state.lock() {
    guard.minimal_bg = minimal_bg;
    guard.mask_rect = mask_rect;
    guard.mask_w = mask_w;
    guard.mask_h = mask_h;
    guard.mask_bits = mask_bits;
    guard.extra_rects = extra_rects;
  }
}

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
  let hit_region = Arc::new(Mutex::new(HitRegion::default()));

  tauri::Builder::default()
    .manage(Arc::clone(&hit_region))
    .plugin(tauri_plugin_process::init())
    .invoke_handler(tauri::generate_handler![
      spotify::get_spotify_state,
      spotify::spotify_control,
      spotify::set_loopback_active,
      pick_audio_files,
      update_hit_region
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
    .setup(move |app| {
      #[cfg(desktop)]
      app.handle().plugin(tauri_plugin_updater::Builder::new().build())?;

      spotify::start_spotify_services(app.handle().clone());

      #[cfg(target_os = "windows")]
      if let Some(main_win) = app.get_webview_window("main") {
        let hit_state = Arc::clone(&hit_region);
        std::thread::spawn(move || {
          use windows::Win32::Foundation::POINT;
          use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
          use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

          let mut ignoring = false;
          loop {
            std::thread::sleep(std::time::Duration::from_millis(35));
            if !main_win.is_visible().unwrap_or(false) || main_win.is_minimized().unwrap_or(false) {
              continue;
            }
            let lbutton_down = unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 };
            if !ignoring && lbutton_down {
              continue;
            }
            let mut pt = POINT::default();
            if unsafe { GetCursorPos(&mut pt) }.is_err() {
              continue;
            }
            let Ok(pos) = main_win.inner_position() else { continue };
            let Ok(size) = main_win.inner_size() else { continue };
            let Ok(scale) = main_win.scale_factor() else { continue };
            if scale <= 0.0 {
              continue;
            }
            let lx = (pt.x as f64 - pos.x as f64) / scale;
            let ly = (pt.y as f64 - pos.y as f64) / scale;
            let win_w = size.width as f64 / scale;
            let win_h = size.height as f64 / scale;

            let should_ignore = if let Ok(guard) = hit_state.lock() {
              if !guard.minimal_bg {
                false
              } else if lx < 0.0 || ly < 0.0 || lx >= win_w || ly >= win_h {
                true
              } else {
                !guard.is_hittable(lx, ly)
              }
            } else {
              false
            };

            if should_ignore != ignoring {
              if main_win.set_ignore_cursor_events(should_ignore).is_ok() {
                ignoring = should_ignore;
              }
            }
          }
        });
      }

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
