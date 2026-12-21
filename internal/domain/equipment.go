package domain

// Status peralatan.
const (
	StatusAktif    = "aktif"
	StatusNonaktif = "nonaktif"
)

// Equipment adalah satu baris data peralatan.
type Equipment struct {
	ID           int64
	Code         string
	Name         string
	CategoryID   int64
	CategoryName string
	Status       string
}

// IsActive melaporkan apakah peralatan berstatus aktif.
func (e Equipment) IsActive() bool { return e.Status == StatusAktif }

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

// EquipmentPage adalah hasil query daftar peralatan: item halaman saat ini,
// metadata pagination, dan ringkasan seluruh hasil filter.
type EquipmentPage struct {
	Items   []APIEquipment
	Meta    PaginationMeta
	Summary Summary
}
