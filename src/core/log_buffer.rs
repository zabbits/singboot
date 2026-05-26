use std::{collections::VecDeque, time::SystemTime};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogStream {
    Stdout,
    Stderr,
    System,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    pub stream: LogStream,
    pub line: String,
    pub at: SystemTime,
}

#[derive(Debug, Clone)]
pub struct LogBuffer {
    entries: VecDeque<LogEntry>,
    capacity: usize,
    max_line_chars: usize,
}

impl LogBuffer {
    pub fn new(capacity: usize, max_line_chars: usize) -> Self {
        Self {
            entries: VecDeque::with_capacity(capacity),
            capacity,
            max_line_chars,
        }
    }

    pub fn push(&mut self, stream: LogStream, line: impl Into<String>) {
        if self.capacity == 0 {
            return;
        }

        while self.entries.len() >= self.capacity {
            self.entries.pop_front();
        }

        self.entries.push_back(LogEntry {
            stream,
            line: truncate_chars(line.into(), self.max_line_chars),
            at: SystemTime::now(),
        });
    }

    pub fn entries(&self) -> impl DoubleEndedIterator<Item = &LogEntry> {
        self.entries.iter()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

fn truncate_chars(mut value: String, max_chars: usize) -> String {
    if value.chars().count() <= max_chars {
        return value;
    }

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

    #[test]
    fn keeps_latest_lines_with_truncation() {
        let mut logs = LogBuffer::new(2, 4);
        logs.push(LogStream::Stdout, "one");
        logs.push(LogStream::Stderr, "two");
        logs.push(LogStream::Stdout, "abcdef");

        let latest = logs.entries().cloned().collect::<Vec<_>>();
        assert_eq!(latest.len(), 2);
        assert_eq!(latest[0].line, "two");
        assert_eq!(latest[1].line, "abc…");
    }
}
