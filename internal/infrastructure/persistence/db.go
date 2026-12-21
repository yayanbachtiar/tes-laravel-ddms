// Package persistence adalah implementasi repository berbasis SQL. Seluruh
// query ditulis dengan placeholder "?" agar portabel antara MySQL dan SQLite.
package persistence

import (
	"database/sql"
	"fmt"
	"net"
	"strings"

	mysqlDriver "github.com/go-sql-driver/mysql"
	_ "modernc.org/sqlite"

	"katalog-peralatan/internal/config"
)

// DB membungkus koneksi database beserta dialek yang dipakai ("mysql" atau
// "sqlite").
type DB struct {
	db     *sql.DB
	driver string
}

// Open membuka koneksi database sesuai konfigurasi.
func Open(cfg config.Config) (*DB, error) {
	switch cfg.DBDriver {
	case "sqlite", "sqlite3":
		dsn := cfg.DBName
		if dsn == ":memory:" {
			dsn = "file::memory:?cache=shared&_pragma=foreign_keys(1)"
		} else if !strings.HasPrefix(dsn, "file:") {
			dsn = "file:" + dsn + "?_pragma=foreign_keys(1)&_pragma=busy_timeout(5000)"
		}
		db, err := sql.Open("sqlite", dsn)
		if err != nil {
			return nil, err
		}
		// SQLite hanya mengizinkan satu penulis; satu koneksi menghindari
		// error "database is locked" pada beban bersamaan.
		db.SetMaxOpenConns(1)
		if err := db.Ping(); err != nil {
			return nil, err
		}
		return &DB{db: db, driver: "sqlite"}, nil

	case "mysql", "mariadb":
		c := mysqlDriver.NewConfig()
		c.User = cfg.DBUser
		c.Passwd = cfg.DBPass
		c.Net = "tcp"
		c.Addr = net.JoinHostPort(cfg.DBHost, cfg.DBPort)
		c.DBName = cfg.DBName
		c.ParseTime = false
		c.Collation = "utf8mb4_unicode_ci"
		c.Params = map[string]string{"charset": "utf8mb4"}
		db, err := sql.Open("mysql", c.FormatDSN())
		if err != nil {
			return nil, err
		}
		db.SetMaxOpenConns(10)
		db.SetMaxIdleConns(5)
		if err := db.Ping(); err != nil {
			return nil, fmt.Errorf("gagal terhubung ke MySQL (%s:%s/%s): %w", cfg.DBHost, cfg.DBPort, cfg.DBName, err)
		}
		return &DB{db: db, driver: "mysql"}, nil

	default:
		return nil, fmt.Errorf("DB_CONNECTION tidak dikenal: %q (gunakan mysql atau sqlite)", cfg.DBDriver)
	}
}

// Close menutup koneksi database.
func (d *DB) Close() error { return d.db.Close() }

// Driver mengembalikan dialek database yang aktif ("mysql" atau "sqlite").
func (d *DB) Driver() string { return d.driver }

// SQL mengembalikan *sql.DB mentah (dipakai untuk kebutuhan operasional
// seperti migrasi dan pengujian).
func (d *DB) SQL() *sql.DB { return d.db }
