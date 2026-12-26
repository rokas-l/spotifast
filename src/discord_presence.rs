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
                    rt.block_on(run(PIPES, id, rx));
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

fn frame(op: u32, data: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(8 + data.len());
    bytes.extend_from_slice(&op.to_le_bytes());
    bytes.extend_from_slice(&(data.len() as u32).to_le_bytes());
    bytes.extend_from_slice(data);
    bytes
}

const HANDSHAKE: u32 = 0;
const FRAME: u32 = 1;
const CLOSE: u32 = 2;
const PING: u32 = 3;
const PONG: u32 = 4;

/// How long Discord may take over one answer.
const LIMIT: Duration = Duration::from_secs(5);
/// Where the Discord desktop client listens, followed by 0 to 9.
const PIPES: &str = r"\\.\pipe\discord-ipc-";

struct Connection {
    pipe: NamedPipeClient,
    /// The header of the message being read, and how much of it has come.
    /// Kept here so that a wait given up halfway loses no byte.
    head: [u8; 8],
    got: usize,
}

impl Connection {
    async fn send(&mut self, op: u32, data: &[u8]) -> io::Result<()> {
        self.pipe.write_all(&frame(op, data)).await
    }

    /// Reads into the header once. Safe to give up: a single read either
    /// happened, and is counted, or took nothing.
    async fn read_head(&mut self) -> io::Result<()> {
        let read = self.pipe.read(&mut self.head[self.got..]).await?;
        if read == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.got += read;
        Ok(())
    }

    /// Waits as long as it takes for a message to begin. Readiness alone
    /// says nothing here: tokio keeps a pipe "readable" after a read until
    /// one would block.
    async fn begins(&mut self) -> io::Result<()> {
        if self.got == 0 {
            self.read_head().await?;
        }
        Ok(())
    }

    /// The next message to act on. A ping is answered and gives `None`.
    async fn receive(&mut self) -> io::Result<Option<Value>> {
        while self.got < self.head.len() {
            self.read_head().await?;
        }
        self.got = 0;
        let [a, b, c, d, e, f, g, h] = self.head;
        let op = u32::from_le_bytes([a, b, c, d]);
        let len = u32::from_le_bytes([e, f, g, h]);
        if len > 65536 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut bytes = vec![0; len as usize];
        self.pipe.read_exact(&mut bytes).await?;
        match op {
            FRAME => Ok(Some(serde_json::from_slice(&bytes)?)),
            PING => {
                self.send(PONG, &bytes).await?;
                Ok(None)
            }
            PONG => Ok(None),
            CLOSE => Err(io::ErrorKind::ConnectionAborted.into()),
            _ => Err(io::ErrorKind::InvalidData.into()),
        }
    }

    /// Sends one activity and waits for Discord's answer to it. One that
    /// Discord refuses counts as answered: sending it again changes nothing.
    async fn set_activity(&mut self, song: Option<&Song>, nonce: u64) -> io::Result<()> {
        let message = command(song, nonce);
        self.send(FRAME, message.to_string().as_bytes()).await?;
        loop {
            if let Some(answer) = self.receive().await?
                && answer["nonce"] == message["nonce"]
            {
                if answer["evt"] == "ERROR" {
                    log::debug!("Discord refused the activity: {}", answer["data"]["message"]);
                }
                return Ok(());
            }
        }
    }
}

async fn open(path: &str, id: &str) -> io::Result<Connection> {
    let mut connection = Connection {
        pipe: ClientOptions::new().open(path)?,
        head: [0; 8],
        got: 0,
    };
    let hello = json!({"v":1,"client_id":id}).to_string();
    connection.send(HANDSHAKE, hello.as_bytes()).await?;
    loop {
        if let Some(answer) = connection.receive().await? {
            return if answer["evt"] == "READY" {
                Ok(connection)
            } else {
                Err(io::ErrorKind::InvalidData.into())
            };
        }
    }
}

/// The first Discord that answers. A second client, or one started while an
/// old one held the first name, listens on a later number.
async fn connect(pipes: &str, id: &str) -> Option<Connection> {
    for number in 0..10 {
        if let Ok(Ok(connection)) = timeout(LIMIT, open(&format!("{pipes}{number}"), id)).await {
            return Some(connection);
        }
    }
    None
}

async fn run(pipes: &str, id: &str, mut rx: watch::Receiver<Option<Song>>) {
    let mut nonce = 0u64;
    loop {
        if rx.wait_for(Option::is_some).await.is_err() {
            return;
        }
        if let Some(mut connection) = connect(pipes, id).await {
            loop {
                let song = rx.borrow_and_update().clone();
                nonce += 1;
                let sent = timeout(LIMIT, connection.set_activity(song.as_ref(), nonce)).await;
                if !matches!(sent, Ok(Ok(()))) || song.is_none() {
                    break;
                }
                // Until the song changes, only answer what Discord asks.
                let changed = loop {
                    tokio::select! {
                        changed = rx.changed() => {
                            if changed.is_err() { return; }
                            break true;
                        }
                        begun = connection.begins() => {
                            // The rest follows at once, or the pipe is stuck.
                            if begun.is_err()
                                || !matches!(timeout(LIMIT, connection.receive()).await, Ok(Ok(_)))
                            {
                                break false;
                            }
                        }
                    }
                };
                if !changed {
                    break;
                }
                if rx.borrow().is_some() {
                    let _ = timeout(Duration::from_secs(2), rx.wait_for(Option::is_none)).await;
                }
            }
        }
        sleep(LIMIT).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
    use tokio::time::Instant;

    fn song(title: &str) -> Option<Song> {
        Some(Song {
            uri: format!("spotify:track:{title}"),
            title: title.into(),
            artist: "Artist".into(),
        })
    }

    /// A name of this test's own, so no test ever meets the real Discord.
    fn pipes(test: &str) -> String {
        format!(r"\\.\pipe\spotifast-test-{test}-{}-", std::process::id())
    }

    async fn read(server: &mut NamedPipeServer) -> io::Result<(u32, Value)> {
        let op = server.read_u32_le().await?;
        let len = server.read_u32_le().await?;
        let mut bytes = vec![0; len as usize];
        server.read_exact(&mut bytes).await?;
        Ok((op, serde_json::from_slice(&bytes)?))
    }

    async fn write(server: &mut NamedPipeServer, op: u32, data: Value) {
        let bytes = frame(op, data.to_string().as_bytes());
        server.write_all(&bytes).await.unwrap();
    }

    /// Takes a connection through its handshake.
    async fn greet(server: &mut NamedPipeServer) {
        server.connect().await.unwrap();
        let (op, hello) = read(server).await.unwrap();
        assert_eq!((op, hello["client_id"].as_str()), (HANDSHAKE, Some("42")));
        write(server, FRAME, json!({"cmd":"DISPATCH","evt":"READY"})).await;
    }

    /// Reads one activity, acknowledges it and gives its title.
    async fn activity_shown(server: &mut NamedPipeServer) -> Option<String> {
        let (op, message) = read(server).await.unwrap();
        assert_eq!((op, message["cmd"].as_str()), (FRAME, Some("SET_ACTIVITY")));
        let answer = json!({"cmd":"SET_ACTIVITY","evt":null,"nonce":message["nonce"]});
        write(server, FRAME, answer).await;
        message["args"]["activity"]["details"].as_str().map(str::to_owned)
    }

    /// One song is one connection and one activity, however long it plays
    /// and whatever Discord says meanwhile; the next song and a pause follow.
    #[tokio::test]
    async fn a_song_is_sent_once_over_one_connection() {
        let base = pipes("once");
        // Not the first number: an earlier Discord may be gone.
        let path = format!("{base}3");
        let mut server = ServerOptions::new().create(&path).unwrap();
        // A second connection would be taken here.
        let second = ServerOptions::new().create(&path).unwrap();
        let (tx, rx) = watch::channel(song("First"));
        let client = run(&base, "42", rx);
        let discord = async {
            greet(&mut server).await;
            assert_eq!(activity_shown(&mut server).await.as_deref(), Some("First"));
            let shown = Instant::now();

            // An event nobody asked for needs no answer.
            write(&mut server, FRAME, json!({"cmd":"DISPATCH","evt":"ERROR","nonce":null})).await;
            // A ping in two pieces is answered with its own payload.
            let ping = frame(PING, br#"{"n":7}"#);
            server.write_all(&ping[..3]).await.unwrap();
            sleep(Duration::from_millis(300)).await;
            server.write_all(&ping[3..]).await.unwrap();
            let (op, payload) = read(&mut server).await.unwrap();
            assert_eq!((op, payload), (PONG, json!({"n":7})));

            let quiet = Duration::from_secs(7).saturating_sub(shown.elapsed());
            let more = timeout(quiet, read(&mut server)).await;
            assert!(more.is_err(), "said again or hung up: {more:?}");

            tx.send_replace(song("Second"));
            let next = timeout(LIMIT, activity_shown(&mut server)).await;
            assert_eq!(next.unwrap().as_deref(), Some("Second"));
            // A song change between the pieces of a ping loses neither.
            sleep(Duration::from_millis(300)).await;
            server.write_all(&ping[..3]).await.unwrap();
            sleep(Duration::from_millis(300)).await;
            tx.send_replace(None);
            sleep(Duration::from_millis(300)).await;
            server.write_all(&ping[3..]).await.unwrap();
            let (op, payload) = read(&mut server).await.unwrap();
            assert_eq!((op, payload), (PONG, json!({"n":7})));
            let clear = timeout(LIMIT, activity_shown(&mut server)).await;
            assert_eq!(clear.unwrap(), None, "a pause clears the activity");
        };
        tokio::select! {
            _ = client => panic!("the client stopped"),
            _ = second.connect() => panic!("it connected twice"),
            _ = discord => {}
        }
    }

    /// Discord closing the connection ends it, and an activity it refuses
    /// does not.
    #[tokio::test]
    async fn a_refused_song_keeps_the_connection_and_a_close_ends_it() {
        let base = pipes("close");
        let mut server = ServerOptions::new().create(format!("{base}0")).unwrap();
        let (tx, rx) = watch::channel(song("Refused"));
        let client = run(&base, "42", rx);
        let discord = async {
            greet(&mut server).await;
            let (_, message) = read(&mut server).await.unwrap();
            write(&mut server, FRAME, json!({"evt":"ERROR","nonce":message["nonce"]})).await;
            tx.send_replace(song("Next"));
            let next = timeout(LIMIT, activity_shown(&mut server)).await;
            assert_eq!(next.unwrap().as_deref(), Some("Next"));

            write(&mut server, CLOSE, json!({"code":1000})).await;
            let end = timeout(Duration::from_secs(1), read(&mut server)).await;
            assert!(matches!(end, Ok(Err(_))), "still connected: {end:?}");
        };
        tokio::select! {
            _ = client => panic!("the client stopped"),
            _ = discord => {}
        }
    }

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
