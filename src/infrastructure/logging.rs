//! Logger terstruktur dengan satu baris per log.
//!
//! Format default adalah JSON (stdout) dengan skema field yang sama untuk
//! Google Cloud Logging, Elastic Stack (ELK), dan Grafana Loki:
//!
//! ```json
//! {
//!   "timestamp": "2026-12-21T04:24:11.123Z",
//!   "severity": "INFO",
//!   "level": "info",
//!   "message": "http request completed",
//!   "service": "katalog-peralatan",
//!   "service_version": "1.0.0",
//!   "environment": "production",
//!   "logger": "http",
//!   "trace_id": "...",
//!   "span_id": "...",
//!   "event_action": "http.request",
//!   "event_outcome": "success",
//!   "http_request_method": "GET",
//!   "http_request_path": "/equipment",
//!   "http_response_status": 200,
//!   "http_response_latency_ms": 12.34,
//!   "http_response_bytes": 5120,
//!   "client_ip": "127.0.0.1",
//!   "user_agent": "Mozilla/5.0",
//!   "user_id": 1,
//!   "user_role": "admin"
//! }
//! ```
//!
//! Field `logging.googleapis.com/trace` dan `logging.googleapis.com/spanId`
//! ditambahkan otomatis bila `GOOGLE_CLOUD_PROJECT` di-set.

use std::io::Write;
use std::sync::{Arc, Mutex};

use chrono::{SecondsFormat, Utc};
use serde_json::{Map, Value, json};

/// Kumpulan field tambahan pada satu baris log.
pub type Fields = Map<String, Value>;

/// Membuat [`Fields`] dari daftar pasangan key-value.
pub fn fields<const N: usize>(pairs: [(&str, Value); N]) -> Fields {
    let mut map = Fields::new();
    for (key, value) in pairs {
        map.insert(key.to_string(), value);
    }
    map
}

/// Tingkat keparahan log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Debug,
    Info,
    Warn,
    Error,
}

impl Level {
    /// Mengubah string level menjadi [`Level`] (default info).
    pub fn parse(value: &str) -> Level {
        match value.trim().to_ascii_lowercase().as_str() {
            "debug" => Level::Debug,
            "warn" | "warning" => Level::Warn,
            "error" => Level::Error,
            _ => Level::Info,
        }
    }

    /// Nama level huruf kecil (field `level`).
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Debug => "debug",
            Level::Info => "info",
            Level::Warn => "warn",
            Level::Error => "error",
        }
    }

    /// Nilai severity yang dikenali Google Cloud Logging.
    pub fn severity(self) -> &'static str {
        match self {
            Level::Debug => "DEBUG",
            Level::Info => "INFO",
            Level::Warn => "WARNING",
            Level::Error => "ERROR",
        }
    }
}

/// Format keluaran log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Json,
    Text,
}

impl Format {
    /// Mengubah string format menjadi [`Format`] (default json).
    pub fn parse(value: &str) -> Format {
        if value.trim().eq_ignore_ascii_case("text") {
            Format::Text
        } else {
            Format::Json
        }
    }
}

/// Konfigurasi logger.
#[derive(Debug, Clone)]
pub struct LogConfig {
    pub service: String,
    pub version: String,
    pub environment: String,
    pub gcp_project: Option<String>,
    pub level: Level,
    pub format: Format,
}

struct Inner {
    level: Level,
    format: Format,
    gcp_project: Option<String>,
    out: Mutex<Box<dyn Write + Send>>,
}

/// Logger menulis log terstruktur dan aman dipakai bersamaan dari banyak thread.
#[derive(Clone)]
pub struct Logger {
    inner: Arc<Inner>,
    base: Arc<Fields>,
}

impl Logger {
    /// Membuat logger baru dengan field dasar service, versi, dan environment.
    pub fn new(cfg: LogConfig, out: Box<dyn Write + Send>) -> Logger {
        let base = fields([
            ("service", json!(cfg.service)),
            ("service_version", json!(cfg.version)),
            ("environment", json!(cfg.environment)),
            ("logger", json!("app")),
        ]);
        Logger {
            inner: Arc::new(Inner {
                level: cfg.level,
                format: cfg.format,
                gcp_project: cfg.gcp_project,
                out: Mutex::new(out),
            }),
            base: Arc::new(base),
        }
    }

    /// Logger yang menulis ke stdout.
    pub fn stdout(cfg: LogConfig) -> Logger {
        Logger::new(cfg, Box::new(std::io::stdout()))
    }

    /// Salinan logger dengan field dasar tambahan. Field bernilai null diabaikan.
    pub fn with_fields(&self, extra: Fields) -> Logger {
        let mut merged = (*self.base).clone();
        for (key, value) in extra {
            if !value.is_null() {
                merged.insert(key, value);
            }
        }
        Logger {
            inner: self.inner.clone(),
            base: Arc::new(merged),
        }
    }

    /// Salinan logger dengan nama komponen (`logger`) tertentu.
    pub fn named(&self, name: &str) -> Logger {
        self.with_fields(fields([("logger", json!(name))]))
    }

    /// Salinan logger dengan konteks trace sebuah request. Bila
    /// `GOOGLE_CLOUD_PROJECT` di-set, field khusus Cloud Logging ikut ditambahkan.
    pub fn with_request(&self, trace_id: &str, span_id: &str) -> Logger {
        let mut extra = fields([("trace_id", json!(trace_id)), ("span_id", json!(span_id))]);
        if let Some(project) = &self.inner.gcp_project {
            extra.insert(
                "logging.googleapis.com/trace".to_string(),
                json!(format!("projects/{project}/traces/{trace_id}")),
            );
            extra.insert("logging.googleapis.com/spanId".to_string(), json!(span_id));
        }
        self.with_fields(extra)
    }

    pub fn debug(&self, message: &str, fields: Fields) {
        self.write(Level::Debug, message, fields);
    }

    pub fn info(&self, message: &str, fields: Fields) {
        self.write(Level::Info, message, fields);
    }

    pub fn warn(&self, message: &str, fields: Fields) {
        self.write(Level::Warn, message, fields);
    }

    pub fn error(&self, message: &str, fields: Fields) {
        self.write(Level::Error, message, fields);
    }

    fn write(&self, level: Level, message: &str, fields: Fields) {
        if level < self.inner.level {
            return;
        }

        let mut entry = (*self.base).clone();
        for (key, value) in fields {
            if !value.is_null() {
                entry.insert(key, value);
            }
        }
        // Field inti ditulis terakhir agar tidak bisa tertimpa field tambahan.
        entry.insert(
            "timestamp".to_string(),
            json!(Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)),
        );
        entry.insert("severity".to_string(), json!(level.severity()));
        entry.insert("level".to_string(), json!(level.as_str()));
        entry.insert("message".to_string(), json!(message));

        let mut line = match self.inner.format {
            Format::Json => {
                let mut s = serde_json::to_string(&Value::Object(entry)).unwrap_or_else(|_| {
                    r#"{"severity":"ERROR","level":"error","message":"gagal meng-encode log"}"#
                        .to_string()
                });
                s.push('\n');
                s
            }
            Format::Text => format_text(&entry),
        };
        if !line.ends_with('\n') {
            line.push('\n');
        }

        if let Ok(mut out) = self.inner.out.lock() {
            let _ = out.write_all(line.as_bytes());
            let _ = out.flush();
        }
    }
}

/// Konteks satu request: trace id, span id, dan logger yang sudah diperkaya
/// dengan field trace serta identitas pengguna (bila login).
#[derive(Clone)]
pub struct RequestContext {
    pub trace_id: String,
    pub span_id: String,
    pub logger: Logger,
}

impl RequestContext {
    /// Konteks untuk kode yang berjalan di luar request (mis. tes).
    pub fn anonymous(logger: Logger) -> RequestContext {
        RequestContext {
            trace_id: String::new(),
            span_id: String::new(),
            logger,
        }
    }
}

fn format_text(entry: &Fields) -> String {
    let mut line = String::new();
    line.push_str(&value_text(entry.get("timestamp")));
    line.push(' ');
    line.push_str(&value_text(entry.get("severity")));
    line.push(' ');
    line.push_str(&value_text(entry.get("message")));

    for (key, value) in entry {
        if matches!(key.as_str(), "timestamp" | "severity" | "level" | "message") {
            continue;
        }
        line.push(' ');
        line.push_str(key);
        line.push('=');
        line.push_str(&value_text(Some(value)));
    }
    line
}

fn value_text(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => {
            if s.is_empty() || s.contains([' ', '\t', '\n', '"', '=']) {
                format!("{s:?}")
            } else {
                s.clone()
            }
        }
        Some(other) => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Default)]
    struct SharedBuffer(Arc<Mutex<Vec<u8>>>);

    impl Write for SharedBuffer {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl SharedBuffer {
        fn lines(&self) -> Vec<Value> {
            let raw = String::from_utf8(self.0.lock().unwrap().clone()).unwrap();
            raw.lines()
                .filter(|l| !l.trim().is_empty())
                .map(|l| {
                    serde_json::from_str(l)
                        .unwrap_or_else(|e| panic!("baris log bukan JSON valid: {e}; baris: {l}"))
                })
                .collect()
        }
    }

    fn test_logger(buffer: &SharedBuffer, level: Level, format: Format) -> Logger {
        Logger::new(
            LogConfig {
                service: "katalog-peralatan".to_string(),
                version: "1.0.0".to_string(),
                environment: "test".to_string(),
                gcp_project: None,
                level,
                format,
            },
            Box::new(buffer.clone()),
        )
    }

    #[test]
    fn log_json_memuat_field_standar() {
        let buffer = SharedBuffer::default();
        let log = test_logger(&buffer, Level::Info, Format::Json);
        log.info(
            "server started",
            fields([
                ("logger", json!("server")),
                ("http_listen_addr", json!("localhost:8000")),
                ("kosong", Value::Null),
            ]),
        );

        let lines = buffer.lines();
        assert_eq!(lines.len(), 1);
        let entry = &lines[0];
        assert_eq!(entry["severity"], "INFO");
        assert_eq!(entry["level"], "info");
        assert_eq!(entry["message"], "server started");
        assert_eq!(entry["service"], "katalog-peralatan");
        assert_eq!(entry["service_version"], "1.0.0");
        assert_eq!(entry["environment"], "test");
        assert_eq!(entry["logger"], "server");
        assert_eq!(entry["http_listen_addr"], "localhost:8000");
        assert!(entry.get("kosong").is_none());
        let ts = entry["timestamp"].as_str().unwrap();
        assert!(ts.ends_with('Z') && ts.len() == "2006-01-02T15:04:05.000Z".len());
    }

    #[test]
    fn log_severity_mengikuti_level() {
        let buffer = SharedBuffer::default();
        let log = test_logger(&buffer, Level::Debug, Format::Json);
        log.debug("d", Fields::new());
        log.info("i", Fields::new());
        log.warn("w", Fields::new());
        log.error("e", Fields::new());

        let lines = buffer.lines();
        let want = [
            ("DEBUG", "debug"),
            ("INFO", "info"),
            ("WARNING", "warn"),
            ("ERROR", "error"),
        ];
        assert_eq!(lines.len(), want.len());
        for (entry, (severity, level)) in lines.iter().zip(want) {
            assert_eq!(entry["severity"], severity);
            assert_eq!(entry["level"], level);
        }
    }

    #[test]
    fn log_menyaring_level_di_bawah_ambang() {
        let buffer = SharedBuffer::default();
        let log = test_logger(&buffer, Level::Warn, Format::Json);
        log.debug("tidak tampil", Fields::new());
        log.info("tidak tampil", Fields::new());
        log.warn("tampil", Fields::new());
        log.error("tampil juga", Fields::new());
        assert_eq!(buffer.lines().len(), 2);
    }

    #[test]
    fn log_dengan_trace_menambahkan_field_gcp() {
        let buffer = SharedBuffer::default();
        let log = Logger::new(
            LogConfig {
                service: "svc".to_string(),
                version: "1".to_string(),
                environment: "test".to_string(),
                gcp_project: Some("proyek-uji".to_string()),
                level: Level::Info,
                format: Format::Json,
            },
            Box::new(buffer.clone()),
        );
        log.with_request("4bf92f3577b34da6a3ce929d0e0e4736", "00f067aa0ba902b7")
            .info("request", Fields::new());

        let entry = &buffer.lines()[0];
        assert_eq!(entry["trace_id"], "4bf92f3577b34da6a3ce929d0e0e4736");
        assert_eq!(entry["span_id"], "00f067aa0ba902b7");
        assert_eq!(
            entry["logging.googleapis.com/trace"],
            "projects/proyek-uji/traces/4bf92f3577b34da6a3ce929d0e0e4736"
        );
        assert_eq!(entry["logging.googleapis.com/spanId"], "00f067aa0ba902b7");
    }

    #[test]
    fn log_tanpa_project_gcp_tidak_menambah_field_khusus() {
        let buffer = SharedBuffer::default();
        let log = test_logger(&buffer, Level::Info, Format::Json);
        log.with_request("abc", "def")
            .info("request", Fields::new());
        let entry = &buffer.lines()[0];
        assert!(entry.get("logging.googleapis.com/trace").is_none());
        assert_eq!(entry["trace_id"], "abc");
    }

    #[test]
    fn log_format_text() {
        let buffer = SharedBuffer::default();
        let log = test_logger(&buffer, Level::Info, Format::Text);
        log.warn(
            "login failed",
            fields([
                ("reason", json!("invalid_credentials")),
                ("email", json!("a@b.c")),
            ]),
        );
        let raw = String::from_utf8(buffer.0.lock().unwrap().clone()).unwrap();
        for want in [
            "WARNING",
            "login failed",
            "reason=invalid_credentials",
            "email=a@b.c",
            "service=katalog-peralatan",
        ] {
            assert!(
                raw.contains(want),
                "baris text log tidak mengandung {want}: {raw}"
            );
        }
    }
}
