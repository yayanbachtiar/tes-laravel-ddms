package httpdelivery

import (
	"net/http"
	"sync"

	"katalog-peralatan/internal/domain"
)

type ctxKey int

const (
	ctxKeySession ctxKey = iota
	ctxKeyUser
	ctxKeyRequestState
)

// requestState menyimpan informasi yang diisi middleware sesi dan dibaca
// middleware log akses setelah handler selesai.
type requestState struct {
	mu       sync.Mutex
	userID   int64
	userRole string
}

func (s *requestState) setUser(u *domain.User) {
	if u == nil {
		return
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	s.userID = u.ID
	s.userRole = u.Role
}

func (s *requestState) actor() (int64, string) {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.userID, s.userRole
}

func sessionFrom(r *http.Request) *domain.Session {
	s, _ := r.Context().Value(ctxKeySession).(*domain.Session)
	return s
}

func userFrom(r *http.Request) *domain.User {
	u, _ := r.Context().Value(ctxKeyUser).(*domain.User)
	return u
}

func requestStateFrom(r *http.Request) *requestState {
	s, _ := r.Context().Value(ctxKeyRequestState).(*requestState)
	return s
}
