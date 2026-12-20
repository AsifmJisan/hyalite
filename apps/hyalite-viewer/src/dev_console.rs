use eframe::egui;
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::SystemTime,
};

const MAX_LOG_ENTRIES: usize = 2_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

impl LogLevel {
    pub fn label(self) -> &'static str {
        match self {
            Self::Trace => "TRACE",
            Self::Debug => "DEBUG",
            Self::Info => "INFO ",
            Self::Warn => "WARN ",
            Self::Error => "ERROR",
        }
    }

    pub fn color(self) -> egui::Color32 {
        match self {
            Self::Trace => egui::Color32::GRAY,
            Self::Debug => egui::Color32::LIGHT_BLUE,
            Self::Info => egui::Color32::LIGHT_GREEN,
            Self::Warn => egui::Color32::YELLOW,
            Self::Error => egui::Color32::LIGHT_RED,
        }
    }
}

#[derive(Clone, Debug)]
pub struct LogEntry {
    pub timestamp: SystemTime,
    pub level: LogLevel,
    pub target: String,
    pub message: String,
}

#[derive(Clone, Default)]
pub struct DevLogger {
    entries: Arc<Mutex<VecDeque<LogEntry>>>,
}

impl DevLogger {
    pub fn log(
        &self,
        level: LogLevel,
        target: impl Into<String>,
        message: impl Into<String>,
    ) {
        let entry = LogEntry {
            timestamp: SystemTime::now(),
            level,
            target: target.into(),
            message: message.into(),
        };

        if let Ok(mut entries) = self.entries.lock() {
            if entries.len() >= MAX_LOG_ENTRIES {
                entries.pop_front();
            }

            entries.push_back(entry);
        }
    }

    pub fn entries(&self) -> Vec<LogEntry> {
        self.entries
            .lock()
            .map(|entries| entries.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn clear(&self) {
        if let Ok(mut entries) = self.entries.lock() {
            entries.clear();
        }
    }
}
