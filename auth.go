package main

import (
	"context"
	"crypto/rand"
	"crypto/subtle"
	"encoding/hex"
	"net/http"
	"strings"
	"time"

	"golang.org/x/crypto/bcrypt"
)

type ctxKey int

const (
	ctxKeySession ctxKey = iota
	ctxKeyUser
)

func newToken() string {
	buf := make([]byte, 32)
	if _, err := rand.Read(buf); err != nil {
		panic(err)
	}
	return hex.EncodeToString(buf)
}

func hashPassword(password string, cost int) (string, error) {
	b, err := bcrypt.GenerateFromPassword([]byte(password), cost)
	if err != nil {
		return "", err
	}
	return string(b), nil
}

func checkPassword(hash, password string) bool {
	return bcrypt.CompareHashAndPassword([]byte(hash), []byte(password)) == nil
}

func sessionFrom(r *http.Request) *Session {
	s, _ := r.Context().Value(ctxKeySession).(*Session)
	return s
}

func userFrom(r *http.Request) *User {
	u, _ := r.Context().Value(ctxKeyUser).(*User)
	return u
}

func (a *App) expiryString(remember bool) string {
	lifetime := a.cfg.SessionLifetime
	if remember {
		lifetime = a.cfg.RememberLifetime
	}
	return time.Now().UTC().Add(lifetime).Format("2006-01-02 15:04:05")
}

func (a *App) setSessionCookie(w http.ResponseWriter, r *http.Request, value string, maxAge int) {
	cookie := &http.Cookie{
		Name:     a.cfg.CookieName,
		Value:    value,
		Path:     "/",
		HttpOnly: true,
		SameSite: http.SameSiteLaxMode,
		MaxAge:   maxAge,
	}
	if maxAge < 0 {
		cookie.MaxAge = -1
	}
	if r.TLS != nil {
		cookie.Secure = true
	}
	http.SetCookie(w, cookie)
}

func (a *App) newGuestSession() *Session {
	return &Session{
		ID:        newToken(),
		CSRFToken: newToken(),
		ExpiresAt: a.expiryString(false),
	}
}

// withSession memuat sesi dari cookie (atau membuat sesi tamu untuk halaman
// web) lalu menaruh sesi dan pengguna ke context request.
func (a *App) withSession(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		var (
			sess *Session
			user *User
		)
		if c, err := r.Cookie(a.cfg.CookieName); err == nil && c.Value != "" {
			sess, user, _ = a.store.sessionWithUser(c.Value)
		}

		isAPI := strings.HasPrefix(r.URL.Path, "/api/")
		if sess == nil && !isAPI {
			sess = a.newGuestSession()
			if err := a.store.createSession(sess); err != nil {
				http.Error(w, "Internal Server Error", http.StatusInternalServerError)
				return
			}
			a.setSessionCookie(w, r, sess.ID, 0)
		}

		ctx := context.WithValue(r.Context(), ctxKeySession, sess)
		ctx = context.WithValue(ctx, ctxKeyUser, user)
		next.ServeHTTP(w, r.WithContext(ctx))
	})
}

// requireAuth mengarahkan pengguna yang belum login ke halaman login.
func (a *App) requireAuth(next http.HandlerFunc) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if userFrom(r) == nil {
			if s := sessionFrom(r); s != nil && r.Method == http.MethodGet {
				_ = a.store.setIntended(s.ID, r.URL.RequestURI())
			}
			http.Redirect(w, r, "/login", http.StatusFound)
			return
		}
		next(w, r)
	}
}

// requireAdmin menolak pengguna non-admin dengan HTTP 403. Pemeriksaan ini
// dilakukan di backend sebelum validasi apa pun dijalankan.
func (a *App) requireAdmin(next http.HandlerFunc) http.HandlerFunc {
	return a.requireAuth(func(w http.ResponseWriter, r *http.Request) {
		if !userFrom(r).IsAdmin() {
			http.Error(w, "403 Forbidden — Anda tidak memiliki akses untuk aksi ini.", http.StatusForbidden)
			return
		}
		next(w, r)
	})
}

// guestOnly mengarahkan pengguna yang sudah login menjauh dari halaman login.
func (a *App) guestOnly(next http.HandlerFunc) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if userFrom(r) != nil {
			http.Redirect(w, r, "/equipment", http.StatusFound)
			return
		}
		next(w, r)
	}
}

// verifyCSRF membandingkan token _token pada form dengan token milik sesi.
func (a *App) verifyCSRF(w http.ResponseWriter, r *http.Request) bool {
	s := sessionFrom(r)
	token := r.PostFormValue("_token")
	if s == nil || token == "" || subtle.ConstantTimeCompare([]byte(token), []byte(s.CSRFToken)) != 1 {
		http.Error(w, "419 Page Expired — CSRF token tidak cocok.", 419)
		return false
	}
	return true
}

// methodOverride memungkinkan form HTML mengirim PUT/DELETE lewat field _method.
func methodOverride(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Method == http.MethodPost {
			ct := r.Header.Get("Content-Type")
			if ct == "" || strings.HasPrefix(ct, "application/x-www-form-urlencoded") || strings.HasPrefix(ct, "multipart/form-data") {
				_ = r.ParseForm()
				switch strings.ToUpper(r.PostFormValue("_method")) {
				case "PUT", "PATCH":
					r.Method = http.MethodPut
				case "DELETE":
					r.Method = http.MethodDelete
				}
			}
		}
		next.ServeHTTP(w, r)
	})
}
