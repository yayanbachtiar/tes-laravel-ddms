package main

import (
	"database/sql"
	"fmt"
	"net"
	"strings"
	"time"

	mysqlDriver "github.com/go-sql-driver/mysql"
	"golang.org/x/crypto/bcrypt"
	_ "modernc.org/sqlite"
)

// Store membungkus koneksi database beserta query yang dipakai aplikasi.
// Query ditulis dengan placeholder "?" agar portabel antara MySQL dan SQLite.
type Store struct {
	db     *sql.DB
	driver string
}

func openDB(cfg Config) (*sql.DB, error) {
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
		return db, nil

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
		return db, nil

	default:
		return nil, fmt.Errorf("DB_CONNECTION tidak dikenal: %q (gunakan mysql atau sqlite)", cfg.DBDriver)
	}
}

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

// migrate membuat seluruh tabel yang dibutuhkan bila belum ada.
func (s *Store) migrate() error {
	stmts := schemaMySQL
	if s.driver == "sqlite" {
		stmts = schemaSQLite
	}
	for _, stmt := range stmts {
		if _, err := s.db.Exec(stmt); err != nil {
			return fmt.Errorf("migrasi gagal: %w", err)
		}
	}
	return nil
}

// dropAll menghapus seluruh tabel aplikasi (dipakai oleh flag -fresh).
func (s *Store) dropAll() error {
	tables := []string{"sessions", "equipment", "categories", "users"}
	for _, t := range tables {
		if _, err := s.db.Exec("DROP TABLE IF EXISTS " + t); err != nil {
			return err
		}
	}
	return nil
}

func nowString() string {
	return time.Now().UTC().Format("2006-01-02 15:04:05")
}

type seedEquipment struct {
	Code     string
	Name     string
	Category string
	Status   string
}

var seedCategories = []string{"Elektronik", "Furnitur", "Alat Tulis", "Peralatan Dapur Kantor"}

var seedUsers = []struct {
	Name     string
	Email    string
	Role     string
	Password string
}{
	{Name: "Admin", Email: "admin@example.com", Role: RoleAdmin, Password: "password"},
	{Name: "Viewer", Email: "viewer@example.com", Role: RoleViewer, Password: "password"},
}

var seedEquipmentItems = []seedEquipment{
	{Code: "ELK-001", Name: "Laptop Lenovo ThinkPad", Category: "Elektronik", Status: StatusAktif},
	{Code: "ELK-002", Name: "Monitor 24 inci", Category: "Elektronik", Status: StatusAktif},
	{Code: "ELK-003", Name: "Printer Laser", Category: "Elektronik", Status: StatusNonaktif},
	{Code: "FRN-001", Name: "Meja Kerja", Category: "Furnitur", Status: StatusAktif},
	{Code: "FRN-002", Name: "Kursi Ergonomis", Category: "Furnitur", Status: StatusAktif},
	{Code: "ATK-001", Name: "Paket Alat Tulis", Category: "Alat Tulis", Status: StatusAktif},
	{Code: "DPK-001", Name: "Dispenser Air", Category: "Peralatan Dapur Kantor", Status: StatusAktif},
	{Code: "DPK-002", Name: "Mesin Kopi", Category: "Peralatan Dapur Kantor", Status: StatusNonaktif},
}

// seed mengisi data awal: 4 kategori, 2 akun uji, dan 8 peralatan contoh.
// Operasi bersifat idempoten (update-or-create) sehingga aman dijalankan ulang.
func (s *Store) seed(bcryptCost int) error {
	tx, err := s.db.Begin()
	if err != nil {
		return err
	}
	defer func() { _ = tx.Rollback() }()

	now := nowString()

	categoryIDs := map[string]int64{}
	for _, name := range seedCategories {
		var id int64
		err := tx.QueryRow(`SELECT id FROM categories WHERE name = ?`, name).Scan(&id)
		if err == sql.ErrNoRows {
			res, err := tx.Exec(`INSERT INTO categories (name, created_at, updated_at) VALUES (?, ?, ?)`, name, now, now)
			if err != nil {
				return err
			}
			id, err = res.LastInsertId()
			if err != nil {
				return err
			}
		} else if err != nil {
			return err
		}
		categoryIDs[name] = id
	}

	for _, u := range seedUsers {
		hash, err := bcrypt.GenerateFromPassword([]byte(u.Password), bcryptCost)
		if err != nil {
			return err
		}
		var id int64
		err = tx.QueryRow(`SELECT id FROM users WHERE lower(email) = lower(?)`, u.Email).Scan(&id)
		if err == sql.ErrNoRows {
			if _, err := tx.Exec(
				`INSERT INTO users (name, email, role, password, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?)`,
				u.Name, u.Email, u.Role, string(hash), now, now,
			); err != nil {
				return err
			}
		} else if err != nil {
			return err
		} else {
			if _, err := tx.Exec(
				`UPDATE users SET name = ?, role = ?, password = ?, updated_at = ? WHERE id = ?`,
				u.Name, u.Role, string(hash), now, id,
			); err != nil {
				return err
			}
		}
	}

	for _, item := range seedEquipmentItems {
		catID, ok := categoryIDs[item.Category]
		if !ok {
			return fmt.Errorf("kategori seed tidak ditemukan: %s", item.Category)
		}
		var id int64
		err := tx.QueryRow(`SELECT id FROM equipment WHERE code = ?`, item.Code).Scan(&id)
		if err == sql.ErrNoRows {
			if _, err := tx.Exec(
				`INSERT INTO equipment (code, name, category_id, status, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?)`,
				item.Code, item.Name, catID, item.Status, now, now,
			); err != nil {
				return err
			}
		} else if err != nil {
			return err
		} else {
			if _, err := tx.Exec(
				`UPDATE equipment SET name = ?, category_id = ?, status = ?, updated_at = ? WHERE id = ?`,
				item.Name, catID, item.Status, now, id,
			); err != nil {
				return err
			}
		}
	}

	return tx.Commit()
}

func (s *Store) countUsers() (int, error) {
	var n int
	err := s.db.QueryRow(`SELECT COUNT(*) FROM users`).Scan(&n)
	return n, err
}

// ---- Users ----

func (s *Store) userByEmail(email string) (*User, error) {
	u := &User{}
	err := s.db.QueryRow(
		`SELECT id, name, email, role, password FROM users WHERE lower(email) = lower(?) LIMIT 1`, email,
	).Scan(&u.ID, &u.Name, &u.Email, &u.Role, &u.Password)
	if err == sql.ErrNoRows {
		return nil, nil
	}
	if err != nil {
		return nil, err
	}
	return u, nil
}

// ---- Categories ----

func (s *Store) categories() ([]Category, error) {
	rows, err := s.db.Query(`SELECT id, name FROM categories ORDER BY name ASC`)
	if err != nil {
		return nil, err
	}
	defer rows.Close()

	list := make([]Category, 0)
	for rows.Next() {
		var c Category
		if err := rows.Scan(&c.ID, &c.Name); err != nil {
			return nil, err
		}
		list = append(list, c)
	}
	return list, rows.Err()
}

func (s *Store) categoryExists(id int64) (bool, error) {
	var n int
	if err := s.db.QueryRow(`SELECT COUNT(*) FROM categories WHERE id = ?`, id).Scan(&n); err != nil {
		return false, err
	}
	return n > 0, nil
}

// ---- Equipment ----

func (s *Store) equipmentByID(id int64) (*Equipment, error) {
	e := &Equipment{}
	err := s.db.QueryRow(
		`SELECT e.id, e.code, e.name, e.category_id, COALESCE(c.name, ''), e.status
		 FROM equipment e LEFT JOIN categories c ON c.id = e.category_id
		 WHERE e.id = ?`, id,
	).Scan(&e.ID, &e.Code, &e.Name, &e.CategoryID, &e.CategoryName, &e.Status)
	if err == sql.ErrNoRows {
		return nil, nil
	}
	if err != nil {
		return nil, err
	}
	return e, nil
}

// equipmentCodeExists memeriksa apakah kode sudah dipakai peralatan lain.
// excludeID adalah id peralatan yang sedang diubah (0 saat membuat data baru).
func (s *Store) equipmentCodeExists(code string, excludeID int64) (bool, error) {
	var n int
	err := s.db.QueryRow(
		`SELECT COUNT(*) FROM equipment WHERE code = ? AND id <> ?`, code, excludeID,
	).Scan(&n)
	if err != nil {
		return false, err
	}
	return n > 0, nil
}

func (s *Store) createEquipment(in EquipmentInput) (int64, error) {
	now := nowString()
	res, err := s.db.Exec(
		`INSERT INTO equipment (code, name, category_id, status, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?)`,
		in.Code, in.Name, in.CategoryID, in.Status, now, now,
	)
	if err != nil {
		return 0, err
	}
	return res.LastInsertId()
}

func (s *Store) updateEquipment(id int64, in EquipmentInput) error {
	_, err := s.db.Exec(
		`UPDATE equipment SET code = ?, name = ?, category_id = ?, status = ?, updated_at = ? WHERE id = ?`,
		in.Code, in.Name, in.CategoryID, in.Status, nowString(), id,
	)
	return err
}

func (s *Store) deleteEquipment(id int64) error {
	_, err := s.db.Exec(`DELETE FROM equipment WHERE id = ?`, id)
	return err
}

// listEquipment menjalankan query daftar peralatan lengkap dengan filter,
// ringkasan (sebelum pagination), dan metadata pagination.
func (s *Store) listEquipment(f EquipmentFilter) ([]APIEquipment, PaginationMeta, Summary, error) {
	where := make([]string, 0, 3)
	args := make([]any, 0, 4)

	if f.Search != "" {
		where = append(where, "(e.code LIKE ? OR e.name LIKE ?)")
		pattern := "%" + f.Search + "%"
		args = append(args, pattern, pattern)
	}
	if f.CategoryID > 0 {
		where = append(where, "e.category_id = ?")
		args = append(args, f.CategoryID)
	}
	if f.Status != "" {
		where = append(where, "e.status = ?")
		args = append(args, f.Status)
	}

	whereSQL := ""
	if len(where) > 0 {
		whereSQL = " WHERE " + strings.Join(where, " AND ")
	}

	var summary Summary
	err := s.db.QueryRow(
		`SELECT COUNT(*),
		        COALESCE(SUM(CASE WHEN e.status = 'aktif' THEN 1 ELSE 0 END), 0),
		        COALESCE(SUM(CASE WHEN e.status = 'nonaktif' THEN 1 ELSE 0 END), 0)
		 FROM equipment e`+whereSQL,
		args...,
	).Scan(&summary.Total, &summary.Aktif, &summary.Nonaktif)
	if err != nil {
		return nil, PaginationMeta{}, Summary{}, err
	}

	lastPage := 1
	if summary.Total > 0 {
		lastPage = (summary.Total + f.PerPage - 1) / f.PerPage
	}
	meta := PaginationMeta{
		CurrentPage: f.Page,
		LastPage:    lastPage,
		PerPage:     f.PerPage,
		Total:       summary.Total,
	}

	items := make([]APIEquipment, 0)
	offset := (f.Page - 1) * f.PerPage
	if offset < summary.Total {
		queryArgs := append(append([]any{}, args...), f.PerPage, offset)
		rows, err := s.db.Query(
			`SELECT e.id, e.code, e.name, COALESCE(c.name, ''), e.category_id, e.status
			 FROM equipment e LEFT JOIN categories c ON c.id = e.category_id`+whereSQL+`
			 ORDER BY e.code ASC, e.id ASC LIMIT ? OFFSET ?`,
			queryArgs...,
		)
		if err != nil {
			return nil, PaginationMeta{}, Summary{}, err
		}
		defer rows.Close()

		for rows.Next() {
			var item APIEquipment
			if err := rows.Scan(&item.ID, &item.Code, &item.Name, &item.Category, &item.CategoryID, &item.Status); err != nil {
				return nil, PaginationMeta{}, Summary{}, err
			}
			items = append(items, item)
		}
		if err := rows.Err(); err != nil {
			return nil, PaginationMeta{}, Summary{}, err
		}

		if len(items) > 0 {
			from := offset + 1
			to := offset + len(items)
			meta.From = &from
			meta.To = &to
		}
	}

	return items, meta, summary, nil
}

// ---- Sessions ----

func (s *Store) createSession(sess *Session) error {
	now := nowString()
	_, err := s.db.Exec(
		`INSERT INTO sessions (id, user_id, csrf_token, flash_success, intended_url, created_at, expires_at)
		 VALUES (?, ?, ?, ?, ?, ?, ?)`,
		sess.ID, sess.UserID, sess.CSRFToken, sess.FlashSuccess, sess.IntendedURL, now, sess.ExpiresAt,
	)
	return err
}

// sessionWithUser mengambil sesi yang belum kedaluwarsa beserta penggunanya
// (bila sesi tersebut milik pengguna yang sudah login).
func (s *Store) sessionWithUser(id string) (*Session, *User, error) {
	row := s.db.QueryRow(
		`SELECT s.id, s.user_id, s.csrf_token, s.flash_success, s.intended_url, s.expires_at,
		        u.id, u.name, u.email, u.role, u.password
		 FROM sessions s LEFT JOIN users u ON u.id = s.user_id
		 WHERE s.id = ? AND s.expires_at > ?`, id, nowString(),
	)

	var (
		sess      Session
		userID    sql.NullInt64
		uid       sql.NullInt64
		uname     sql.NullString
		uemail    sql.NullString
		urole     sql.NullString
		upassword sql.NullString
	)
	err := row.Scan(
		&sess.ID, &userID, &sess.CSRFToken, &sess.FlashSuccess, &sess.IntendedURL, &sess.ExpiresAt,
		&uid, &uname, &uemail, &urole, &upassword,
	)
	if err == sql.ErrNoRows {
		return nil, nil, nil
	}
	if err != nil {
		return nil, nil, err
	}
	sess.UserID = userID

	var user *User
	if uid.Valid {
		user = &User{ID: uid.Int64, Name: uname.String, Email: uemail.String, Role: urole.String, Password: upassword.String}
	}
	return &sess, user, nil
}

func (s *Store) deleteSession(id string) error {
	_, err := s.db.Exec(`DELETE FROM sessions WHERE id = ?`, id)
	return err
}

func (s *Store) setFlash(id, message string) error {
	_, err := s.db.Exec(`UPDATE sessions SET flash_success = ? WHERE id = ?`, message, id)
	return err
}

// takeFlash membaca pesan flash lalu menghapusnya agar hanya tampil sekali.
func (s *Store) takeFlash(id string) string {
	var msg sql.NullString
	if err := s.db.QueryRow(`SELECT flash_success FROM sessions WHERE id = ?`, id).Scan(&msg); err != nil {
		return ""
	}
	if msg.Valid && msg.String != "" {
		_, _ = s.db.Exec(`UPDATE sessions SET flash_success = NULL WHERE id = ?`, id)
		return msg.String
	}
	return ""
}

func (s *Store) setIntended(id, url string) error {
	_, err := s.db.Exec(`UPDATE sessions SET intended_url = ? WHERE id = ?`, url, id)
	return err
}

func (s *Store) takeIntended(id string) string {
	var url sql.NullString
	if err := s.db.QueryRow(`SELECT intended_url FROM sessions WHERE id = ?`, id).Scan(&url); err != nil {
		return ""
	}
	return url.String
}
