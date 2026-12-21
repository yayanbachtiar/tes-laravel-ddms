package domain

// Session adalah sesi login yang disimpan di tabel sessions. Field nullable
// memakai pointer agar domain tidak bergantung pada tipe database/sql.
type Session struct {
	ID           string
	UserID       *int64
	CSRFToken    string
	FlashSuccess *string
	IntendedURL  *string
	ExpiresAt    string
}
