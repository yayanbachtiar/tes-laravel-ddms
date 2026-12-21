package usecase

import (
	"context"
	"crypto/rand"
	"encoding/hex"
	"time"

	"katalog-peralatan/internal/domain"
	"katalog-peralatan/internal/infrastructure/logging"
)

// SessionService mengatur siklus hidup sesi: sesi tamu, sesi pengguna, flash
// message, dan intended URL (halaman yang dituju sebelum diarahkan ke login).
type SessionService struct {
	sessions         domain.SessionRepository
	lifetime         time.Duration
	rememberLifetime time.Duration
}

// NewSessionService membuat layanan sesi dengan masa berlaku sesi biasa dan
// masa berlaku sesi "ingat saya".
func NewSessionService(sessions domain.SessionRepository, lifetime, rememberLifetime time.Duration) *SessionService {
	return &SessionService{sessions: sessions, lifetime: lifetime, rememberLifetime: rememberLifetime}
}

func (s *SessionService) logger(ctx context.Context) *logging.Logger {
	return logging.FromContext(ctx).With(logging.Fields{"logger": "session"})
}

func newToken() string {
	buf := make([]byte, 32)
	if _, err := rand.Read(buf); err != nil {
		panic("gagal membuat token acak: " + err.Error())
	}
	return hex.EncodeToString(buf)
}

func (s *SessionService) expiryString(remember bool) string {
	lifetime := s.lifetime
	if remember {
		lifetime = s.rememberLifetime
	}
	return time.Now().UTC().Add(lifetime).Format("2006-01-02 15:04:05")
}

// RememberMaxAge mengembalikan umur cookie (detik) untuk opsi "ingat saya".
func (s *SessionService) RememberMaxAge() int {
	return int(s.rememberLifetime.Seconds())
}

// Resolve membaca sesi yang belum kedaluwarsa beserta penggunanya (bila sesi
// milik pengguna yang sudah login).
func (s *SessionService) Resolve(ctx context.Context, sessionID string) (*domain.Session, *domain.User, error) {
	sess, user, err := s.sessions.FindWithUser(ctx, sessionID)
	if err != nil {
		s.logger(ctx).Error("failed to load session", logging.Fields{
			"error_type":    "db_error",
			"error_message": err.Error(),
		})
		return nil, nil, err
	}
	return sess, user, nil
}

// CreateGuest membuat sesi baru untuk pengunjung yang belum login.
func (s *SessionService) CreateGuest(ctx context.Context) (*domain.Session, error) {
	sess := &domain.Session{
		ID:        newToken(),
		CSRFToken: newToken(),
		ExpiresAt: s.expiryString(false),
	}
	if err := s.sessions.Create(ctx, sess); err != nil {
		s.logger(ctx).Error("failed to create guest session", logging.Fields{
			"error_type":    "db_error",
			"error_message": err.Error(),
		})
		return nil, err
	}
	return sess, nil
}

// CreateForUser membuat sesi baru setelah login berhasil.
func (s *SessionService) CreateForUser(ctx context.Context, userID int64, remember bool) (*domain.Session, error) {
	uid := userID
	sess := &domain.Session{
		ID:        newToken(),
		UserID:    &uid,
		CSRFToken: newToken(),
		ExpiresAt: s.expiryString(remember),
	}
	if err := s.sessions.Create(ctx, sess); err != nil {
		s.logger(ctx).Error("failed to create login session", logging.Fields{
			"error_type":    "db_error",
			"error_message": err.Error(),
		})
		return nil, err
	}
	return sess, nil
}

// Delete menghapus sesi (dipakai saat logout dan regenerasi sesi).
func (s *SessionService) Delete(ctx context.Context, sessionID string) error {
	if err := s.sessions.Delete(ctx, sessionID); err != nil {
		s.logger(ctx).Error("failed to delete session", logging.Fields{
			"error_type":    "db_error",
			"error_message": err.Error(),
		})
		return err
	}
	return nil
}

// SetFlash menyimpan pesan sukses yang tampil sekali pada halaman berikutnya.
func (s *SessionService) SetFlash(ctx context.Context, sessionID, message string) error {
	if err := s.sessions.SetFlash(ctx, sessionID, message); err != nil {
		s.logger(ctx).Warn("failed to save flash message", logging.Fields{
			"error_type":    "db_error",
			"error_message": err.Error(),
		})
		return err
	}
	return nil
}

// TakeFlash membaca lalu menghapus pesan flash agar hanya tampil sekali.
func (s *SessionService) TakeFlash(ctx context.Context, sessionID string) (string, error) {
	message, err := s.sessions.TakeFlash(ctx, sessionID)
	if err != nil {
		s.logger(ctx).Warn("failed to read flash message", logging.Fields{
			"error_type":    "db_error",
			"error_message": err.Error(),
		})
		return "", err
	}
	return message, nil
}

// SetIntended menyimpan URL yang dituju pengguna sebelum diarahkan ke login.
func (s *SessionService) SetIntended(ctx context.Context, sessionID, url string) error {
	if err := s.sessions.SetIntended(ctx, sessionID, url); err != nil {
		s.logger(ctx).Warn("failed to save intended url", logging.Fields{
			"error_type":    "db_error",
			"error_message": err.Error(),
		})
		return err
	}
	return nil
}

// TakeIntended membaca URL yang dituju sebelumnya (string kosong bila tidak ada).
func (s *SessionService) TakeIntended(ctx context.Context, sessionID string) (string, error) {
	url, err := s.sessions.TakeIntended(ctx, sessionID)
	if err != nil {
		s.logger(ctx).Warn("failed to read intended url", logging.Fields{
			"error_type":    "db_error",
			"error_message": err.Error(),
		})
		return "", err
	}
	return url, nil
}
