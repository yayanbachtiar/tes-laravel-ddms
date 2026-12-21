// Package usecase berisi logika bisnis aplikasi. Paket ini hanya bergantung
// pada domain dan kontrak port (interface) yang didefinisikan di sini.
package usecase

// PasswordHasher adalah port untuk hashing dan verifikasi password.
type PasswordHasher interface {
	Hash(password string) (string, error)
	Compare(hash, password string) bool
}
