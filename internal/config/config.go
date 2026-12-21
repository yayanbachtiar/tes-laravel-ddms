// Package config memuat konfigurasi aplikasi dari environment variable
// (dengan dukungan file .env sederhana).
package config

import (
	"os"
	"strconv"
	"strings"
	"time"
)

// Version adalah versi aplikasi yang ikut dicatat pada setiap baris log.
const Version = "1.0.0"

// Config menyimpan konfigurasi aplikasi yang dibaca dari environment variable.
type Config struct {
	AppName string
	Env     string // APP_ENV, mis. development | staging | production
	Addr    string

	DBDriver string // "mysql" atau "sqlite"
	DBHost   string
	DBPort   string
	DBName   string
	DBUser   string
	DBPass   string

	SessionLifetime  time.Duration
	RememberLifetime time.Duration
	CookieName       string
	BcryptCost       int

	LogLevel   string // debug | info | warn | error
	LogFormat  string // json | text
	GCPProject string // GOOGLE_CLOUD_PROJECT (opsional, untuk korelasi trace di Cloud Logging)
}

// LoadConfig membaca konfigurasi dari environment dengan nilai default yang
// sama seperti aplikasi Laravel (lihat .env.example).
func LoadConfig() Config {
	driver := strings.ToLower(env("DB_CONNECTION", "mysql"))

	defaultDB := "katalog_peralatan"
	if driver == "sqlite" || driver == "sqlite3" {
		defaultDB = "katalog.sqlite"
	}

	addr := env("APP_ADDR", "")
	if addr == "" {
		addr = ":" + env("PORT", "8000")
	}

	lifetime, _ := strconv.Atoi(env("SESSION_LIFETIME", "120"))
	if lifetime <= 0 {
		lifetime = 120
	}

	cost, _ := strconv.Atoi(env("BCRYPT_ROUNDS", "12"))
	if cost < 4 || cost > 31 {
		cost = 12
	}

	return Config{
		AppName:          env("APP_NAME", "Katalog Peralatan Kantor"),
		Env:              env("APP_ENV", "development"),
		Addr:             addr,
		DBDriver:         driver,
		DBHost:           env("DB_HOST", "127.0.0.1"),
		DBPort:           env("DB_PORT", "3306"),
		DBName:           env("DB_DATABASE", defaultDB),
		DBUser:           env("DB_USERNAME", "root"),
		DBPass:           env("DB_PASSWORD", ""),
		SessionLifetime:  time.Duration(lifetime) * time.Minute,
		RememberLifetime: 30 * 24 * time.Hour,
		CookieName:       env("SESSION_COOKIE", "katalog_session"),
		BcryptCost:       cost,
		LogLevel:         env("LOG_LEVEL", "info"),
		LogFormat:        env("LOG_FORMAT", "json"),
		GCPProject:       env("GOOGLE_CLOUD_PROJECT", ""),
	}
}

// LoadDotEnv membaca file .env sederhana (KEY=VALUE) bila ada. Variabel yang
// sudah di-set di environment tidak ditimpa.
func LoadDotEnv(path string) {
	data, err := os.ReadFile(path)
	if err != nil {
		return
	}
	for _, line := range strings.Split(string(data), "\n") {
		line = strings.TrimSpace(line)
		if line == "" || strings.HasPrefix(line, "#") {
			continue
		}
		key, val, ok := strings.Cut(line, "=")
		if !ok {
			continue
		}
		key = strings.TrimSpace(key)
		val = strings.TrimSpace(val)
		if len(val) >= 2 && ((val[0] == '"' && val[len(val)-1] == '"') || (val[0] == '\'' && val[len(val)-1] == '\'')) {
			val = val[1 : len(val)-1]
		}
		if _, exists := os.LookupEnv(key); !exists {
			_ = os.Setenv(key, val)
		}
	}
}

func env(key, fallback string) string {
	if v, ok := os.LookupEnv(key); ok && v != "" {
		return v
	}
	return fallback
}
