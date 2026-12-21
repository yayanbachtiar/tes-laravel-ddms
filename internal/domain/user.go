// Package domain berisi entitas inti, aturan bisnis murni, error domain, dan
// kontrak (interface) repository. Paket ini tidak bergantung pada framework,
// database, maupun lapisan luar lainnya.
package domain

// Peran pengguna.
const (
	RoleAdmin  = "admin"
	RoleViewer = "viewer"
)

// User adalah pengguna aplikasi dengan salah satu peran: admin atau viewer.
type User struct {
	ID           int64
	Name         string
	Email        string
	Role         string
	PasswordHash string
}

// IsAdmin melaporkan apakah pengguna memiliki peran admin.
func (u *User) IsAdmin() bool { return u != nil && u.Role == RoleAdmin }

// IsViewer melaporkan apakah pengguna memiliki peran viewer.
func (u *User) IsViewer() bool { return u != nil && u.Role == RoleViewer }
