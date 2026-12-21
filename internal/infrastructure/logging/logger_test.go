package logging

import (
	"bytes"
	"context"
	"encoding/json"
	"strings"
	"testing"
)

func decodeLines(t *testing.T, buf *bytes.Buffer) []map[string]any {
	t.Helper()
	lines := strings.Split(strings.TrimSpace(buf.String()), "\n")
	out := make([]map[string]any, 0, len(lines))
	for _, line := range lines {
		if line == "" {
			continue
		}
		var entry map[string]any
		if err := json.Unmarshal([]byte(line), &entry); err != nil {
			t.Fatalf("baris log bukan JSON valid: %v; baris: %s", err, line)
		}
		out = append(out, entry)
	}
	return out
}

func TestLogJSONMemuatFieldStandar(t *testing.T) {
	var buf bytes.Buffer
	log := New(Config{
		Service:     "katalog-peralatan",
		Version:     "1.0.0",
		Environment: "test",
		Level:       LevelInfo,
		Format:      FormatJSON,
		Out:         &buf,
	})

	log.Info("server started", Fields{"logger": "server", "http_listen_addr": "localhost:8000", "kosong": nil})

	entries := decodeLines(t, &buf)
	if len(entries) != 1 {
		t.Fatalf("jumlah baris = %d, ingin 1", len(entries))
	}
	entry := entries[0]

	want := map[string]any{
		"severity":         "INFO",
		"level":            "info",
		"message":          "server started",
		"service":          "katalog-peralatan",
		"service_version":  "1.0.0",
		"environment":      "test",
		"logger":           "server",
		"http_listen_addr": "localhost:8000",
	}
	for key, expected := range want {
		if entry[key] != expected {
			t.Fatalf("field %q = %v, ingin %v", key, entry[key], expected)
		}
	}
	if _, ok := entry["kosong"]; ok {
		t.Fatal("field bernilai nil tidak boleh ikut ditulis")
	}
	ts, _ := entry["timestamp"].(string)
	if !strings.HasSuffix(ts, "Z") || len(ts) != len("2006-01-02T15:04:05.000Z") {
		t.Fatalf("timestamp = %q, ingin format RFC3339 UTC dengan milidetik", ts)
	}
}

func TestLogSeverityMengikutiLevel(t *testing.T) {
	var buf bytes.Buffer
	log := New(Config{Service: "svc", Version: "1", Environment: "test", Level: LevelDebug, Out: &buf})

	log.Debug("d", nil)
	log.Info("i", nil)
	log.Warn("w", nil)
	log.Error("e", nil)

	entries := decodeLines(t, &buf)
	wantSeverity := []string{"DEBUG", "INFO", "WARNING", "ERROR"}
	wantLevel := []string{"debug", "info", "warn", "error"}
	if len(entries) != len(wantSeverity) {
		t.Fatalf("jumlah baris = %d, ingin %d", len(entries), len(wantSeverity))
	}
	for i := range entries {
		if entries[i]["severity"] != wantSeverity[i] || entries[i]["level"] != wantLevel[i] {
			t.Fatalf("baris %d: severity=%v level=%v, ingin %s/%s", i, entries[i]["severity"], entries[i]["level"], wantSeverity[i], wantLevel[i])
		}
	}
}

func TestLogMenyaringLevelDiBawahAmbang(t *testing.T) {
	var buf bytes.Buffer
	log := New(Config{Service: "svc", Version: "1", Environment: "test", Level: LevelWarn, Out: &buf})

	log.Debug("tidak tampil", nil)
	log.Info("tidak tampil", nil)
	log.Warn("tampil", nil)
	log.Error("tampil juga", nil)

	entries := decodeLines(t, &buf)
	if len(entries) != 2 {
		t.Fatalf("jumlah baris = %d, ingin 2", len(entries))
	}
}

func TestLogDenganTraceMenambahkanFieldGCP(t *testing.T) {
	var buf bytes.Buffer
	log := New(Config{
		Service:     "svc",
		Version:     "1",
		Environment: "test",
		GCPProject:  "proyek-uji",
		Out:         &buf,
	})

	reqLog := log.WithRequest("4bf92f3577b34da6a3ce929d0e0e4736", "00f067aa0ba902b7")
	reqLog.Info("request", nil)

	entry := decodeLines(t, &buf)[0]
	if entry["trace_id"] != "4bf92f3577b34da6a3ce929d0e0e4736" {
		t.Fatalf("trace_id = %v", entry["trace_id"])
	}
	if entry["span_id"] != "00f067aa0ba902b7" {
		t.Fatalf("span_id = %v", entry["span_id"])
	}
	if entry["logging.googleapis.com/trace"] != "projects/proyek-uji/traces/4bf92f3577b34da6a3ce929d0e0e4736" {
		t.Fatalf("logging.googleapis.com/trace = %v", entry["logging.googleapis.com/trace"])
	}
	if entry["logging.googleapis.com/spanId"] != "00f067aa0ba902b7" {
		t.Fatalf("logging.googleapis.com/spanId = %v", entry["logging.googleapis.com/spanId"])
	}
}

func TestLogTanpaProjectGCPTidakMenambahFieldKhusus(t *testing.T) {
	var buf bytes.Buffer
	log := New(Config{Service: "svc", Version: "1", Environment: "test", Out: &buf})
	log.WithRequest("abc", "def").Info("request", nil)

	entry := decodeLines(t, &buf)[0]
	if _, ok := entry["logging.googleapis.com/trace"]; ok {
		t.Fatal("field trace GCP tidak boleh ada tanpa GOOGLE_CLOUD_PROJECT")
	}
	if entry["trace_id"] != "abc" {
		t.Fatalf("trace_id = %v, ingin abc", entry["trace_id"])
	}
}

func TestLogFormatText(t *testing.T) {
	var buf bytes.Buffer
	log := New(Config{Service: "svc", Version: "1", Environment: "test", Format: FormatText, Out: &buf})
	log.Warn("login failed", Fields{"reason": "invalid_credentials", "email": "a@b.c"})

	line := strings.TrimSpace(buf.String())
	for _, want := range []string{"WARNING", "login failed", "reason=invalid_credentials", "email=a@b.c", "service=svc"} {
		if !strings.Contains(line, want) {
			t.Fatalf("baris text log tidak mengandung %q: %s", want, line)
		}
	}
}

func TestLoggerDariContext(t *testing.T) {
	if got := FromContext(context.Background()); got != nop {
		t.Fatal("FromContext tanpa logger harus mengembalikan Nop")
	}

	var buf bytes.Buffer
	log := New(Config{Service: "svc", Version: "1", Environment: "test", Out: &buf})
	ctx := WithContext(context.Background(), log)
	FromContext(ctx).Info("dari context", nil)

	if !strings.Contains(buf.String(), `"message":"dari context"`) {
		t.Fatalf("log dari context tidak tertulis: %s", buf.String())
	}

	// Logger Nop aman dipanggil dan tidak menulis apa pun.
	Nop().Error("tidak tampil", nil)
}
