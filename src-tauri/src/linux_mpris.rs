//! The MPRIS player uses local callbacks. Keep them on one thread and
//! coalesce snapshots so a slow session bus never blocks HTTP requests.
use mpris_server::{zbus, Metadata, PlaybackStatus, Player, Time, TrackId};
use ruztune_core::{PlayerCommand, PlayerState};
use tokio::sync::{mpsc, watch};
use url::Url;

pub fn start(commands: mpsc::Sender<PlayerCommand>, states: watch::Receiver<PlayerState>) {
    std::thread::spawn(move || {
        if let Err(error) = tauri::async_runtime::block_on(serve(commands, states)) {
            eprintln!("MPRIS unavailable: {error}");
        }
    });
}

fn time(seconds: f64) -> Time {
    Time::from_micros((seconds.max(0.) * 1_000_000.).round() as i64)
}

fn artwork(cover: &str) -> Option<Url> {
    let url = Url::parse(cover)
        .or_else(|_| Url::from_file_path(cover))
        .ok()?;
    match url.scheme() {
        "http" | "https" => Some(url),
        "file" if url.to_file_path().is_ok() => Some(url),
        _ => None,
    }
}

fn metadata(state: &PlayerState) -> Metadata {
    if state.id.is_empty() {
        return Metadata::default();
    }
    // Encode arbitrary VK/local IDs as a valid D-Bus object path component.
    let id: String = state.id.bytes().map(|b| format!("{b:02x}")).collect();
    let path = format!("/app/ruztune/track/{id}");
    let mut data = Metadata::builder()
        .trackid(TrackId::try_from(path.as_str()).unwrap())
        .title(&state.title)
        .artist([&state.artist])
        .album(&state.album);
    if state.duration > 0. && !state.is_radio {
        data = data.length(time(state.duration));
    }
    if let Some(cover) = state.cover.as_deref().and_then(artwork) {
        data = data.art_url(cover.to_string());
    }
    data.build()
}

fn send(queue: &mpsc::Sender<PlayerCommand>, command: PlayerCommand) {
    if let Err(error) = queue.try_send(command) {
        eprintln!("MPRIS command dropped: {error}");
    }
}

async fn serve(
    commands: mpsc::Sender<PlayerCommand>,
    mut states: watch::Receiver<PlayerState>,
) -> zbus::Result<()> {
    let player = Player::builder("ruztune")
        .identity("RuzTune")
        .can_play(true)
        .can_pause(true)
        .can_go_previous(true)
        .can_go_next(true)
        .build()
        .await?;
    let bind = |command: PlayerCommand| {
        let queue = commands.clone();
        move |_: &Player| send(&queue, command.clone())
    };
    player.connect_play(bind(PlayerCommand::Resume));
    player.connect_pause(bind(PlayerCommand::Pause));
    player.connect_play_pause(bind(PlayerCommand::Play));
    player.connect_next(bind(PlayerCommand::Next));
    player.connect_previous(bind(PlayerCommand::Prev));
    player.connect_stop(bind(PlayerCommand::Pause));

    let queue = commands.clone();
    player.connect_seek(move |player, offset| {
        if let Some(length) = player.metadata().length() {
            let target = player
                .position()
                .as_micros()
                .saturating_add(offset.as_micros());
            let command = if target > length.as_micros() {
                PlayerCommand::Next
            } else {
                PlayerCommand::Seek {
                    position: target.max(0) as f64 / 1_000_000.,
                }
            };
            send(&queue, command);
        }
    });
    player.connect_set_position(move |player, id, position| {
        let data = player.metadata();
        if data.trackid().as_ref() == Some(id)
            && position.as_micros() >= 0
            && data.length().is_some_and(|length| position <= length)
        {
            send(
                &commands,
                PlayerCommand::Seek {
                    position: position.as_micros() as f64 / 1_000_000.,
                },
            );
        }
    });

    let updates = async {
        let mut last = std::time::Instant::now();
        loop {
            let state = states.borrow_and_update().clone();
            let data = metadata(&state);
            let position = time(state.current_time);
            let elapsed = if player.playback_status() == PlaybackStatus::Playing {
                last.elapsed().as_secs_f64()
            } else {
                0.
            };
            last = std::time::Instant::now();
            let expected = player.position().as_micros() as f64 / 1_000_000. + elapsed;
            let jumped = player.metadata().trackid() == data.trackid()
                && (state.current_time - expected).abs() > 1.;
            player.set_position(position);
            player.set_can_seek(data.length().is_some()).await?;
            player.set_metadata(data).await?;
            player
                .set_playback_status(if state.id.is_empty() {
                    PlaybackStatus::Stopped
                } else if state.is_playing {
                    PlaybackStatus::Playing
                } else {
                    PlaybackStatus::Paused
                })
                .await?;
            if jumped {
                player.seeked(position).await?;
            }
            if states.changed().await.is_err() {
                return Ok(());
            }
        }
    };
    tokio::select! {
        _ = player.run() => Ok(()),
        result = updates => result,
    }
}

#[test]
fn track_metadata() {
    let mut state = PlayerState {
        id: "vk_-1/2".into(),
        cover: Some("/tmp/album art.png".into()),
        duration: 12.345,
        ..Default::default()
    };
    let data = metadata(&state);
    assert_eq!(data.length().unwrap().as_micros(), 12_345_000);
    assert_eq!(
        data.art_url().unwrap().as_str(),
        "file:///tmp/album%20art.png"
    );
    state.is_radio = true;
    state.cover = Some("data:image/png;base64,AA".into());
    assert!(metadata(&state).length().is_none());
    assert!(metadata(&state).art_url().is_none());
}
