package main

import (
	"net/http"
	"strconv"
	"strings"
	"unicode/utf8"
)

// apiEquipmentIndex menangani GET /api/equipment.
//
// Autentikasi memakai sesi login web yang sama. Request tanpa login ditolak
// HTTP 401 dengan body {"message":"Unauthenticated."}.
//
// Query string opsional:
//   - search      : cari pada kode atau nama (maks 100 karakter)
//   - category_id : filter kategori (harus id kategori yang ada)
//   - status      : aktif | nonaktif
//   - page        : halaman (default 1)
//   - per_page    : jumlah per halaman (default 8, maks 50)
func (a *App) apiEquipmentIndex(w http.ResponseWriter, r *http.Request) {
	if userFrom(r) == nil {
		writeJSON(w, http.StatusUnauthorized, map[string]string{"message": "Unauthenticated."})
		return
	}

	query := r.URL.Query()
	errs := map[string][]string{}

	search := strings.TrimSpace(query.Get("search"))
	if utf8.RuneCountInString(search) > 100 {
		errs["search"] = append(errs["search"], "Pencarian maksimal 100 karakter.")
	}

	var categoryID int64
	if raw := strings.TrimSpace(query.Get("category_id")); raw != "" {
		id, err := strconv.ParseInt(raw, 10, 64)
		exists := false
		if err == nil && id > 0 {
			exists, _ = a.store.categoryExists(id)
		}
		if !exists {
			errs["category_id"] = append(errs["category_id"], "Kategori yang dipilih tidak valid.")
		} else {
			categoryID = id
		}
	}

	status := strings.TrimSpace(query.Get("status"))
	if status != "" && status != StatusAktif && status != StatusNonaktif {
		errs["status"] = append(errs["status"], "Status harus aktif atau nonaktif.")
	}

	page := 1
	if raw := strings.TrimSpace(query.Get("page")); raw != "" {
		n, err := strconv.Atoi(raw)
		if err != nil || n < 1 {
			errs["page"] = append(errs["page"], "Halaman minimal 1.")
		} else {
			page = n
		}
	}

	perPage := 8
	if raw := strings.TrimSpace(query.Get("per_page")); raw != "" {
		n, err := strconv.Atoi(raw)
		if err != nil || n < 1 || n > 50 {
			errs["per_page"] = append(errs["per_page"], "Jumlah per halaman antara 1 sampai 50.")
		} else {
			perPage = n
		}
	}

	if len(errs) > 0 {
		writeJSON(w, http.StatusUnprocessableEntity, map[string]any{
			"message": "Data yang diberikan tidak valid.",
			"errors":  errs,
		})
		return
	}

	items, meta, summary, err := a.store.listEquipment(EquipmentFilter{
		Search:     search,
		CategoryID: categoryID,
		Status:     status,
		Page:       page,
		PerPage:    perPage,
	})
	if err != nil {
		writeJSON(w, http.StatusInternalServerError, map[string]string{"message": "Terjadi kesalahan pada server."})
		return
	}

	writeJSON(w, http.StatusOK, map[string]any{
		"data":    items,
		"meta":    meta,
		"summary": summary,
	})
}
