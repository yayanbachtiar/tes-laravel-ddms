package usecase

import (
	"context"
	"strings"

	"katalog-peralatan/internal/domain"
	"katalog-peralatan/internal/infrastructure/logging"
)

// AuthService menangani login dan logout pengguna.
type AuthService struct {
	users    domain.UserRepository
	sessions *SessionService
	hasher   PasswordHasher
}

// NewAuthService membuat layanan autentikasi.
func NewAuthService(users domain.UserRepository, sessions *SessionService, hasher PasswordHasher) *AuthService {
	return &AuthService{users: users, sessions: sessions, hasher: hasher}
}

// LoginInput adalah data mentah form login.
type LoginInput struct {
	Email        string
	Password     string
	Remember     bool
	OldSessionID string
}

// LoginResult adalah hasil login yang berhasil.
type LoginResult struct {
	Session     *domain.Session
	User        *domain.User
	IntendedURL string
	Remember    bool
}

// Login memvalidasi kredensial, membuat sesi baru, dan mengembalikan sesi
// beserta pengguna. Kegagalan validasi/kredensial dikembalikan sebagai
// domain.FieldErrors; kegagalan tak terduga dikembalikan apa adanya.
func (a *AuthService) Login(ctx context.Context, in LoginInput) (*LoginResult, error) {
	log := logging.FromContext(ctx).With(logging.Fields{"logger": "auth"})

	email := strings.TrimSpace(in.Email)
	errs := domain.FieldErrors{}
	if email == "" {
		errs["email"] = "Email wajib diisi."
	} else if !domain.IsValidEmail(email) {
		errs["email"] = "Format email tidak valid."
	}
	if in.Password == "" {
		errs["password"] = "Password wajib diisi."
	}
	if len(errs) > 0 {
		log.Warn("login failed", loginFailureFields(email, "validation_failed", errs))
		return nil, errs
	}

	user, err := a.users.FindByEmail(ctx, email)
	if err != nil {
		log.Error("failed to find user during login", logging.Fields{
			"event_action":  "auth.login",
			"event_outcome": "failure",
			"error_type":    "db_error",
			"error_message": err.Error(),
			"email":         email,
		})
		return nil, err
	}
	if user == nil || !a.hasher.Compare(user.PasswordHash, in.Password) {
		log.Warn("login failed", loginFailureFields(email, "invalid_credentials", nil))
		return nil, domain.FieldErrors{"email": "Email atau password salah."}
	}

	intended := ""
	if in.OldSessionID != "" {
		intended, _ = a.sessions.TakeIntended(ctx, in.OldSessionID)
		_ = a.sessions.Delete(ctx, in.OldSessionID)
	}

	session, err := a.sessions.CreateForUser(ctx, user.ID, in.Remember)
	if err != nil {
		log.Error("failed to create login session", logging.Fields{
			"event_action":  "auth.login",
			"event_outcome": "failure",
			"error_type":    "db_error",
			"error_message": err.Error(),
			"user_id":       user.ID,
		})
		return nil, err
	}

	log.Info("login succeeded", logging.Fields{
		"event_action":  "auth.login",
		"event_outcome": "success",
		"user_id":       user.ID,
		"user_role":     user.Role,
		"email":         user.Email,
		"remember":      in.Remember,
	})

	return &LoginResult{
		Session:     session,
		User:        user,
		IntendedURL: intended,
		Remember:    in.Remember,
	}, nil
}

// Logout menghapus sesi pengguna yang sedang login.
func (a *AuthService) Logout(ctx context.Context, sessionID string, user *domain.User) error {
	log := logging.FromContext(ctx).With(logging.Fields{"logger": "auth"})
	if err := a.sessions.Delete(ctx, sessionID); err != nil {
		log.Error("failed to delete session on logout", logging.Fields{
			"event_action":  "auth.logout",
			"event_outcome": "failure",
			"error_type":    "db_error",
			"error_message": err.Error(),
		})
		return err
	}

	fields := logging.Fields{
		"event_action":  "auth.logout",
		"event_outcome": "success",
	}
	if user != nil {
		fields["user_id"] = user.ID
		fields["user_role"] = user.Role
	}
	log.Info("logout succeeded", fields)
	return nil
}

func loginFailureFields(email, reason string, errs domain.FieldErrors) logging.Fields {
	fields := logging.Fields{
		"event_action":  "auth.login",
		"event_outcome": "failure",
		"reason":        reason,
	}
	if email != "" {
		fields["email"] = email
	}
	if len(errs) > 0 {
		fields["invalid_fields"] = errs.Keys()
	}
	return fields
}
