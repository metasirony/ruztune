use jni::{
    objects::{JObject, JString, JValue},
    JNIEnv,
};
use ruztune_core::{PlatformBridge, PlayerCommand, PlayerState};
use std::sync::OnceLock;
use tauri::{async_runtime::Sender, AppHandle, Manager};

pub struct Android(pub AppHandle);

static COMMANDS: OnceLock<Sender<PlayerCommand>> = OnceLock::new();

pub fn set_commands(sender: Sender<PlayerCommand>) {
    COMMANDS.set(sender).expect("one player server per process");
}

impl Android {
    fn dispatch(&self, message: String) {
        if let Some(window) = self.0.get_webview_window("main") {
            let _ = window.with_webview(move |view| {
                view.jni_handle().exec(move |env, activity, _| {
                    let result = env.with_local_frame(4, |env| {
                        let text = env.new_string(message)?;
                        env.call_method(
                            activity,
                            "onPlayerMessage",
                            "(Ljava/lang/String;)V",
                            &[JValue::Object(&text)],
                        )?;
                        Ok::<_, jni::errors::Error>(())
                    });
                    if let Err(error) = result {
                        let _ = env.exception_clear();
                        eprintln!("Android player bridge: {error}");
                    }
                });
            });
        }
    }
}

impl PlatformBridge for Android {
    fn open_vk_login(&self) {
        self.dispatch("vk-login".into());
    }

    fn on_player_sync(&self, state: PlayerState) {
        // Keep artwork and arbitrary frontend fields out of the Android bridge.
        self.dispatch(
            serde_json::json!({
                "title": state.title, "artist": state.artist, "album": state.album,
                "playing": state.is_playing, "radio": state.is_radio,
                "position": state.current_time, "duration": state.duration
            })
            .to_string(),
        );
    }
}

#[no_mangle]
pub extern "system" fn Java_app_ruztune_player_MediaPlaybackService_playerCommand(
    mut env: JNIEnv,
    _service: JObject,
    message: JString,
) {
    if let (Some(queue), Ok(raw)) = (COMMANDS.get(), env.get_string(&message)) {
        let json: String = raw.into();
        if let Ok(command) = serde_json::from_str(&json) {
            let _ = queue.try_send(command);
        }
    }
}
