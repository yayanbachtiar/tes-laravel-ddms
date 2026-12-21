package httpdelivery

import (
	"encoding/json"
	"errors"
	"html/template"
	"net/http"
	"strconv"
	"strings"

	"katalog-peralatan/internal/domain"
	"katalog-peralatan/internal/usecase"
)

// ---- Daftar peralatan ----

func (s *Server) equipmentIndex(w http.ResponseWriter, r *http.Request) {
	categories, err := s.equipment.ListCategories(r.Context())
	if err != nil {
		http.Error(w, "Internal Server Error", http.StatusInternalServerError)
		return
	}

	data := s.baseData(r, "Daftar Peralatan — Katalog Peralatan Kantor")
	data.NavEquipment = true
	data.Categories = categories

	config, _ := json.Marshal(map[string]any{
		"apiUrl":            "/api/equipment",
		"isAdmin":           data.IsAdmin,
		"editUrlTemplate":   "/equipment/__ID__/edit",
		"deleteUrlTemplate": "/equipment/__ID__",
	})
	data.ConfigJSON = template.JS(config)

	s.render(w, r, http.StatusOK, "equipment_index", data)
}

// ---- Form tambah ----

func (s *Server) equipmentCreate(w http.ResponseWriter, r *http.Request) {
	s.renderEquipmentForm(w, r, http.StatusOK, "create", nil, usecase.EquipmentForm{Status: domain.StatusAktif}, nil)
}

func (s *Server) equipmentStore(w http.ResponseWriter, r *http.Request) {
	if !s.verifyCSRF(w, r) {
		return
	}

	form := readEquipmentForm(r)
	if _, err := s.equipment.Create(r.Context(), form); err != nil {
		var fieldErrs domain.FieldErrors
		if errors.As(err, &fieldErrs) {
			s.renderEquipmentForm(w, r, http.StatusUnprocessableEntity, "create", nil, form, fieldErrs)
			return
		}
		http.Error(w, "Internal Server Error", http.StatusInternalServerError)
		return
	}

	s.flash(r, "Peralatan berhasil ditambahkan.")
	http.Redirect(w, r, "/equipment", http.StatusFound)
}

// ---- Form ubah ----

func (s *Server) equipmentEdit(w http.ResponseWriter, r *http.Request) {
	equipment, ok := s.findEquipment(w, r)
	if !ok {
		return
	}
	s.renderEquipmentForm(w, r, http.StatusOK, "edit", equipment, usecase.EquipmentForm{
		Code:       equipment.Code,
		Name:       equipment.Name,
		CategoryID: strconv.FormatInt(equipment.CategoryID, 10),
		Status:     equipment.Status,
	}, nil)
}

func (s *Server) equipmentUpdate(w http.ResponseWriter, r *http.Request) {
	if !s.verifyCSRF(w, r) {
		return
	}
	equipment, ok := s.findEquipment(w, r)
	if !ok {
		return
	}

	form := readEquipmentForm(r)
	if _, err := s.equipment.Update(r.Context(), equipment.ID, form); err != nil {
		var fieldErrs domain.FieldErrors
		if errors.As(err, &fieldErrs) {
			s.renderEquipmentForm(w, r, http.StatusUnprocessableEntity, "edit", equipment, form, fieldErrs)
			return
		}
		if errors.Is(err, domain.ErrNotFound) {
			http.NotFound(w, r)
			return
		}
		http.Error(w, "Internal Server Error", http.StatusInternalServerError)
		return
	}

	s.flash(r, "Peralatan berhasil diperbarui.")
	http.Redirect(w, r, "/equipment", http.StatusFound)
}

// ---- Hapus ----

func (s *Server) equipmentDestroy(w http.ResponseWriter, r *http.Request) {
	if !s.verifyCSRF(w, r) {
		return
	}
	id, ok := parseID(r.PathValue("id"))
	if !ok {
		http.NotFound(w, r)
		return
	}

	if err := s.equipment.Delete(r.Context(), id); err != nil {
		if errors.Is(err, domain.ErrNotFound) {
			http.NotFound(w, r)
			return
		}
		http.Error(w, "Internal Server Error", http.StatusInternalServerError)
		return
	}

	s.flash(r, "Peralatan berhasil dihapus.")
	http.Redirect(w, r, "/equipment", http.StatusFound)
}

// ---- Helper ----

func (s *Server) findEquipment(w http.ResponseWriter, r *http.Request) (*domain.Equipment, bool) {
	id, ok := parseID(r.PathValue("id"))
	if !ok {
		http.NotFound(w, r)
		return nil, false
	}
	equipment, err := s.equipment.Get(r.Context(), id)
	if err != nil {
		if errors.Is(err, domain.ErrNotFound) {
			http.NotFound(w, r)
			return nil, false
		}
		http.Error(w, "Internal Server Error", http.StatusInternalServerError)
		return nil, false
	}
	return equipment, true
}

func parseID(raw string) (int64, bool) {
	id, err := strconv.ParseInt(raw, 10, 64)
	if err != nil || id < 1 {
		return 0, false
	}
	return id, true
}

func readEquipmentForm(r *http.Request) usecase.EquipmentForm {
	return usecase.EquipmentForm{
		Code:       strings.TrimSpace(r.PostFormValue("code")),
		Name:       strings.TrimSpace(r.PostFormValue("name")),
		CategoryID: strings.TrimSpace(r.PostFormValue("category_id")),
		Status:     strings.TrimSpace(r.PostFormValue("status")),
	}
}

func (s *Server) flash(r *http.Request, message string) {
	if sess := sessionFrom(r); sess != nil {
		_ = s.sessions.SetFlash(r.Context(), sess.ID, message)
	}
}

// renderEquipmentForm merender halaman tambah (mode "create") atau ubah
// (mode "edit") dengan nilai form dan pesan kesalahan yang sesuai.
func (s *Server) renderEquipmentForm(w http.ResponseWriter, r *http.Request, status int, mode string, equipment *domain.Equipment, form usecase.EquipmentForm, errs map[string]string) {
	categories, err := s.equipment.ListCategories(r.Context())
	if err != nil {
		http.Error(w, "Internal Server Error", http.StatusInternalServerError)
		return
	}

	title := "Tambah Peralatan — Katalog Peralatan Kantor"
	templateName := "equipment_create"
	formAction := "/equipment"
	submitLabel := "Simpan Peralatan"
	isEdit := false

	if mode == "edit" && equipment != nil {
		title = "Ubah Peralatan — Katalog Peralatan Kantor"
		templateName = "equipment_edit"
		formAction = "/equipment/" + strconv.FormatInt(equipment.ID, 10)
		submitLabel = "Simpan Perubahan"
		isEdit = true
	}

	data := s.baseData(r, title)
	data.NavEquipment = true
	data.Categories = categories
	data.Errors = errs
	if data.Errors == nil {
		data.Errors = map[string]string{}
	}
	data.CodeValue = form.Code
	data.NameValue = form.Name
	data.CategoryValue = form.CategoryID
	data.StatusValue = form.Status
	data.FormAction = formAction
	data.SubmitLabel = submitLabel
	data.IsEdit = isEdit
	if equipment != nil {
		data.Equipment = *equipment
	}

	s.render(w, r, status, templateName, data)
}
