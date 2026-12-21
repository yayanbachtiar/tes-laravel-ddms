package main

import "database/sql"

const (
	RoleAdmin  = "admin"
	RoleViewer = "viewer"

	StatusAktif    = "aktif"
	StatusNonaktif = "nonaktif"
)

// User adalah pengguna aplikasi dengan salah satu peran: admin atau viewer.
type User struct {
	ID       int64
	Name     string
	Email    string
	Role     string
	Password string
}

func (u *User) IsAdmin() bool {
	return u != nil && u.Role == RoleAdmin
}

func (u *User) IsViewer() bool {
	return u != nil && u.Role == RoleViewer
}

// Category adalah kategori peralatan (Elektronik, Furnitur, dst.).
type Category struct {
	ID   int64
	Name string
}

// Equipment adalah satu baris data peralatan.
type Equipment struct {
	ID           int64
	Code         string
	Name         string
	CategoryID   int64
	CategoryName string
	Status       string
}

func (e Equipment) IsActive() bool {
	return e.Status == StatusAktif
}

// EquipmentInput adalah data peralatan yang sudah tervalidasi dan siap disimpan.
type EquipmentInput struct {
	Code       string
	Name       string
	CategoryID int64
	Status     string
}

// EquipmentFilter adalah parameter query daftar peralatan (dipakai API).
type EquipmentFilter struct {
	Search     string
	CategoryID int64
	Status     string
	Page       int
	PerPage    int
}

// APIEquipment adalah bentuk satu item peralatan pada respons JSON.
type APIEquipment struct {
	ID         int64  `json:"id"`
	Code       string `json:"code"`
	Name       string `json:"name"`
	Category   string `json:"category"`
	CategoryID int64  `json:"category_id"`
	Status     string `json:"status"`
}

// PaginationMeta mengikuti format meta pagination Laravel.
type PaginationMeta struct {
	CurrentPage int  `json:"current_page"`
	LastPage    int  `json:"last_page"`
	PerPage     int  `json:"per_page"`
	Total       int  `json:"total"`
	From        *int `json:"from"`
	To          *int `json:"to"`
}

// Summary adalah ringkasan hasil filter (sebelum pagination).
type Summary struct {
	Total    int `json:"total"`
	Aktif    int `json:"aktif"`
	Nonaktif int `json:"nonaktif"`
}

// Session adalah sesi login yang disimpan di tabel sessions.
type Session struct {
	ID           string
	UserID       sql.NullInt64
	CSRFToken    string
	FlashSuccess sql.NullString
	IntendedURL  sql.NullString
	ExpiresAt    string
}
