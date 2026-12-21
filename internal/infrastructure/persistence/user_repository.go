package persistence

import (
	"context"
	"database/sql"
	"errors"

	"katalog-peralatan/internal/domain"
)

// UserRepository adalah implementasi domain.UserRepository berbasis SQL.
type UserRepository struct {
	db *DB
}

// NewUserRepository membuat repository pengguna.
func NewUserRepository(db *DB) *UserRepository { return &UserRepository{db: db} }

// FindByEmail mencari pengguna berdasarkan email (tidak peka huruf besar/kecil).
func (r *UserRepository) FindByEmail(ctx context.Context, email string) (*domain.User, error) {
	u := &domain.User{}
	err := r.db.db.QueryRowContext(ctx,
		`SELECT id, name, email, role, password FROM users WHERE lower(email) = lower(?) LIMIT 1`, email,
	).Scan(&u.ID, &u.Name, &u.Email, &u.Role, &u.PasswordHash)
	if errors.Is(err, sql.ErrNoRows) {
		return nil, nil
	}
	if err != nil {
		return nil, err
	}
	return u, nil
}

// Count menghitung jumlah pengguna terdaftar.
func (r *UserRepository) Count(ctx context.Context) (int, error) {
	var n int
	err := r.db.db.QueryRowContext(ctx, `SELECT COUNT(*) FROM users`).Scan(&n)
	return n, err
}
