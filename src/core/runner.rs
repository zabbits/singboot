use crate::core::LogStream;
use std::{
    ffi::OsString,
    io::{self, BufRead, BufReader},
    path::PathBuf,
    process::{Child, Command, ExitStatus, Stdio},
    sync::mpsc::{self, Receiver, SyncSender},
    thread,
};

const EVENT_QUEUE_CAPACITY: usize = 1024;
const MAX_LOG_LINE_CHARS: usize = 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SingBoxCommandSpec {
    pub program: PathBuf,
    pub args: Vec<OsString>,
}

impl SingBoxCommandSpec {
    pub fn new(
        program: impl Into<PathBuf>,
        config: impl Into<PathBuf>,
        data_dir: impl Into<PathBuf>,
    ) -> Self {
        Self {
            program: program.into(),
            args: vec![
                "run".into(),
                "-D".into(),
                data_dir.into().into_os_string(),
                "-c".into(),
                config.into().into_os_string(),
            ],
        }
    }

    fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        command.args(&self.args);
        command
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunnerState {
    Stopped,
    Running,
}

#[derive(Debug)]
pub enum RunnerEvent {
    Started,
    LogLine { stream: LogStream, line: String },
    Exited(ExitStatus),
    Error(String),
}

pub struct SingBoxRunner {
    child: Option<Child>,
    tx: SyncSender<RunnerEvent>,
    rx: Receiver<RunnerEvent>,
}

impl SingBoxRunner {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
        Self {
            child: None,
            tx,
            rx,
        }
    }

    pub fn state(&self) -> RunnerState {
        if self.child.is_some() {
            RunnerState::Running
        } else {
            RunnerState::Stopped
        }
    }

    pub fn start(&mut self, spec: SingBoxCommandSpec) {
        if self.child.is_some() {
            send_event(
                &self.tx,
                RunnerEvent::Error("sing-box is already running".to_owned()),
            );
            return;
        }

        let mut command = spec.command();
        command.stdout(Stdio::piped()).stderr(Stdio::piped());

        match command.spawn() {
            Ok(mut child) => {
                if let Some(stdout) = child.stdout.take() {
                    spawn_log_reader(self.tx.clone(), LogStream::Stdout, stdout);
                }
                if let Some(stderr) = child.stderr.take() {
                    spawn_log_reader(self.tx.clone(), LogStream::Stderr, stderr);
                }
                self.child = Some(child);
                send_event(&self.tx, RunnerEvent::Started);
            }
            Err(err) => {
                send_event(&self.tx, RunnerEvent::Error(format!("start failed: {err}")));
            }
        }
    }

    pub fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            if let Err(err) = child.kill() {
                send_event(&self.tx, RunnerEvent::Error(format!("stop failed: {err}")));
            }
            match child.wait() {
                Ok(status) => {
                    send_event(&self.tx, RunnerEvent::Exited(status));
                }
                Err(err) => {
                    send_event(&self.tx, RunnerEvent::Error(format!("wait failed: {err}")));
                }
            }
        }
    }

    pub fn poll_events(&mut self) -> Vec<RunnerEvent> {
        let mut events = Vec::new();

        if let Some(child) = self.child.as_mut() {
            match child.try_wait() {
                Ok(Some(status)) => {
                    self.child = None;
                    events.push(RunnerEvent::Exited(status));
                }
                Ok(None) => {}
                Err(err) => {
                    self.child = None;
                    events.push(RunnerEvent::Error(format!("process status failed: {err}")));
                }
            }
        }

        while let Ok(event) = self.rx.try_recv() {
            events.push(event);
        }

        events
    }
}

impl Drop for SingBoxRunner {
    fn drop(&mut self) {
        self.stop();
    }
}

fn spawn_log_reader<R>(tx: SyncSender<RunnerEvent>, stream: LogStream, reader: R)
where
    R: std::io::Read + Send + 'static,
{
    thread::spawn(move || {
        let mut reader = BufReader::new(reader);
        loop {
            match read_limited_line(&mut reader, MAX_LOG_LINE_CHARS) {
                Ok(Some(line)) => {
                    send_event(&tx, RunnerEvent::LogLine { stream, line });
                }
                Ok(None) => break,
                Err(err) => {
                    send_event(&tx, RunnerEvent::Error(format!("log read failed: {err}")));
                    break;
                }
            }
        }
    });
}

fn send_event(tx: &SyncSender<RunnerEvent>, event: RunnerEvent) {
    let _ = tx.try_send(event);
}

fn read_limited_line<R>(reader: &mut R, max_chars: usize) -> io::Result<Option<String>>
where
    R: BufRead,
{
    let max_bytes = max_chars.saturating_mul(4);
    let mut bytes = Vec::with_capacity(max_bytes.min(256));
    let mut truncated = false;
    let mut saw_data = false;

    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            if !saw_data {
                return Ok(None);
            }
            break;
        }

        saw_data = true;
        let newline_pos = available.iter().position(|byte| *byte == b'\n');
        let line_bytes = match newline_pos {
            Some(pos) => &available[..pos],
            None => available,
        };

        let remaining = max_bytes.saturating_sub(bytes.len());
        if remaining > 0 {
            let keep = remaining.min(line_bytes.len());
            bytes.extend_from_slice(&line_bytes[..keep]);
            truncated |= keep < line_bytes.len();
        } else if !line_bytes.is_empty() {
            truncated = true;
        }

        let consumed = newline_pos.map_or(available.len(), |pos| pos + 1);
        reader.consume(consumed);

        if newline_pos.is_some() {
            break;
        }
    }

    if bytes.last() == Some(&b'\r') {
        bytes.pop();
    }

    let mut line = String::from_utf8_lossy(&bytes).into_owned();
    if line.chars().count() > max_chars {
        line = truncate_chars(line, max_chars);
    } else if truncated {
        line.push('…');
    }
    Ok(Some(line))
}

fn truncate_chars(mut value: String, max_chars: usize) -> String {
    let mut truncated = value
        .char_indices()
        .nth(max_chars.saturating_sub(1))
        .map(|(idx, _)| {
            value.truncate(idx);
            value
        })
        .unwrap_or_default();
    truncated.push('…');
    truncated
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn builds_sing_box_run_command_spec() {
        let spec = SingBoxCommandSpec::new(
            PathBuf::from(r"C:\Apps\sing-box\sing-box.exe"),
            PathBuf::from(r"C:\Apps\sing-box\config.json"),
            PathBuf::from(r"C:\Apps\sing-box\data"),
        );

        assert_eq!(
            spec.program,
            PathBuf::from(r"C:\Apps\sing-box\sing-box.exe")
        );
        assert_eq!(
            spec.args,
            vec![
                OsString::from("run"),
                OsString::from("-D"),
                OsString::from(r"C:\Apps\sing-box\data"),
                OsString::from("-c"),
                OsString::from(r"C:\Apps\sing-box\config.json")
            ]
        );
    }

    #[test]
    fn reads_limited_log_lines() {
        let mut reader = Cursor::new(b"one\ntwo\r\n");

        assert_eq!(
            read_limited_line(&mut reader, 16).unwrap(),
            Some("one".to_owned())
        );
        assert_eq!(
            read_limited_line(&mut reader, 16).unwrap(),
            Some("two".to_owned())
        );
        assert_eq!(read_limited_line(&mut reader, 16).unwrap(), None);
    }

    #[test]
    fn reads_eof_without_newline() {
        let mut reader = Cursor::new(b"partial");

        assert_eq!(
            read_limited_line(&mut reader, 16).unwrap(),
            Some("partial".to_owned())
        );
        assert_eq!(read_limited_line(&mut reader, 16).unwrap(), None);
    }

    #[test]
    fn truncates_oversized_log_lines_while_consuming_the_whole_line() {
        let mut reader = Cursor::new(b"abcdef\nnext\n");

        assert_eq!(
            read_limited_line(&mut reader, 3).unwrap(),
            Some("ab…".to_owned())
        );
        assert_eq!(
            read_limited_line(&mut reader, 3).unwrap(),
            Some("ne…".to_owned())
        );
        assert_eq!(read_limited_line(&mut reader, 3).unwrap(), None);
    }
}
