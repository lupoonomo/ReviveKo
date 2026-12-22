use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use rustfft::{num_complex::Complex, FftPlanner};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

#[derive(Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SpotifyState {
  pub detected: bool,
  pub playing: bool,
  pub title: String,
  pub artist: String,
  pub album: String,
  pub position: f64,
  pub duration: f64,
  pub cover_data_url: Option<String>,
}

impl Default for SpotifyState {
  fn default() -> Self {
    Self {
      detected: false,
      playing: false,
      title: String::new(),
      artist: String::new(),
      album: String::new(),
      position: 0.0,
      duration: 0.0,
      cover_data_url: None,
    }
  }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpotifyStateEvent {
  pub detected: bool,
  pub playing: bool,
  pub title: String,
  pub artist: String,
  pub album: String,
  pub position: f64,
  pub duration: f64,
  pub cover_changed: bool,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub cover_data_url: Option<String>,
}

static LOOPBACK_ACTIVE: AtomicBool = AtomicBool::new(false);
static WINDOW_MINIMIZED: AtomicBool = AtomicBool::new(false);
static CURRENT_SPOTIFY_STATE: std::sync::LazyLock<Mutex<SpotifyState>> =
  std::sync::LazyLock::new(|| Mutex::new(SpotifyState::default()));

pub fn set_window_minimized(minimized: bool) {
  WINDOW_MINIMIZED.store(minimized, Ordering::Relaxed);
}

#[tauri::command]
pub async fn get_spotify_state() -> SpotifyState {
  CURRENT_SPOTIFY_STATE
    .lock()
    .map(|g| g.clone())
    .unwrap_or_default()
}

#[tauri::command]
pub fn set_loopback_active(active: bool) {
  LOOPBACK_ACTIVE.store(active, Ordering::Relaxed);
}

#[tauri::command]
pub async fn spotify_control(action: String) -> Result<(), String> {
  #[cfg(target_os = "windows")]
  {
    tauri::async_runtime::spawn_blocking(move || control_spotify_smtc(&action))
      .await
      .map_err(|e| e.to_string())?
  }
  #[cfg(not(target_os = "windows"))]
  {
    let _ = action;
    Err("Spotify SMTC is only supported on Windows".into())
  }
}

pub fn start_spotify_services(app: AppHandle) {
  #[cfg(target_os = "windows")]
  {
    let app_smtc = app.clone();
    std::thread::spawn(move || {
      run_smtc_watcher(app_smtc);
    });

    let app_viz = app;
    std::thread::spawn(move || {
      run_wasapi_loopback(app_viz);
    });
  }
  #[cfg(not(target_os = "windows"))]
  {
    let _ = app;
  }
}

#[cfg(target_os = "windows")]
fn find_spotify_session(
  manager: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager,
) -> Result<Option<windows::Media::Control::GlobalSystemMediaTransportControlsSession>, ()> {
  let sessions = manager.GetSessions().map_err(|_| ())?;
  let count = sessions.Size().map_err(|_| ())?;
  for i in 0..count {
    if let Ok(session) = sessions.GetAt(i) {
      if let Ok(app_id) = session.SourceAppUserModelId() {
        let id_lower = app_id.to_string().to_lowercase();
        if id_lower.contains("spotify") {
          return Ok(Some(session));
        }
      }
    }
  }
  Ok(None)
}

#[cfg(target_os = "windows")]
fn control_spotify_smtc(action: &str) -> Result<(), String> {
  use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager;
  use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

  let com_init = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() };
  let result = (|| -> Result<(), String> {
    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
      .map_err(|e| e.to_string())?
      .get()
      .map_err(|e| e.to_string())?;
    let session = find_spotify_session(&manager)
      .ok()
      .flatten()
      .ok_or("Spotify session not found")?;
    match action {
      "play_pause" => {
        let _ = session.TryTogglePlayPauseAsync().map_err(|e| e.to_string())?.get();
      }
      "play" => {
        let _ = session.TryPlayAsync().map_err(|e| e.to_string())?.get();
      }
      "pause" => {
        let _ = session.TryPauseAsync().map_err(|e| e.to_string())?.get();
      }
      "next" => {
        let _ = session.TrySkipNextAsync().map_err(|e| e.to_string())?.get();
      }
      "prev" => {
        let _ = session.TrySkipPreviousAsync().map_err(|e| e.to_string())?.get();
      }
      _ => return Err(format!("Unknown action: {action}")),
    }
    Ok(())
  })();
  if com_init {
    unsafe {
      CoUninitialize();
    }
  }
  result
}

#[cfg(target_os = "windows")]
fn read_thumbnail_data_url(
  thumb_ref: &windows::Storage::Streams::IRandomAccessStreamReference,
) -> Option<String> {
  use windows::Storage::Streams::{Buffer, InputStreamOptions};

  let stream = thumb_ref.OpenReadAsync().ok()?.get().ok()?;
  let size = stream.Size().ok()? as u32;
  if size == 0 || size > 2_000_000 {
    return None;
  }
  let buffer = Buffer::Create(size).ok()?;
  let read_buf = stream
    .ReadAsync(&buffer, size, InputStreamOptions::None)
    .ok()?
    .get()
    .ok()?;
  let len = read_buf.Length().ok()? as usize;
  if len == 0 {
    return None;
  }

  let reader = windows::Storage::Streams::DataReader::FromBuffer(&read_buf).ok()?;
  let mut bytes = vec![0u8; len];
  reader.ReadBytes(&mut bytes).ok()?;

  let mime = if bytes.starts_with(b"\x89PNG") {
    "image/png"
  } else {
    "image/jpeg"
  };
  Some(format!("data:{};base64,{}", mime, BASE64.encode(&bytes)))
}

#[cfg(target_os = "windows")]
fn run_smtc_watcher(app: AppHandle) {
  use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
  };
  use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

  unsafe {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
  }

  let mut last_state = SpotifyState::default();
  let mut last_track_key = String::new();
  let mut last_emitted_track_key = String::new();
  let mut last_emit_time = Instant::now();
  let mut last_emitted_pos = 0.0f64;
  let mut last_raw_pos = 0.0f64;
  let mut cached_cover: Option<String> = None;
  let mut cached_manager: Option<GlobalSystemMediaTransportControlsSessionManager> = None;

  loop {
    if WINDOW_MINIMIZED.load(Ordering::Relaxed) {
      std::thread::sleep(Duration::from_millis(500));
      continue;
    }

    if cached_manager.is_none() {
      cached_manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .ok()
        .and_then(|op| op.get().ok());
    }

    let mut manager_failed = false;
    let next_state = (|| -> Option<SpotifyState> {
      let manager = cached_manager.as_ref()?;
      let session = match find_spotify_session(manager) {
        Ok(Some(s)) => s,
        Ok(None) => return None,
        Err(()) => {
          manager_failed = true;
          return None;
        }
      };

      let playback_info = session.GetPlaybackInfo().ok()?;
      let status = playback_info.PlaybackStatus().ok()?;
      let playing = status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;

      let props = session.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
      let title = props.Title().map(|s| s.to_string()).unwrap_or_default();
      let artist = props.Artist().map(|s| s.to_string()).unwrap_or_default();
      let album = props.AlbumTitle().map(|s| s.to_string()).unwrap_or_default();

      let track_key = format!("{}|{}|{}", title, artist, album);
      if track_key != last_track_key {
        last_track_key = track_key;
        cached_cover = props
          .Thumbnail()
          .ok()
          .and_then(|t| read_thumbnail_data_url(&t));
      }

      let (position, duration) = if let Ok(tl) = session.GetTimelineProperties() {
        let pos_ticks = tl.Position().map(|t| t.Duration).unwrap_or(0);
        let end_ticks = tl.EndTime().map(|t| t.Duration).unwrap_or(0);
        let pos = (pos_ticks.max(0) as f64) / 10_000_000.0;
        let dur = (end_ticks.max(0) as f64) / 10_000_000.0;
        (pos, dur)
      } else {
        (0.0, 0.0)
      };

      Some(SpotifyState {
        detected: !title.is_empty() || !artist.is_empty(),
        playing,
        title,
        artist,
        album,
        position,
        duration,
        cover_data_url: cached_cover.clone(),
      })
    })()
    .unwrap_or_default();

    if manager_failed {
      cached_manager = None;
    }

    if !next_state.detected {
      last_track_key.clear();
      cached_cover = None;
    }

    let meta_changed = next_state.detected != last_state.detected
      || next_state.playing != last_state.playing
      || next_state.title != last_state.title
      || next_state.artist != last_state.artist
      || next_state.album != last_state.album
      || (next_state.duration - last_state.duration).abs() > 0.25;

    let cover_changed = next_track_key_changed(&last_track_key, &last_emitted_track_key, next_state.detected)
      || next_state.cover_data_url != last_state.cover_data_url;

    let expected_pos = if next_state.playing && last_state.playing {
      (last_emitted_pos + last_emit_time.elapsed().as_secs_f64())
        .min(if next_state.duration > 0.0 { next_state.duration } else { f64::INFINITY })
    } else {
      last_emitted_pos
    };
    let raw_pos_changed = (next_state.position - last_raw_pos).abs() > 0.15;
    let pos_jumped = raw_pos_changed && (next_state.position - expected_pos).abs() > 1.5;
    let periodic_sync = next_state.detected
      && next_state.playing
      && last_emit_time.elapsed() >= Duration::from_secs(5);

    if next_state != last_state {
      if let Ok(mut guard) = CURRENT_SPOTIFY_STATE.lock() {
        *guard = next_state.clone();
      }
      last_state = next_state.clone();
    }

    if meta_changed || cover_changed || pos_jumped || periodic_sync {
      let track_changed = last_track_key != last_emitted_track_key;
      let emit_pos = if track_changed || pos_jumped || !next_state.playing || raw_pos_changed {
        next_state.position
      } else {
        expected_pos
      };
      last_emitted_track_key = if next_state.detected {
        last_track_key.clone()
      } else {
        String::new()
      };
      last_emitted_pos = emit_pos;
      last_raw_pos = next_state.position;
      last_emit_time = Instant::now();

      let evt = SpotifyStateEvent {
        detected: next_state.detected,
        playing: next_state.playing,
        title: next_state.title.clone(),
        artist: next_state.artist.clone(),
        album: next_state.album.clone(),
        position: emit_pos,
        duration: next_state.duration,
        cover_changed,
        cover_data_url: if cover_changed {
          next_state.cover_data_url.clone()
        } else {
          None
        },
      };
      let _ = app.emit("spotify-state", &evt);
    }

    std::thread::sleep(Duration::from_millis(500));
  }
}

#[cfg(target_os = "windows")]
fn next_track_key_changed(current: &str, emitted: &str, detected: bool) -> bool {
  if !detected {
    !emitted.is_empty()
  } else {
    current != emitted
  }
}

#[cfg(target_os = "windows")]
fn run_wasapi_loopback(app: AppHandle) {
  use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

  unsafe {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
  }

  loop {
    if !LOOPBACK_ACTIVE.load(Ordering::Relaxed) || WINDOW_MINIMIZED.load(Ordering::Relaxed) {
      std::thread::sleep(Duration::from_millis(150));
      continue;
    }

    if let Err(err) = capture_loopback_session(&app) {
      log::warn!("WASAPI loopback session ended/retrying: {}", err);
      std::thread::sleep(Duration::from_millis(500));
    }
  }
}

#[cfg(target_os = "windows")]
fn capture_loopback_session(app: &AppHandle) -> Result<(), String> {
  use windows::Win32::Media::Audio::{
    eMultimedia, eRender, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator,
    MMDeviceEnumerator, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, WAVEFORMATEX,
  };
  use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL};

  const FFT_SIZE: usize = 512;
  const WAVE_FORMAT_PCM: u16 = 1;
  const WAVE_FORMAT_IEEE_FLOAT: u16 = 3;
  const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;

  unsafe {
    let enumerator: IMMDeviceEnumerator =
      CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
    let device = enumerator
      .GetDefaultAudioEndpoint(eRender, eMultimedia)
      .map_err(|e| e.to_string())?;
    let audio_client: IAudioClient = device.Activate(CLSCTX_ALL, None).map_err(|e| e.to_string())?;

    let mix_fmt_ptr = audio_client.GetMixFormat().map_err(|e| e.to_string())?;
    let mix_fmt: WAVEFORMATEX = *mix_fmt_ptr;
    let channels = mix_fmt.nChannels.max(1) as usize;
    let bits_per_sample = mix_fmt.wBitsPerSample;
    let format_tag = mix_fmt.wFormatTag;

    // 100ms buffer in 100ns units
    audio_client
      .Initialize(
        AUDCLNT_SHAREMODE_SHARED,
        AUDCLNT_STREAMFLAGS_LOOPBACK,
        1_000_000,
        0,
        mix_fmt_ptr,
        None,
      )
      .map_err(|e| {
        CoTaskMemFree(Some(mix_fmt_ptr as *const _));
        e.to_string()
      })?;
    CoTaskMemFree(Some(mix_fmt_ptr as *const _));

    let capture_client: IAudioCaptureClient =
      audio_client.GetService().map_err(|e| e.to_string())?;
    audio_client.Start().map_err(|e| e.to_string())?;

    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(FFT_SIZE);
    let hann: Vec<f32> = (0..FFT_SIZE)
      .map(|i| {
        0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / (FFT_SIZE - 1) as f32).cos())
      })
      .collect();

    let mut ring = vec![0.0f32; FFT_SIZE];
    let mut ring_pos = 0usize;
    let mut smoothed_freq = [0.0f32; 64];
    let mut fft_buf = vec![Complex { re: 0.0f32, im: 0.0f32 }; FFT_SIZE];
    let mut packed = [0u8; 320]; // 64 freq + 256 wave
    let mut encoded = String::with_capacity(432);
    let mut was_silent = false;
    let mut last_emit = Instant::now();

    while LOOPBACK_ACTIVE.load(Ordering::Relaxed) && !WINDOW_MINIMIZED.load(Ordering::Relaxed) {
      let mut packet_len = capture_client
        .GetNextPacketSize()
        .map_err(|e| e.to_string())?;
      while packet_len > 0 {
        let mut data_ptr: *mut u8 = std::ptr::null_mut();
        let mut num_frames: u32 = 0;
        let mut flags: u32 = 0;

        capture_client
          .GetBuffer(&mut data_ptr, &mut num_frames, &mut flags, None, None)
          .map_err(|e| e.to_string())?;

        let silent = (flags & 0x2) != 0; // AUDCLNT_BUFFERFLAGS_SILENT
        let frames = num_frames as usize;
        if silent || data_ptr.is_null() {
          for _ in 0..frames {
            ring[ring_pos] = 0.0;
            ring_pos = (ring_pos + 1) % FFT_SIZE;
          }
        } else if (format_tag == WAVE_FORMAT_IEEE_FLOAT || format_tag == WAVE_FORMAT_EXTENSIBLE)
          && bits_per_sample == 32
        {
          let samples = std::slice::from_raw_parts(data_ptr as *const f32, frames * channels);
          for frame in samples.chunks_exact(channels) {
            let mono: f32 = frame.iter().sum::<f32>() / channels as f32;
            ring[ring_pos] = mono.clamp(-1.0, 1.0);
            ring_pos = (ring_pos + 1) % FFT_SIZE;
          }
        } else if (format_tag == WAVE_FORMAT_PCM || format_tag == WAVE_FORMAT_EXTENSIBLE)
          && bits_per_sample == 16
        {
          let samples = std::slice::from_raw_parts(data_ptr as *const i16, frames * channels);
          for frame in samples.chunks_exact(channels) {
            let mono: f32 =
              frame.iter().map(|&s| s as f32 / 32768.0).sum::<f32>() / channels as f32;
            ring[ring_pos] = mono.clamp(-1.0, 1.0);
            ring_pos = (ring_pos + 1) % FFT_SIZE;
          }
        }

        let _ = capture_client.ReleaseBuffer(num_frames);
        packet_len = capture_client
          .GetNextPacketSize()
          .map_err(|e| e.to_string())?;
      }

      if last_emit.elapsed() >= Duration::from_millis(40) {
        last_emit = Instant::now();

        let mut max_freq = 0u8;
        for i in 0..FFT_SIZE {
          let sample = ring[(ring_pos + i) % FFT_SIZE];
          if i % 2 == 0 {
            packed[64 + i / 2] = (sample * 127.0 + 128.0).clamp(0.0, 255.0) as u8;
          }
          fft_buf[i] = Complex {
            re: sample * hann[i],
            im: 0.0,
          };
        }

        fft.process(&mut fft_buf);

        for i in 0..64 {
          // Pair bins (first 128 usable bins -> 64 output bins used by visualizers)
          let base = i * 2;
          let mag = (fft_buf[base].norm() + fft_buf[base + 1].norm())
            * 0.5
            / (FFT_SIZE as f32 * 0.25);
          let db = 20.0 * (mag.max(1e-6)).log10();
          let norm = ((db + 70.0) / 60.0).clamp(0.0, 1.0);
          let target = norm * 255.0;
          smoothed_freq[i] = smoothed_freq[i] * 0.65 + target * 0.35;
          let val = smoothed_freq[i].clamp(0.0, 255.0) as u8;
          packed[i] = val;
          if val > max_freq {
            max_freq = val;
          }
        }

        let is_silent = max_freq == 0;
        if !(is_silent && was_silent) {
          was_silent = is_silent;
          encoded.clear();
          BASE64.encode_string(&packed, &mut encoded);
          let _ = app.emit("audio-viz", &encoded);
        }
      }

      std::thread::sleep(Duration::from_millis(12));
    }

    let _ = audio_client.Stop();
    Ok(())
  }
}
