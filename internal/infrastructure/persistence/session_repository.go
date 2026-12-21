package persistence

import (
	"context"
	"database/sql"
	"errors"

	"katalog-peralatan/internal/domain"
)

// SessionRepository adalah implementasi domain.SessionRepository berbasis SQL.
type SessionRepository struct {
	db *DB
}

// NewSessionRepository membuat repository sesi.
func NewSessionRepository(db *DB) *SessionRepository { return &SessionRepository{db: db} }

// Create menyimpan sesi baru.
func (r *SessionRepository) Create(ctx context.Context, sess *domain.Session) error {
	_, err := r.db.db.ExecContext(ctx,
		`INSERT INTO sessions (id, user_id, csrf_token, flash_success, intended_url, created_at, expires_at)
		 VALUES (?, ?, ?, ?, ?, ?, ?)`,
		sess.ID, sess.UserID, sess.CSRFToken, sess.FlashSuccess, sess.IntendedURL, nowString(), sess.ExpiresAt,
	)
	return err
}

// FindWithUser mengambil sesi yang belum kedaluwarsa beserta penggunanya
// (bila sesi tersebut milik pengguna yang sudah login).
func (r *SessionRepository) FindWithUser(ctx context.Context, id string) (*domain.Session, *domain.User, error) {
	row := r.db.db.QueryRowContext(ctx,
		`SELECT s.id, s.user_id, s.csrf_token, s.flash_success, s.intended_url, s.expires_at,
		        u.id, u.name, u.email, u.role, u.password
		 FROM sessions s LEFT JOIN users u ON u.id = s.user_id
		 WHERE s.id = ? AND s.expires_at > ?`, id, nowString(),
	)

	var (
		sess      domain.Session
		userID    sql.NullInt64
		csrf      string
		flash     sql.NullString
		intended  sql.NullString
		expiresAt string
		uid       sql.NullInt64
		uname     sql.NullString
		uemail    sql.NullString
		urole     sql.NullString
		upassword sql.NullString
	)
	err := row.Scan(
		&sess.ID, &userID, &csrf, &flash, &intended, &expiresAt,
		&uid, &uname, &uemail, &urole, &upassword,
	)
	if errors.Is(err, sql.ErrNoRows) {
		return nil, nil, nil
	}
	if err != nil {
		return nil, nil, err
	}
	sess.UserID = nullIntPtr(userID)
	sess.CSRFToken = csrf
	sess.FlashSuccess = nullStringPtr(flash)
	sess.IntendedURL = nullStringPtr(intended)
	sess.ExpiresAt = expiresAt

	var user *domain.User
	if uid.Valid {
		user = &domain.User{
			ID:           uid.Int64,
			Name:         uname.String,
			Email:        uemail.String,
			Role:         urole.String,
			PasswordHash: upassword.String,
		}
	}
	return &sess, user, nil
}

// Delete menghapus sesi berdasarkan id.
func (r *SessionRepository) Delete(ctx context.Context, id string) error {
	_, err := r.db.db.ExecContext(ctx, `DELETE FROM sessions WHERE id = ?`, id)
	return err
}

// SetFlash menyimpan pesan flash pada sesi.
func (r *SessionRepository) SetFlash(ctx context.Context, id, message string) error {
	_, err := r.db.db.ExecContext(ctx, `UPDATE sessions SET flash_success = ? WHERE id = ?`, message, id)
	return err
}

// TakeFlash membaca pesan flash lalu menghapusnya agar hanya tampil sekali.
func (r *SessionRepository) TakeFlash(ctx context.Context, id string) (string, error) {
	var msg sql.NullString
	if err := r.db.db.QueryRowContext(ctx, `SELECT flash_success FROM sessions WHERE id = ?`, id).Scan(&msg); err != nil {
		if errors.Is(err, sql.ErrNoRows) {
			return "", nil
		}
		return "", err
	}
	if msg.Valid && msg.String != "" {
		if _, err := r.db.db.ExecContext(ctx, `UPDATE sessions SET flash_success = NULL WHERE id = ?`, id); err != nil {
			return "", err
		}
		return msg.String, nil
	}
	return "", nil
}

// SetIntended menyimpan URL yang dituju sebelum diarahkan ke login.
func (r *SessionRepository) SetIntended(ctx context.Context, id, url string) error {
	_, err := r.db.db.ExecContext(ctx, `UPDATE sessions SET intended_url = ? WHERE id = ?`, url, id)
	return err
}

// TakeIntended membaca URL yang dituju sebelumnya.
func (r *SessionRepository) TakeIntended(ctx context.Context, id string) (string, error) {
	var url sql.NullString
	if err := r.db.db.QueryRowContext(ctx, `SELECT intended_url FROM sessions WHERE id = ?`, id).Scan(&url); err != nil {
		if errors.Is(err, sql.ErrNoRows) {
			return "", nil
		}
		return "", err
	}
	return url.String, nil
}

func nullIntPtr(v sql.NullInt64) *int64 {
	if !v.Valid {
		return nil
	}
	n := v.Int64
	return &n
}

func nullStringPtr(v sql.NullString) *string {
	if !v.Valid {
		return nil
	}
	s := v.String
	return &s
}
