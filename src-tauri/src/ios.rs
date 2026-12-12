use ruztune_core::{PlatformBridge, PlayerCommand, PlayerState};
use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::OnceLock;
use tauri::{async_runtime::Sender, WebviewWindow};

pub struct Ios;

static COMMANDS: OnceLock<Sender<PlayerCommand>> = OnceLock::new();

extern "C" {
    fn ruztune_install(view: *mut c_void, send: extern "C" fn(*const c_char) -> i32);
    fn ruztune_sync(json: *const c_char);
    fn ruztune_login();
}

pub fn set_commands(commands: Sender<PlayerCommand>) {
    COMMANDS
        .set(commands)
        .expect("iOS player already installed");
}

extern "C" fn send(json: *const c_char) -> i32 {
    // Swift passes a borrowed NUL-terminated string for this call only.
    let bytes = unsafe { CStr::from_ptr(json) }.to_bytes();
    let Ok(command) = serde_json::from_slice::<PlayerCommand>(bytes) else {
        return 0;
    };
    COMMANDS
        .get()
        .is_some_and(|tx| tx.try_send(command).is_ok()) as i32
}

pub fn install(window: &WebviewWindow) -> tauri::Result<()> {
    // Wry configures inline playback and autoplay before constructing WKWebView.
    // with_webview runs on the UI thread. Swift keeps only a weak reference.
    window.with_webview(|view| unsafe { ruztune_install(view.inner(), send) })
}

impl PlatformBridge for Ios {
    fn on_player_sync(&self, state: PlayerState) {
        if let Ok(bytes) = serde_json::to_vec(&state) {
            if let Ok(json) = CString::new(bytes) {
                // Swift copies the bytes before dispatching onto the main queue.
                unsafe { ruztune_sync(json.as_ptr()) }
            }
        }
    }

    fn open_vk_login(&self) {
        unsafe { ruztune_login() }
    }
}
