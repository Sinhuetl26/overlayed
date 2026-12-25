use serde::{Deserialize, Serialize};
use std::{
  path::PathBuf,
  sync::{Condvar, Mutex},
};
use tauri::{AppHandle, Manager, State};

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Filter {
  enabled: bool,
  games: Vec<String>,
}

impl Filter {
  fn allows(&self, active: Option<&str>) -> bool {
    !self.enabled
      || active.is_some_and(|name| {
        self
          .games
          .iter()
          .any(|game| game.to_lowercase() == name.to_lowercase())
      })
  }
}

pub struct Controller {
  file: PathBuf,
  current: Mutex<Filter>,
  changed: Condvar,
}

#[tauri::command]
pub fn game_filter(state: State<Controller>) -> Filter {
  state.current.lock().unwrap().clone()
}

#[tauri::command]
pub fn save_game_filter(state: State<Controller>, filter: Filter) -> Result<(), String> {
  let mut current = state.current.lock().unwrap();
  let bytes = serde_json::to_vec(&filter).map_err(|e| e.to_string())?;
  if let Some(dir) = state.file.parent() {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
  }
  let tmp = state.file.with_extension("tmp");
  std::fs::write(&tmp, bytes)
    .and_then(|_| std::fs::rename(tmp, &state.file))
    .map_err(|e| e.to_string())?;
  *current = filter;
  state.changed.notify_one();
  Ok(())
}

#[tauri::command]
pub fn running_games() -> Vec<String> {
  #[cfg(windows)]
  return native::windows();
  #[cfg(not(windows))]
  Vec::new()
}

#[cfg(windows)]
pub fn enabled(app: &AppHandle) -> bool {
  app.state::<Controller>().current.lock().unwrap().enabled
}

#[cfg(windows)]
pub fn start(window: &tauri::WebviewWindow) -> anyhow::Result<()> {
  use std::{fs, time::Duration};
  let dir = window.app_handle().path().app_config_dir()?;

  let file = dir.join("foreground-games.json");
  let filter = fs::read(&file)
    .ok()
    .and_then(|b| serde_json::from_slice(&b).ok())
    .unwrap_or_default();
  window.app_handle().manage(Controller {
    file,
    current: Mutex::new(filter),
    changed: Condvar::new(),
  });
  let app = window.app_handle().clone();
  let hwnd = window.hwnd()?.0 as isize;
  std::thread::spawn(move || {
    let state = app.state::<Controller>();
    let mut filter = state.current.lock().unwrap();
    loop {
      if !filter.enabled {
        native::set_visible(hwnd, true);
        // No timer or foreground queries in manual mode.
        filter = state.changed.wait_while(filter, |f| !f.enabled).unwrap();
        continue;
      }
      let active = native::foreground();
      native::set_visible(hwnd, filter.allows(active.as_deref()));
      filter = state
        .changed
        .wait_timeout(filter, Duration::from_millis(250))
        .unwrap()
        .0;
    }
  });
  Ok(())
}

#[cfg(windows)]
mod native {
  use windows_sys::Win32::{
    Foundation::{CloseHandle, BOOL, HWND, LPARAM},
    System::Threading::{
      OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    },
    UI::WindowsAndMessaging::*,
  };

  fn executable(hwnd: HWND) -> Option<String> {
    if hwnd == 0 {
      return None;
    }
    let mut pid = 0;
    let mut path = [0u16; 32768];
    let mut len = path.len() as u32;
    // Only query the image path. Protected or disappearing windows are not matches.
    unsafe {
      GetWindowThreadProcessId(hwnd, &mut pid);
      if pid == 0 || pid == std::process::id() {
        return None;
      }
      let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
      if handle == 0 {
        return None;
      }
      let ok = QueryFullProcessImageNameW(handle, 0, path.as_mut_ptr(), &mut len);
      CloseHandle(handle);
      if ok == 0 {
        return None;
      }
    }
    let full = String::from_utf16(&path[..len as usize]).ok()?;
    Some(full.rsplit('\\').next()?.to_owned())
  }

  pub fn foreground() -> Option<String> {
    let hwnd = unsafe { GetForegroundWindow() };
    let name = executable(hwnd)?;
    (hwnd == unsafe { GetForegroundWindow() }).then_some(name)
  }

  pub fn windows() -> Vec<String> {
    unsafe extern "system" fn collect(hwnd: HWND, data: LPARAM) -> BOOL {
      if IsWindowVisible(hwnd) != 0 {
        if let Some(name) = executable(hwnd) {
          // EnumWindows calls this synchronously while names is alive.
          (*(data as *mut Vec<String>)).push(name);
        }
      }
      1
    }
    let mut names: Vec<String> = Vec::new();
    unsafe {
      EnumWindows(Some(collect), &mut names as *mut _ as LPARAM);
    }
    names.sort_by_cached_key(|s| s.to_lowercase());
    names.dedup_by(|a, b| a.to_lowercase() == b.to_lowercase());
    names
  }

  pub fn set_visible(hwnd: HWND, visible: bool) {
    unsafe {
      if (IsWindowVisible(hwnd) != 0) != visible {
        ShowWindowAsync(hwnd, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
      }
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn foreground_only() {
    let mut filter = Filter::default();
    assert!(filter.allows(None));
    filter.enabled = true;
    assert!(!filter.allows(Some("NMS.exe")));
    filter.games.push("NMS.exe".into());
    assert!(filter.allows(Some("nms.EXE")));
    assert!(!filter.allows(Some("otherNMS.exe")));
    assert!(!filter.allows(None));
    filter.enabled = false;
    assert!(filter.allows(Some("other.exe")));
  }
}
