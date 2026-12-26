//! Optional Discord desktop IPC. No account token, web requests or audio.
use fastframe_now_playing::{Playback, State};
use serde_json::{Value, json};
use std::{io, sync::OnceLock, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::windows::named_pipe::{ClientOptions, NamedPipeClient},
    sync::watch,
    time::{sleep, timeout},
};

#[derive(Clone, PartialEq)]
struct Song {
    uri: String,
    title: String,
    artist: String,
}

fn activity(state: &State, enabled: bool) -> Option<Song> {
    if !enabled {
        return None;
    }
    let track = state.track.as_ref()?;
    if !matches!(state.playback, Playback::Playing) || !track.id.starts_with("spotify:track:") {
        return None;
    }
    Some(Song {
        uri: track.id.clone(),
        title: track.title.clone(),
        artist: track.artists.join(", "),
    })
}

pub(crate) fn update(state: &State, config: &std::path::Path, enabled: bool) {
    static TX: OnceLock<Option<watch::Sender<Option<Song>>>> = OnceLock::new();
    if !enabled && TX.get().is_none() {
        return;
    }
    let Some(tx) = TX.get_or_init(|| {
        let path = config.join("discord-app-id.txt");
        let (tx, rx) = watch::channel(None);
        std::thread::Builder::new()
            .name("discord-presence".into())
            .spawn(move || {
                let Ok(raw) = std::fs::read_to_string(path) else {
                    return;
                };
                let id = raw.trim();
                if !(17..=20).contains(&id.len()) || id.parse::<u64>().is_err() {
                    return;
                }
                if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    rt.block_on(run(id, rx));
                }
            })
            .ok()?;
        Some(tx)
    }) else {
        return;
    };
    if tx.is_closed() {
        return;
    }
    let next = activity(state, enabled);
    tx.send_if_modified(|prev| {
        if *prev == next {
            false
        } else {
            *prev = next;
            true
        }
    });
}

fn label(text: &str) -> String {
    let mut s = text.trim().to_owned();
    while s.len() > 128 {
        s.pop();
    }
    if s.chars().count() < 2 {
        format!("♫ {s}")
    } else {
        s
    }
}

fn command(song: Option<&Song>, nonce: u64) -> Value {
    let a = song.map(|s| json!({"type":2,"details":label(&s.title),"state":label(&s.artist)}));
    json!({"cmd":"SET_ACTIVITY","args":{"pid":std::process::id(),"activity":a},"nonce":nonce.to_string()})
}

async fn send(pipe: &mut NamedPipeClient, op: u32, data: &[u8]) -> io::Result<()> {
    pipe.write_u32_le(op).await?;
    pipe.write_u32_le(data.len() as u32).await?;
    pipe.write_all(data).await
}

async fn receive(pipe: &mut NamedPipeClient) -> io::Result<Value> {
    loop {
        let op = pipe.read_u32_le().await?;
        let len = pipe.read_u32_le().await?;
        if len > 65536 || !matches!(op, 1 | 3) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut bytes = vec![0; len as usize];
        pipe.read_exact(&mut bytes).await?;
        if op == 3 {
            send(pipe, 4, &bytes).await?;
            continue;
        }
        let frame: Value = serde_json::from_slice(&bytes)?;
        if frame["evt"] == "ERROR" {
            return Err(io::ErrorKind::InvalidData.into());
        }
        return Ok(frame);
    }
}

async fn connect(id: &str) -> io::Result<NamedPipeClient> {
    let mut pipe = ClientOptions::new().open(r"\\.\pipe\discord-ipc-0")?;
    send(
        &mut pipe,
        0,
        json!({"v":1,"client_id":id}).to_string().as_bytes(),
    )
    .await?;
    if receive(&mut pipe).await?["evt"] != "READY" {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(pipe)
}

async fn run(id: &str, mut rx: watch::Receiver<Option<Song>>) {
    let limit = Duration::from_secs(5);
    let mut nonce = 0u64;
    loop {
        if rx.wait_for(Option::is_some).await.is_err() {
            return;
        }
        if let Ok(Ok(mut pipe)) = timeout(limit, connect(id)).await {
            loop {
                let song = rx.borrow_and_update().clone();
                nonce += 1;
                let msg = command(song.as_ref(), nonce);
                let sent = timeout(limit, async {
                    send(&mut pipe, 1, msg.to_string().as_bytes()).await?;
                    receive(&mut pipe).await
                })
                .await;
                if !matches!(sent,Ok(Ok(ref ack)) if ack["nonce"]==msg["nonce"]) {
                    break;
                }
                if song.is_none() {
                    break;
                }
                // Wait for a complete incoming frame once any bytes arrive.
                // Only readiness (never a partial frame) can be cancelled.
                let ready = tokio::select! {
                    changed = rx.changed() => {
                        if changed.is_err() { return; }
                        true
                    },
                    result = pipe.readable() => {
                        if result.is_err() || !matches!(timeout(limit, receive(&mut pipe)).await, Ok(Ok(_))) { break; }
                        false
                    }
                };
                if ready && rx.borrow().is_some() {
                    let _ = timeout(Duration::from_secs(2), rx.wait_for(Option::is_none)).await;
                }
            }
        }
        sleep(limit).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn presence_is_track_only_and_clears_on_pause() {
        let mut s = State {
            playback: Playback::Playing,
            track: Some(fastframe_now_playing::Track {
                id: "spotify:track:123".into(),
                title: "Test".into(),
                artists: vec!["Artist".into()],
                ..Default::default()
            }),
            ..Default::default()
        };
        let defaults: crate::settings::Settings = serde_json::from_str("{}").unwrap();
        assert!(!defaults.discord_rpc);
        assert!(command(activity(&s, false).as_ref(), 0)["args"]["activity"].is_null());
        let msg = command(activity(&s, true).as_ref(), 1);
        assert_eq!(msg["args"]["activity"]["state"], "Artist");
        s.playback = Playback::Paused;
        assert!(command(activity(&s, true).as_ref(), 2)["args"]["activity"].is_null());
        s.playback = Playback::Playing;
        s.track.as_mut().unwrap().id = "spotify:local:private".into();
        assert!(activity(&s, true).is_none());
        assert!(label(&"曲".repeat(80)).len() <= 128);
    }
}
