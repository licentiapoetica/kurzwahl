//! Command line handling and single-instance forwarding over a Unix socket, so
//! `kurzwahl sip:100` or a `tel:` link hands the number to the running app.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Show,
    Dial(String),
    Answer,
    HangupAll,
}

impl Command {
    fn encode(&self) -> String {
        match self {
            Command::Show => "show".into(),
            Command::Dial(n) => format!("dial {n}"),
            Command::Answer => "answer".into(),
            Command::HangupAll => "hangupall".into(),
        }
    }

    fn decode(line: &str) -> Option<Command> {
        let line = line.trim();
        match line.split_once(' ') {
            Some(("dial", n)) if !n.trim().is_empty() => Some(Command::Dial(n.trim().to_string())),
            _ => match line {
                "show" => Some(Command::Show),
                "answer" => Some(Command::Answer),
                "hangupall" => Some(Command::HangupAll),
                _ => None,
            },
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Args {
    pub commands: Vec<Command>,
    pub minimized: bool,
    pub help: bool,
    pub version: bool,
}

/// Accepts MicroSIP's `/answer`, `/hangupall`, `/minimized` as well as `--` forms,
/// and numbers or `sip:`, `tel:`, `callto:` URIs.
pub fn parse_args(args: impl IntoIterator<Item = String>) -> Args {
    let mut out = Args::default();
    for arg in args {
        let flag = arg.trim_start_matches(['-', '/']).to_lowercase();
        let is_flag = arg.starts_with('-') || (arg.starts_with('/') && !arg[1..].contains('/'));
        if is_flag {
            match flag.as_str() {
                "answer" => out.commands.push(Command::Answer),
                "hangupall" => out.commands.push(Command::HangupAll),
                "minimized" => out.minimized = true,
                "h" | "help" => out.help = true,
                "v" | "version" => out.version = true,
                _ => {}
            }
            continue;
        }
        if let Some(n) = number_from_uri(&arg) {
            out.commands.push(Command::Dial(n));
        }
    }
    out
}

pub fn number_from_uri(arg: &str) -> Option<String> {
    let mut s = arg.trim().to_string();
    let lower = s.to_lowercase();
    for scheme in ["tel:", "callto:", "sip:", "sips:"] {
        if lower.starts_with(scheme) {
            s = s[scheme.len()..].trim_start_matches('/').to_string();
            if scheme.starts_with("sip") {
                s = format!("sip:{s}");
            }
            break;
        }
    }
    let s = percent_decode(&s);
    let s = s.trim().trim_end_matches('/');
    (!s.is_empty()).then(|| s.to_string())
}

pub(crate) fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 3 <= b.len()
            && let Ok(v) = u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("x"), 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn socket_path() -> PathBuf {
    match std::env::var_os("XDG_RUNTIME_DIR") {
        Some(dir) => PathBuf::from(dir).join("kurzwahl.sock"),
        None => std::env::temp_dir().join(format!("kurzwahl-{}.sock", unsafe { libc::getuid() })),
    }
}

type Sink = Box<dyn Fn(Command) + Send + Sync>;
static SINK: Mutex<Option<Sink>> = Mutex::new(None);
static PENDING: Mutex<Vec<Command>> = Mutex::new(Vec::new());
static INITIAL: OnceLock<(Vec<Command>, bool)> = OnceLock::new();

pub fn initial_commands() -> Vec<Command> {
    INITIAL.get().map(|(c, _)| c.clone()).unwrap_or_default()
}

pub fn start_minimized() -> bool {
    INITIAL.get().is_some_and(|(_, m)| *m)
}

pub fn set_command_sink(sink: impl Fn(Command) + Send + Sync + 'static) {
    let pending: Vec<Command> = std::mem::take(&mut *PENDING.lock().unwrap());
    for cmd in pending {
        sink(cmd);
    }
    *SINK.lock().unwrap() = Some(Box::new(sink));
}

fn dispatch(cmd: Command) {
    match SINK.lock().unwrap().as_ref() {
        Some(sink) => sink(cmd),
        None => PENDING.lock().unwrap().push(cmd),
    }
}

/// Hands the commands to an already running instance and returns true, or
/// becomes the primary instance (listening for later invocations) and returns false.
pub fn forward_or_listen(args: &Args) -> bool {
    let path = socket_path();
    if let Ok(mut stream) = UnixStream::connect(&path) {
        let mut cmds = args.commands.clone();
        if cmds.is_empty() {
            cmds.push(Command::Show);
        }
        let payload: String = cmds.iter().map(|c| c.encode() + "\n").collect();
        if stream.write_all(payload.as_bytes()).is_ok() {
            return true;
        }
    }
    let _ = INITIAL.set((args.commands.clone(), args.minimized));
    let _ = std::fs::remove_file(&path);
    match UnixListener::bind(&path) {
        Ok(listener) => {
            std::thread::Builder::new()
                .name("kurzwahl-ipc".into())
                .spawn(move || {
                    for stream in listener.incoming().flatten() {
                        for line in BufReader::new(stream).lines().map_while(Result::ok) {
                            if let Some(cmd) = Command::decode(&line) {
                                dispatch(cmd);
                            }
                        }
                    }
                })
                .ok();
        }
        Err(e) => eprintln!("kurzwahl: single-instance socket unavailable: {e}"),
    }
    false
}

pub fn cleanup() {
    let _ = std::fs::remove_file(socket_path());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args() {
        let a = parse_args(["tel:+49%2030%20123".to_string(), "/answer".into(), "--minimized".into()]);
        assert_eq!(a.commands, vec![Command::Dial("+49 30 123".into()), Command::Answer]);
        assert!(a.minimized);
        assert_eq!(number_from_uri("callto://alice"), Some("alice".into()));
        assert_eq!(number_from_uri("sip:100@pbx"), Some("sip:100@pbx".into()));
        assert_eq!(number_from_uri("/home/x"), Some("/home/x".into()));
        let a = parse_args(["/home/x".to_string()]);
        assert_eq!(a.commands, vec![Command::Dial("/home/x".into())]);
    }

    #[test]
    fn encode_decode() {
        for c in [Command::Show, Command::Dial("1 2".into()), Command::Answer, Command::HangupAll] {
            assert_eq!(Command::decode(&c.encode()), Some(c));
        }
    }
}
