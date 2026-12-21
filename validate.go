package main

import (
	"net/http"
	"regexp"
	"strconv"
	"strings"
	"unicode/utf8"
)

var emailPattern = regexp.MustCompile(`^[^\s@]+@[^\s@]+\.[^\s@]+$`)

func isValidEmail(value string) bool {
	return emailPattern.MatchString(value)
}

// equipmentForm adalah isian mentah form peralatan (sudah di-trim).
type equipmentForm struct {
	Code       string
	Name       string
	CategoryID string
	Status     string
}

func readEquipmentForm(r *http.Request) equipmentForm {
	return equipmentForm{
		Code:       strings.TrimSpace(r.PostFormValue("code")),
		Name:       strings.TrimSpace(r.PostFormValue("name")),
		CategoryID: strings.TrimSpace(r.PostFormValue("category_id")),
		Status:     strings.TrimSpace(r.PostFormValue("status")),
	}
}

// validateEquipment menerapkan aturan validasi backend yang sama dengan
// EquipmentRequest Laravel. excludeID adalah id data yang sedang diubah agar
// kode milik data itu sendiri tidak dianggap duplikat.
func (a *App) validateEquipment(form equipmentForm, excludeID int64) (EquipmentInput, map[string]string) {
	errs := make(map[string]string)
	input := EquipmentInput{
		Code:   form.Code,
		Name:   form.Name,
		Status: form.Status,
	}

	if form.Code == "" {
		errs["code"] = "Kode peralatan wajib diisi."
	} else if utf8.RuneCountInString(form.Code) > 50 {
		errs["code"] = "Kode peralatan maksimal 50 karakter."
	} else if exists, err := a.store.equipmentCodeExists(form.Code, excludeID); err != nil {
		errs["code"] = "Kode peralatan gagal diperiksa, coba lagi."
	} else if exists {
		errs["code"] = "Kode peralatan sudah digunakan, gunakan kode lain."
	}

	if form.Name == "" {
		errs["name"] = "Nama peralatan wajib diisi."
	} else if utf8.RuneCountInString(form.Name) > 255 {
		errs["name"] = "Nama peralatan maksimal 255 karakter."
	}

	if form.CategoryID == "" {
		errs["category_id"] = "Kategori wajib dipilih."
	} else if id, err := strconv.ParseInt(form.CategoryID, 10, 64); err != nil || id < 1 {
		errs["category_id"] = "Kategori yang dipilih tidak valid."
	} else if exists, err := a.store.categoryExists(id); err != nil || !exists {
		errs["category_id"] = "Kategori yang dipilih tidak valid."
	} else {
		input.CategoryID = id
	}

	if form.Status == "" {
		errs["status"] = "Status wajib dipilih."
	} else if form.Status != StatusAktif && form.Status != StatusNonaktif {
		errs["status"] = "Status harus aktif atau nonaktif."
	}

	return input, errs
}
