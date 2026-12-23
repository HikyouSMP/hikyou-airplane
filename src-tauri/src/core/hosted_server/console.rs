//! Paper terminal protocol. Only complete server messages can drive state.
use tokio::io::AsyncBufReadExt;
#[cfg(test)]
use tokio::io::BufReader;

#[derive(Debug, PartialEq)]
pub(super) enum Event<'a> {
    Ready,
    Player(&'a str, bool),
}

pub(super) fn paper_port(line: &str) -> Option<u16> {
    let addr = console_info(line)?
        .strip_prefix("Starting Minecraft server on ")?
        .parse::<std::net::SocketAddrV4>()
        .ok()?;
    (*addr.ip() == std::net::Ipv4Addr::LOCALHOST && addr.port() != 0).then_some(addr.port())
}

#[test]
fn only_local_paper_startup_announces_a_port() {
    assert_eq!(
        paper_port("[10:01:12 INFO]: Starting Minecraft server on 127.0.0.1:58421"),
        Some(58421)
    );
    assert_eq!(
        paper_port("[10:01:12 INFO]: <Kai> Starting Minecraft server on 127.0.0.1:58421"),
        None
    );
    assert_eq!(
        paper_port("[10:01:12 INFO]: Starting Minecraft server on 0.0.0.0:58421"),
        None
    );
}

pub(super) fn event(line: &str) -> Option<Event<'_>> {
    let message = console_info(line)?;
    if message
        .strip_prefix("Done (")
        .and_then(|message| message.strip_suffix("s)! For help, type \"help\""))
        .and_then(|seconds| seconds.parse::<f64>().ok())
        .is_some_and(|seconds| seconds.is_finite() && seconds >= 0.0)
    {
        return Some(Event::Ready);
    }
    let message = message.strip_prefix("System chat: ").unwrap_or(message);
    let (name, joined) = if let Some(name) = message.strip_suffix(" joined the game") {
        (name, true)
    } else {
        (message.strip_suffix(" left the game")?, false)
    };
    super::super::groups::validate_player_name(name).ok()?;
    Some(Event::Player(name, joined))
}

pub(super) fn console_info(line: &str) -> Option<&str> {
    // Match Paper's terminal layout, not logs/latest.log or player chat.
    let (time, message) = line.strip_prefix('[')?.split_once(" INFO]: ").or_else(|| {
        line.strip_prefix('[')?
            .split_once("] [Server thread/INFO]: ")
    })?;
    let [h1, h2, b':', m1, m2, b':', s1, s2] = *time.as_bytes() else {
        return None;
    };
    if ![h1, h2, m1, m2, s1, s2].iter().all(u8::is_ascii_digit) {
        return None;
    }
    Some(message)
}

#[cfg(test)]
fn ready_line(line: &str) -> bool {
    event(line) == Some(Event::Ready)
}

#[test]
fn ready_is_paper_startup_not_chat_or_a_substring() {
    assert!(ready_line(
        "[10:01:12 INFO]: Done (1.045s)! For help, type \"help\""
    ));
    assert!(ready_line(
        "[10:01:12] [Server thread/INFO]: Done (6.090s)! For help, type \"help\""
    ));
    assert!(!ready_line(
        "[10:01:12 INFO]: <A> Done (1.045s)! For help, type \"help\""
    ));
    assert!(!ready_line(
        "[10:01:12 INFO]: Done (NaNs)! For help, type \"help\""
    ));
}

#[test]
fn paper_presence_only_accepts_complete_server_messages() {
    assert_eq!(
        event("[10:01:11 INFO]: Yuki joined the game"),
        Some(Event::Player("Yuki", true))
    );
    assert_eq!(
        event("[10:01:12 INFO]: Yuki left the game"),
        Some(Event::Player("Yuki", false))
    );
    assert_eq!(event("[10:01:12 INFO]: <Kai> Yuki left the game"), None);
    assert_eq!(
        event("[10:01:12 INFO]: [Plugin] Yuki joined the game"),
        None
    );
    assert_eq!(event("prefix [10:01:12 INFO]: Yuki left the game"), None);
}

// Strip terminal control sequences before any protocol or log parsing.
pub(super) fn plain_line(raw: &str) -> String {
    let mut chars = raw.chars();
    let mut result = String::new();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            match chars.next() {
                Some('[') => {
                    for x in chars.by_ref() {
                        if ('@'..='~').contains(&x) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    while let Some(x) = chars.next() {
                        if x == '\x07' || (x == '\x1b' && chars.next() == Some('\\')) {
                            break;
                        }
                    }
                }
                _ => {}
            }
        } else if !c.is_control() || c == '\t' {
            result.push(c)
        }
    }
    result
}

#[test]
fn strips_terminal_styles() {
    assert_eq!(plain_line("\x1b[38;2;255;85;85mhello\x1b[0m"), "hello");
}

// Decode per line: a non-UTF8 diagnostic must not close the Java pipe.
pub(super) async fn read_console(
    mut reader: impl tokio::io::AsyncBufRead + Unpin,
    mut emit: impl FnMut(String),
) -> std::io::Result<()> {
    let mut bytes = Vec::new();
    let mut oversized = false;
    loop {
        let chunk = reader.fill_buf().await?;
        let end = chunk.iter().position(|b| *b == b'\n');
        let size = end.unwrap_or(chunk.len());
        let eof = chunk.is_empty();
        if bytes.len() + size > 32768 {
            oversized = true;
        }
        if !oversized {
            bytes.extend_from_slice(&chunk[..size]);
        }
        reader.consume(size + usize::from(end.is_some()));
        if end.is_some() || eof {
            if oversized {
                emit("Console line exceeded 32 KiB".into())
            } else if !bytes.is_empty() {
                emit(
                    String::from_utf8_lossy(&bytes)
                        .trim_end_matches('\r')
                        .to_owned(),
                )
            }
            bytes.clear();
            oversized = false;
        }
        if eof {
            return Ok(());
        }
    }
}

#[tokio::test]
async fn console_decodes_utf8_across_pipe_reads() -> std::io::Result<()> {
    let input = "こんにちは、世界\r\n".as_bytes();
    let mut lines = Vec::new();
    read_console(BufReader::with_capacity(2, input), |line| lines.push(line)).await?;
    assert_eq!(lines, ["こんにちは、世界"]);
    Ok(())
}

#[cfg(test)]
#[tokio::test]
async fn malformed_console_does_not_lose_ready_event() -> std::io::Result<()> {
    let mut bytes = vec![b'a'; 33000];
    bytes.extend_from_slice(b"\n\xff\n[14:26:07 INFO]: Done (6.090s)! For help, type \"help\"\r\n");
    let mut ready = false;
    read_console(BufReader::new(&bytes[..]), |line| {
        ready |= ready_line(&line)
    })
    .await?;
    assert!(ready);
    Ok(())
}
