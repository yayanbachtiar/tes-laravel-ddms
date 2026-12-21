package domain

import (
	"errors"
	"sort"
	"strings"
)

// Error domain yang dikenali lapisan usecase dan delivery.
var (
	ErrNotFound        = errors.New("data tidak ditemukan")
	ErrForbidden       = errors.New("akses ditolak")
	ErrUnauthenticated = errors.New("belum terautentikasi")
)

// FieldErrors adalah kesalahan validasi per field dengan pesan siap tampil.
type FieldErrors map[string]string

// Error memenuhi interface error.
func (e FieldErrors) Error() string {
	keys := make([]string, 0, len(e))
	for k := range e {
		keys = append(keys, k)
	}
	sort.Strings(keys)
	parts := make([]string, 0, len(keys))
	for _, k := range keys {
		parts = append(parts, k+": "+e[k])
	}
	return "validasi gagal (" + strings.Join(parts, "; ") + ")"
}

// Keys mengembalikan nama field yang gagal, terurut abjad dan dipisahkan
// koma (dipakai sebagai field log invalid_fields).
func (e FieldErrors) Keys() string {
	keys := make([]string, 0, len(e))
	for k := range e {
		keys = append(keys, k)
	}
	sort.Strings(keys)
	return strings.Join(keys, ",")
}
