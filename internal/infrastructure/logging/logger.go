// Package logging menyediakan logger terstruktur dengan satu baris per log.
//
// Format default adalah JSON (stdout) dengan skema field yang sama untuk
// Google Cloud Logging, Elastic Stack (ELK), dan Grafana Loki:
//
//	{
//	  "timestamp": "2026-12-21T04:24:11.123Z",
//	  "severity": "INFO",              // field khusus Google Cloud Logging
//	  "level": "info",                 // dipakai Loki / ELK
//	  "message": "http request completed",
//	  "service": "katalog-peralatan",
//	  "service_version": "1.0.0",
//	  "environment": "production",
//	  "logger": "http",
//	  "trace_id": "...",
//	  "span_id": "...",
//	  "event_action": "http.request",
//	  "event_outcome": "success",
//	  "http_request_method": "GET",
//	  "http_request_path": "/equipment",
//	  "http_response_status": 200,
//	  "http_response_latency_ms": 12.34,
//	  "http_response_bytes": 5120,
//	  "client_ip": "127.0.0.1",
//	  "user_agent": "Mozilla/5.0",
//	  "user_id": 1,
//	  "user_role": "admin"
//	}
//
// Field logging.googleapis.com/trace dan logging.googleapis.com/spanId
// ditambahkan otomatis bila GOOGLE_CLOUD_PROJECT di-set.
package logging

import (
	"context"
	"encoding/json"
	"fmt"
	"io"
	"os"
	"sort"
	"strconv"
	"strings"
	"sync"
	"time"
)

// Level adalah tingkat keparahan log.
type Level int

const (
	LevelDebug Level = iota
	LevelInfo
	LevelWarn
	LevelError
)

// ParseLevel mengubah string level menjadi Level (default info).
func ParseLevel(s string) Level {
	switch strings.ToLower(strings.TrimSpace(s)) {
	case "debug":
		return LevelDebug
	case "warn", "warning":
		return LevelWarn
	case "error":
		return LevelError
	default:
		return LevelInfo
	}
}

// String mengembalikan nama level huruf kecil (field "level").
func (l Level) String() string {
	switch l {
	case LevelDebug:
		return "debug"
	case LevelWarn:
		return "warn"
	case LevelError:
		return "error"
	default:
		return "info"
	}
}

// Severity mengembalikan nilai severity yang dikenali Google Cloud Logging.
func (l Level) Severity() string {
	switch l {
	case LevelDebug:
		return "DEBUG"
	case LevelWarn:
		return "WARNING"
	case LevelError:
		return "ERROR"
	default:
		return "INFO"
	}
}

// Format adalah format keluaran log.
type Format string

const (
	FormatJSON Format = "json"
	FormatText Format = "text"
)

// ParseFormat mengubah string format menjadi Format (default json).
func ParseFormat(s string) Format {
	if strings.EqualFold(strings.TrimSpace(s), "text") {
		return FormatText
	}
	return FormatJSON
}

// Fields adalah kumpulan field tambahan pada satu baris log.
type Fields map[string]any

// Config mengatur logger.
type Config struct {
	Service     string
	Version     string
	Environment string
	GCPProject  string
	Level       Level
	Format      Format
	Out         io.Writer
}

// Logger menulis log terstruktur dan aman dipakai bersamaan dari banyak goroutine.
type Logger struct {
	mu         *sync.Mutex
	out        io.Writer
	level      Level
	format     Format
	base       Fields
	gcpProject string
	now        func() time.Time
}

const timestampLayout = "2006-01-02T15:04:05.000Z"

// New membuat logger baru dengan field dasar service, versi, dan environment.
func New(cfg Config) *Logger {
	out := cfg.Out
	if out == nil {
		out = os.Stdout
	}
	format := cfg.Format
	if format == "" {
		format = FormatJSON
	}
	return &Logger{
		mu:     &sync.Mutex{},
		out:    out,
		level:  cfg.Level,
		format: format,
		base: Fields{
			"service":         cfg.Service,
			"service_version": cfg.Version,
			"environment":     cfg.Environment,
			"logger":          "app",
		},
		gcpProject: cfg.GCPProject,
		now:        time.Now,
	}
}

var nop = &Logger{
	mu:     &sync.Mutex{},
	out:    io.Discard,
	level:  Level(99),
	format: FormatJSON,
	base:   Fields{},
	now:    time.Now,
}

// Nop mengembalikan logger yang membuang semua log.
func Nop() *Logger { return nop }

// With mengembalikan salinan logger dengan field dasar tambahan. Field
// bernilai nil diabaikan agar tidak menghasilkan "null" di log.
func (l *Logger) With(fields Fields) *Logger {
	if l == nil {
		return nop
	}
	merged := make(Fields, len(l.base)+len(fields))
	for k, v := range l.base {
		merged[k] = v
	}
	for k, v := range fields {
		if v != nil {
			merged[k] = v
		}
	}
	clone := *l
	clone.base = merged
	return &clone
}

// WithRequest mengembalikan logger dengan konteks trace sebuah request. Bila
// GOOGLE_CLOUD_PROJECT di-set, field khusus Cloud Logging ikut ditambahkan.
func (l *Logger) WithRequest(traceID, spanID string) *Logger {
	if l == nil {
		return nop
	}
	fields := Fields{"trace_id": traceID, "span_id": spanID}
	if l.gcpProject != "" {
		fields["logging.googleapis.com/trace"] = "projects/" + l.gcpProject + "/traces/" + traceID
		fields["logging.googleapis.com/spanId"] = spanID
	}
	return l.With(fields)
}

// Debug menulis log level debug.
func (l *Logger) Debug(message string, fields Fields) { l.write(LevelDebug, message, fields) }

// Info menulis log level info.
func (l *Logger) Info(message string, fields Fields) { l.write(LevelInfo, message, fields) }

// Warn menulis log level warning.
func (l *Logger) Warn(message string, fields Fields) { l.write(LevelWarn, message, fields) }

// Error menulis log level error.
func (l *Logger) Error(message string, fields Fields) { l.write(LevelError, message, fields) }

func (l *Logger) write(level Level, message string, fields Fields) {
	if l == nil || level < l.level {
		return
	}

	entry := make(Fields, len(l.base)+len(fields)+5)
	for k, v := range l.base {
		entry[k] = v
	}
	for k, v := range fields {
		if v != nil {
			entry[k] = v
		}
	}
	// Field inti ditulis terakhir agar tidak bisa tertimpa field tambahan.
	entry["timestamp"] = l.now().UTC().Format(timestampLayout)
	entry["severity"] = level.Severity()
	entry["level"] = level.String()
	entry["message"] = message

	var line []byte
	if l.format == FormatText {
		line = []byte(formatText(entry))
	} else {
		encoded, err := json.Marshal(entry)
		if err != nil {
			encoded = []byte(`{"severity":"ERROR","level":"error","message":"gagal meng-encode log"}`)
		}
		line = append(encoded, '\n')
	}

	l.mu.Lock()
	defer l.mu.Unlock()
	_, _ = l.out.Write(line)
}

func formatText(entry Fields) string {
	var b strings.Builder
	b.WriteString(fmt.Sprint(entry["timestamp"]))
	b.WriteByte(' ')
	b.WriteString(fmt.Sprint(entry["severity"]))
	b.WriteByte(' ')
	b.WriteString(fmt.Sprint(entry["message"]))

	keys := make([]string, 0, len(entry))
	for k := range entry {
		switch k {
		case "timestamp", "severity", "level", "message":
			continue
		}
		keys = append(keys, k)
	}
	sort.Strings(keys)
	for _, k := range keys {
		b.WriteByte(' ')
		b.WriteString(k)
		b.WriteByte('=')
		b.WriteString(formatValue(entry[k]))
	}
	b.WriteByte('\n')
	return b.String()
}

func formatValue(v any) string {
	switch val := v.(type) {
	case string:
		if val == "" || strings.ContainsAny(val, " \t\n\"=") {
			return strconv.Quote(val)
		}
		return val
	case float64:
		return strconv.FormatFloat(val, 'f', -1, 64)
	default:
		return fmt.Sprint(val)
	}
}

type ctxKey struct{}

// WithContext menyimpan logger ke context agar dapat diambil komponen lain
// (usecase, repository) dan otomatis membawa trace_id request.
func WithContext(ctx context.Context, l *Logger) context.Context {
	return context.WithValue(ctx, ctxKey{}, l)
}

// FromContext mengambil logger dari context. Bila tidak ada, dikembalikan
// logger Nop sehingga pemanggilan log aman dilakukan.
func FromContext(ctx context.Context) *Logger {
	if ctx != nil {
		if l, ok := ctx.Value(ctxKey{}).(*Logger); ok && l != nil {
			return l
		}
	}
	return nop
}
