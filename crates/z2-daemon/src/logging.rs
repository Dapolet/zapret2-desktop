use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};

use chrono::Utc;
use parking_lot::Mutex;
use z2_core::ipc::{LogEntry, LogLevel};

pub struct LogBuffer {
    entries: Mutex<VecDeque<LogEntry>>,
    next_seq: AtomicU64,
    capacity: usize,
}

impl Default for LogBuffer {
    fn default() -> Self {
        Self::new(4000)
    }
}

impl LogBuffer {
    pub fn new(capacity: usize) -> Self {
        Self {
            entries: Mutex::new(VecDeque::with_capacity(capacity.min(4096))),
            next_seq: AtomicU64::new(1),
            capacity,
        }
    }

    pub fn push(&self, level: LogLevel, target: impl Into<String>, message: impl Into<String>) {
        let seq = self.next_seq.fetch_add(1, Ordering::Relaxed);
        let message: String = message.into();
        let entry = LogEntry {
            seq,
            timestamp: Utc::now().to_rfc3339(),
            level,
            target: target.into(),
            message: sanitize(&message),
        };
        let mut entries = self.entries.lock();
        if entries.len() >= self.capacity {
            entries.pop_front();
        }
        entries.push_back(entry);
    }

    pub fn info(&self, target: impl Into<String>, message: impl Into<String>) {
        self.push(LogLevel::Info, target, message);
    }

    pub fn warn(&self, target: impl Into<String>, message: impl Into<String>) {
        self.push(LogLevel::Warn, target, message);
    }

    pub fn error(&self, target: impl Into<String>, message: impl Into<String>) {
        self.push(LogLevel::Error, target, message);
    }

    pub fn since(&self, after_seq: u64, limit: usize) -> (Vec<LogEntry>, u64) {
        let entries = self.entries.lock();
        let limit = limit.clamp(1, 2000);
        let out: Vec<_> = entries
            .iter()
            .filter(|entry| entry.seq > after_seq)
            .take(limit)
            .cloned()
            .collect();
        let next = entries.back().map(|entry| entry.seq).unwrap_or(after_seq);
        (out, next)
    }

    pub fn clear(&self) {
        self.entries.lock().clear();
    }
}

/// Strip control characters that would break a JSON line or a terminal log.
fn sanitize(message: &str) -> String {
    let mut out = String::with_capacity(message.len());
    for ch in message.chars() {
        match ch {
            '\n' | '\t' | '\r' => out.push(ch),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_buffer_keeps_order_and_capacity() {
        let buffer = LogBuffer::new(2);
        buffer.info("a", "one");
        buffer.info("a", "two");
        buffer.info("a", "three");
        let (entries, next) = buffer.since(0, 10);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].message, "two");
        assert_eq!(entries[1].message, "three");
        assert_eq!(next, 3);
    }

    #[test]
    fn since_filters_by_sequence() {
        let buffer = LogBuffer::new(10);
        buffer.info("a", "one");
        buffer.info("a", "two");
        let (entries, _) = buffer.since(1, 10);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].message, "two");
    }
}
