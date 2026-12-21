// Package security berisi implementasi port keamanan, misalnya hashing
// password dengan bcrypt.
package security

import "golang.org/x/crypto/bcrypt"

// BcryptHasher mengimplementasikan usecase.PasswordHasher dengan bcrypt.
type BcryptHasher struct {
	cost int
}

// NewBcryptHasher membuat hasher bcrypt dengan cost tertentu (4-31).
func NewBcryptHasher(cost int) *BcryptHasher {
	return &BcryptHasher{cost: cost}
}

// Hash menghasilkan hash bcrypt dari password.
func (h *BcryptHasher) Hash(password string) (string, error) {
	b, err := bcrypt.GenerateFromPassword([]byte(password), h.cost)
	if err != nil {
		return "", err
	}
	return string(b), nil
}

// Compare melaporkan apakah password cocok dengan hash.
func (h *BcryptHasher) Compare(hash, password string) bool {
	return bcrypt.CompareHashAndPassword([]byte(hash), []byte(password)) == nil
}
