package httpdelivery

import (
	"context"
	"fmt"
	"io"
	"net/http"
	"net/http/httptest"
	"net/url"
	"strings"
	"sync/atomic"
	"testing"
	"time"

	"golang.org/x/crypto/bcrypt"

	"katalog-peralatan/internal/config"
	"katalog-peralatan/internal/infrastructure/logging"
	"katalog-peralatan/internal/infrastructure/persistence"
	"katalog-peralatan/internal/infrastructure/security"
	"katalog-peralatan/internal/usecase"
)

// benchDBSeq memastikan setiap benchmark memakai database SQLite in-memory
// sendiri sehingga tidak saling memengaruhi.
var benchDBSeq int64

type benchEnv struct {
	handler http.Handler
	db      *persistence.DB
	cookie  *http.Cookie
	csrf    string
}

func newBenchEnv(b *testing.B) *benchEnv {
	b.Helper()

	cfg := config.Config{
		AppName:          "Katalog Peralatan Kantor (Bench)",
		Env:              "bench",
		DBDriver:         "sqlite",
		DBName:           fmt.Sprintf("file:benchdb%d?mode=memory&cache=shared", atomic.AddInt64(&benchDBSeq, 1)),
		SessionLifetime:  time.Hour,
		RememberLifetime: 24 * time.Hour,
		CookieName:       "katalog_session",
		BcryptCost:       bcrypt.MinCost,
		LogLevel:         "error",
		LogFormat:        "json",
	}

	db, err := persistence.Open(cfg)
	if err != nil {
		b.Fatalf("buka database: %v", err)
	}
	b.Cleanup(func() { _ = db.Close() })

	ctx := context.Background()
	if err := db.Migrate(ctx); err != nil {
		b.Fatalf("migrate: %v", err)
	}

	hasher := security.NewBcryptHasher(bcrypt.MinCost)
	log := logging.New(logging.Config{
		Service:     "katalog-peralatan",
		Version:     config.Version,
		Environment: "bench",
		Level:       logging.LevelError,
		Format:      logging.FormatJSON,
		Out:         io.Discard,
	})

	seeder := persistence.NewSeeder(db, hasher, log.With(logging.Fields{"logger": "database"}))
	if err := seeder.Seed(ctx); err != nil {
		b.Fatalf("seed: %v", err)
	}

	users := persistence.NewUserRepository(db)
	categories := persistence.NewCategoryRepository(db)
	equipment := persistence.NewEquipmentRepository(db)
	sessions := persistence.NewSessionRepository(db)

	sessionSvc := usecase.NewSessionService(sessions, cfg.SessionLifetime, cfg.RememberLifetime)
	authSvc := usecase.NewAuthService(users, sessionSvc, hasher)
	equipmentSvc := usecase.NewEquipmentService(equipment, categories)

	srv, err := New(cfg, authSvc, sessionSvc, equipmentSvc, log)
	if err != nil {
		b.Fatalf("server: %v", err)
	}
	handler := srv.Handler()

	// Login admin sekali di luar pengukuran untuk mendapatkan cookie sesi dan
	// token CSRF yang dipakai benchmark terautentikasi.
	rec := benchRequest(handler, http.MethodGet, "/login", "", nil, nil)
	match := csrfMetaRe.FindStringSubmatch(rec.Body.String())
	if len(match) != 2 {
		b.Fatalf("token CSRF login tidak ditemukan")
	}
	guestCookies := rec.Result().Cookies()
	if len(guestCookies) == 0 {
		b.Fatalf("cookie sesi tamu tidak ditemukan")
	}

	form := url.Values{
		"_token":   {match[1]},
		"email":    {"admin@example.com"},
		"password": {"password"},
	}.Encode()
	rec = benchRequest(handler, http.MethodPost, "/login", form, guestCookies[0], nil)
	if rec.Code != http.StatusFound {
		b.Fatalf("login admin gagal: status %d", rec.Code)
	}

	var sessionID string
	for _, c := range rec.Result().Cookies() {
		if c.Name == cfg.CookieName && c.Value != "" {
			sessionID = c.Value
		}
	}
	if sessionID == "" {
		b.Fatalf("cookie sesi hasil login tidak ditemukan")
	}

	var csrf string
	err = db.SQL().QueryRowContext(ctx, `SELECT csrf_token FROM sessions WHERE id = ?`, sessionID).Scan(&csrf)
	if err != nil {
		b.Fatalf("ambil token CSRF sesi: %v", err)
	}

	return &benchEnv{
		handler: handler,
		db:      db,
		cookie:  &http.Cookie{Name: cfg.CookieName, Value: sessionID},
		csrf:    csrf,
	}
}

// benchRequest menjalankan satu request langsung ke handler tanpa jaringan.
func benchRequest(handler http.Handler, method, target, body string, cookie *http.Cookie, headers map[string]string) *httptest.ResponseRecorder {
	var reader io.Reader
	if body != "" {
		reader = strings.NewReader(body)
	}
	req := httptest.NewRequest(method, target, reader)
	if body != "" {
		req.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	}
	for k, v := range headers {
		req.Header.Set(k, v)
	}
	if cookie != nil {
		req.AddCookie(cookie)
	}
	rec := httptest.NewRecorder()
	handler.ServeHTTP(rec, req)
	return rec
}

// BenchmarkLoginPage mengukur GET /login (membuat sesi tamu + render template).
func BenchmarkLoginPage(b *testing.B) {
	env := newBenchEnv(b)
	b.ReportAllocs()
	b.ResetTimer()
	for i := 0; i < b.N; i++ {
		rec := benchRequest(env.handler, http.MethodGet, "/login", "", nil, nil)
		if rec.Code != http.StatusOK {
			b.Fatalf("status %d, ingin 200", rec.Code)
		}
	}
}

// BenchmarkEquipmentIndex mengukur GET /equipment sebagai admin yang login.
func BenchmarkEquipmentIndex(b *testing.B) {
	env := newBenchEnv(b)
	b.ReportAllocs()
	b.ResetTimer()
	for i := 0; i < b.N; i++ {
		rec := benchRequest(env.handler, http.MethodGet, "/equipment", "", env.cookie, nil)
		if rec.Code != http.StatusOK {
			b.Fatalf("status %d, ingin 200", rec.Code)
		}
	}
}

// BenchmarkAPIList mengukur GET /api/equipment (daftar default 8 baris).
func BenchmarkAPIList(b *testing.B) {
	env := newBenchEnv(b)
	headers := map[string]string{"Accept": "application/json"}
	b.ReportAllocs()
	b.ResetTimer()
	for i := 0; i < b.N; i++ {
		rec := benchRequest(env.handler, http.MethodGet, "/api/equipment", "", env.cookie, headers)
		if rec.Code != http.StatusOK {
			b.Fatalf("status %d, ingin 200", rec.Code)
		}
	}
}

// BenchmarkAPISearchFilter mengukur GET /api/equipment dengan pencarian dan filter status.
func BenchmarkAPISearchFilter(b *testing.B) {
	env := newBenchEnv(b)
	headers := map[string]string{"Accept": "application/json"}
	b.ReportAllocs()
	b.ResetTimer()
	for i := 0; i < b.N; i++ {
		rec := benchRequest(env.handler, http.MethodGet, "/api/equipment?search=laptop&status=aktif", "", env.cookie, headers)
		if rec.Code != http.StatusOK {
			b.Fatalf("status %d, ingin 200", rec.Code)
		}
	}
}

// BenchmarkAPICreate mengukur POST /equipment (tambah peralatan sebagai admin).
// Baris yang dibuat dihapus lagi di luar area pengukuran agar ukuran tabel stabil.
func BenchmarkAPICreate(b *testing.B) {
	env := newBenchEnv(b)
	b.ReportAllocs()
	b.ResetTimer()
	for i := 0; i < b.N; i++ {
		code := fmt.Sprintf("BENCH-%06d", i)
		form := url.Values{
			"_token":      {env.csrf},
			"code":        {code},
			"name":        {"Peralatan Benchmark"},
			"category_id": {"1"},
			"status":      {"aktif"},
		}.Encode()
		rec := benchRequest(env.handler, http.MethodPost, "/equipment", form, env.cookie, nil)
		if rec.Code != http.StatusFound {
			b.Fatalf("status %d, ingin 302; body: %s", rec.Code, rec.Body.String())
		}
		b.StopTimer()
		_, _ = env.db.SQL().ExecContext(context.Background(), `DELETE FROM equipment WHERE code = ?`, code)
		b.StartTimer()
	}
}
