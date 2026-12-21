package persistence

import (
	"context"
	"database/sql"
	"errors"
	"fmt"

	"katalog-peralatan/internal/domain"
	"katalog-peralatan/internal/infrastructure/logging"
)

type passwordHasher interface {
	Hash(password string) (string, error)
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
	{Name: "Admin", Email: "admin@example.com", Role: domain.RoleAdmin, Password: "password"},
	{Name: "Viewer", Email: "viewer@example.com", Role: domain.RoleViewer, Password: "password"},
}

var seedEquipmentItems = []seedEquipment{
	{Code: "ELK-001", Name: "Laptop Lenovo ThinkPad", Category: "Elektronik", Status: domain.StatusAktif},
	{Code: "ELK-002", Name: "Monitor 24 inci", Category: "Elektronik", Status: domain.StatusAktif},
	{Code: "ELK-003", Name: "Printer Laser", Category: "Elektronik", Status: domain.StatusNonaktif},
	{Code: "FRN-001", Name: "Meja Kerja", Category: "Furnitur", Status: domain.StatusAktif},
	{Code: "FRN-002", Name: "Kursi Ergonomis", Category: "Furnitur", Status: domain.StatusAktif},
	{Code: "ATK-001", Name: "Paket Alat Tulis", Category: "Alat Tulis", Status: domain.StatusAktif},
	{Code: "DPK-001", Name: "Dispenser Air", Category: "Peralatan Dapur Kantor", Status: domain.StatusAktif},
	{Code: "DPK-002", Name: "Mesin Kopi", Category: "Peralatan Dapur Kantor", Status: domain.StatusNonaktif},
}

// Seeder mengisi data awal: 4 kategori, 2 akun uji, dan 8 peralatan contoh.
type Seeder struct {
	db     *DB
	hasher passwordHasher
	log    *logging.Logger
}

// NewSeeder membuat seeder yang menggunakan hasher untuk password akun uji.
func NewSeeder(db *DB, hasher passwordHasher, log *logging.Logger) *Seeder {
	return &Seeder{db: db, hasher: hasher, log: log}
}

// Seed menjalankan seeder secara idempoten (update-or-create) sehingga aman
// dijalankan berulang kali.
func (s *Seeder) Seed(ctx context.Context) error {
	tx, err := s.db.db.BeginTx(ctx, nil)
	if err != nil {
		return err
	}
	defer func() { _ = tx.Rollback() }()

	now := nowString()

	categoryIDs := map[string]int64{}
	for _, name := range seedCategories {
		var id int64
		err := tx.QueryRowContext(ctx, `SELECT id FROM categories WHERE name = ?`, name).Scan(&id)
		if errors.Is(err, sql.ErrNoRows) {
			res, err := tx.ExecContext(ctx,
				`INSERT INTO categories (name, created_at, updated_at) VALUES (?, ?, ?)`, name, now, now)
			if err != nil {
				return fmt.Errorf("seed kategori %s: %w", name, err)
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
		hash, err := s.hasher.Hash(u.Password)
		if err != nil {
			return fmt.Errorf("hash password seed: %w", err)
		}
		var id int64
		err = tx.QueryRowContext(ctx, `SELECT id FROM users WHERE lower(email) = lower(?)`, u.Email).Scan(&id)
		if errors.Is(err, sql.ErrNoRows) {
			if _, err := tx.ExecContext(ctx,
				`INSERT INTO users (name, email, role, password, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?)`,
				u.Name, u.Email, u.Role, hash, now, now,
			); err != nil {
				return fmt.Errorf("seed user %s: %w", u.Email, err)
			}
		} else if err != nil {
			return err
		} else {
			if _, err := tx.ExecContext(ctx,
				`UPDATE users SET name = ?, role = ?, password = ?, updated_at = ? WHERE id = ?`,
				u.Name, u.Role, hash, now, id,
			); err != nil {
				return fmt.Errorf("seed user %s: %w", u.Email, err)
			}
		}
	}

	for _, item := range seedEquipmentItems {
		catID, ok := categoryIDs[item.Category]
		if !ok {
			return fmt.Errorf("kategori seed tidak ditemukan: %s", item.Category)
		}
		var id int64
		err := tx.QueryRowContext(ctx, `SELECT id FROM equipment WHERE code = ?`, item.Code).Scan(&id)
		if errors.Is(err, sql.ErrNoRows) {
			if _, err := tx.ExecContext(ctx,
				`INSERT INTO equipment (code, name, category_id, status, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?)`,
				item.Code, item.Name, catID, item.Status, now, now,
			); err != nil {
				return fmt.Errorf("seed peralatan %s: %w", item.Code, err)
			}
		} else if err != nil {
			return err
		} else {
			if _, err := tx.ExecContext(ctx,
				`UPDATE equipment SET name = ?, category_id = ?, status = ?, updated_at = ? WHERE id = ?`,
				item.Name, catID, item.Status, now, id,
			); err != nil {
				return fmt.Errorf("seed peralatan %s: %w", item.Code, err)
			}
		}
	}

	if err := tx.Commit(); err != nil {
		return err
	}

	if s.log != nil {
		s.log.Info("database seeded", logging.Fields{
			"event_action":  "database.seeded",
			"event_outcome": "success",
			"categories":    len(seedCategories),
			"users":         len(seedUsers),
			"equipment":     len(seedEquipmentItems),
		})
	}
	return nil
}
