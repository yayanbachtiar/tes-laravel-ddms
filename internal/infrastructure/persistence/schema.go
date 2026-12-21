package persistence

import (
	"context"
	"fmt"
	"time"
)

var schemaMySQL = []string{
	`CREATE TABLE IF NOT EXISTS users (
		id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
		name VARCHAR(255) NOT NULL,
		email VARCHAR(255) NOT NULL,
		role VARCHAR(16) NOT NULL DEFAULT 'viewer',
		password VARCHAR(255) NOT NULL,
		created_at DATETIME NULL,
		updated_at DATETIME NULL,
		UNIQUE KEY users_email_unique (email)
	) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci`,
	`CREATE TABLE IF NOT EXISTS categories (
		id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
		name VARCHAR(255) NOT NULL,
		created_at DATETIME NULL,
		updated_at DATETIME NULL,
		UNIQUE KEY categories_name_unique (name)
	) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci`,
	`CREATE TABLE IF NOT EXISTS equipment (
		id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
		code VARCHAR(255) NOT NULL,
		name VARCHAR(255) NOT NULL,
		category_id BIGINT UNSIGNED NOT NULL,
		status VARCHAR(16) NOT NULL DEFAULT 'aktif',
		created_at DATETIME NULL,
		updated_at DATETIME NULL,
		UNIQUE KEY equipment_code_unique (code),
		KEY equipment_category_id_index (category_id),
		CONSTRAINT equipment_category_id_foreign FOREIGN KEY (category_id) REFERENCES categories (id) ON DELETE CASCADE
	) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci`,
	`CREATE TABLE IF NOT EXISTS sessions (
		id VARCHAR(64) NOT NULL PRIMARY KEY,
		user_id BIGINT UNSIGNED NULL,
		csrf_token VARCHAR(64) NOT NULL,
		flash_success VARCHAR(255) NULL,
		intended_url VARCHAR(255) NULL,
		created_at DATETIME NULL,
		expires_at DATETIME NOT NULL,
		KEY sessions_user_id_index (user_id),
		KEY sessions_expires_at_index (expires_at)
	) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci`,
}

var schemaSQLite = []string{
	`CREATE TABLE IF NOT EXISTS users (
		id INTEGER PRIMARY KEY AUTOINCREMENT,
		name TEXT NOT NULL,
		email TEXT NOT NULL UNIQUE,
		role TEXT NOT NULL DEFAULT 'viewer',
		password TEXT NOT NULL,
		created_at TEXT NULL,
		updated_at TEXT NULL
	)`,
	`CREATE TABLE IF NOT EXISTS categories (
		id INTEGER PRIMARY KEY AUTOINCREMENT,
		name TEXT NOT NULL UNIQUE,
		created_at TEXT NULL,
		updated_at TEXT NULL
	)`,
	`CREATE TABLE IF NOT EXISTS equipment (
		id INTEGER PRIMARY KEY AUTOINCREMENT,
		code TEXT NOT NULL UNIQUE,
		name TEXT NOT NULL,
		category_id INTEGER NOT NULL REFERENCES categories (id) ON DELETE CASCADE,
		status TEXT NOT NULL DEFAULT 'aktif',
		created_at TEXT NULL,
		updated_at TEXT NULL
	)`,
	`CREATE INDEX IF NOT EXISTS equipment_category_id_index ON equipment (category_id)`,
	`CREATE TABLE IF NOT EXISTS sessions (
		id TEXT NOT NULL PRIMARY KEY,
		user_id INTEGER NULL,
		csrf_token TEXT NOT NULL,
		flash_success TEXT NULL,
		intended_url TEXT NULL,
		created_at TEXT NULL,
		expires_at TEXT NOT NULL
	)`,
	`CREATE INDEX IF NOT EXISTS sessions_user_id_index ON sessions (user_id)`,
	`CREATE INDEX IF NOT EXISTS sessions_expires_at_index ON sessions (expires_at)`,
}

// Migrate membuat seluruh tabel yang dibutuhkan bila belum ada.
func (d *DB) Migrate(ctx context.Context) error {
	stmts := schemaMySQL
	if d.driver == "sqlite" {
		stmts = schemaSQLite
	}
	for _, stmt := range stmts {
		if _, err := d.db.ExecContext(ctx, stmt); err != nil {
			return fmt.Errorf("migrasi gagal: %w", err)
		}
	}
	return nil
}

// DropAll menghapus seluruh tabel aplikasi (dipakai oleh flag -fresh).
func (d *DB) DropAll(ctx context.Context) error {
	for _, table := range []string{"sessions", "equipment", "categories", "users"} {
		if _, err := d.db.ExecContext(ctx, "DROP TABLE IF EXISTS "+table); err != nil {
			return err
		}
	}
	return nil
}

func nowString() string {
	return time.Now().UTC().Format("2006-01-02 15:04:05")
}
