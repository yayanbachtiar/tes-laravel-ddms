package main

import (
	"database/sql"
	"encoding/json"
	"html/template"
	"net/http"
	"strconv"
	"strings"
)

// ---- Autentikasi ----

func (a *App) loginForm(w http.ResponseWriter, r *http.Request) {
	data := a.baseData(r, "Masuk — Katalog Peralatan Kantor")
	a.render(w, http.StatusOK, "login", data)
}

func (a *App) loginSubmit(w http.ResponseWriter, r *http.Request) {
	if !a.verifyCSRF(w, r) {
		return
	}

	email := strings.TrimSpace(r.PostFormValue("email"))
	password := r.PostFormValue("password")

	errs := map[string]string{}
	if email == "" {
		errs["email"] = "Email wajib diisi."
	} else if !isValidEmail(email) {
		errs["email"] = "Format email tidak valid."
	}
	if password == "" {
		errs["password"] = "Password wajib diisi."
	}

	if len(errs) > 0 {
		data := a.baseData(r, "Masuk — Katalog Peralatan Kantor")
		data.OldEmail = email
		data.Errors = errs
		a.render(w, http.StatusUnprocessableEntity, "login", data)
		return
	}

	user, err := a.store.userByEmail(email)
	if err != nil {
		http.Error(w, "Internal Server Error", http.StatusInternalServerError)
		return
	}
	if user == nil || !checkPassword(user.Password, password) {
		data := a.baseData(r, "Masuk — Katalog Peralatan Kantor")
		data.OldEmail = email
		data.Errors = map[string]string{"email": "Email atau password salah."}
		a.render(w, http.StatusUnprocessableEntity, "login", data)
		return
	}

	remember := r.PostFormValue("remember") != ""
	intended := ""
	if old := sessionFrom(r); old != nil {
		intended = a.store.takeIntended(old.ID)
		_ = a.store.deleteSession(old.ID)
	}

	sess := &Session{
		ID:        newToken(),
		UserID:    sql.NullInt64{Int64: user.ID, Valid: true},
		CSRFToken: newToken(),
		ExpiresAt: a.expiryString(remember),
	}
	if err := a.store.createSession(sess); err != nil {
		http.Error(w, "Internal Server Error", http.StatusInternalServerError)
		return
	}

	maxAge := 0
	if remember {
		maxAge = int(a.cfg.RememberLifetime.Seconds())
	}
	a.setSessionCookie(w, r, sess.ID, maxAge)

	if intended == "" || !strings.HasPrefix(intended, "/") || strings.HasPrefix(intended, "//") {
		intended = "/equipment"
	}
	http.Redirect(w, r, intended, http.StatusFound)
}

func (a *App) logout(w http.ResponseWriter, r *http.Request) {
	if !a.verifyCSRF(w, r) {
		return
	}
	if s := sessionFrom(r); s != nil {
		_ = a.store.deleteSession(s.ID)
	}
	a.setSessionCookie(w, r, "", -1)
	http.Redirect(w, r, "/login", http.StatusFound)
}

// ---- Daftar peralatan ----

func (a *App) equipmentIndex(w http.ResponseWriter, r *http.Request) {
	categories, err := a.store.categories()
	if err != nil {
		http.Error(w, "Internal Server Error", http.StatusInternalServerError)
		return
	}

	data := a.baseData(r, "Daftar Peralatan — Katalog Peralatan Kantor")
	data.NavEquipment = true
	data.Categories = categories

	config, _ := json.Marshal(map[string]any{
		"apiUrl":            "/api/equipment",
		"isAdmin":           data.IsAdmin,
		"editUrlTemplate":   "/equipment/__ID__/edit",
		"deleteUrlTemplate": "/equipment/__ID__",
	})
	data.ConfigJSON = template.JS(config)

	a.render(w, http.StatusOK, "equipment_index", data)
}

// ---- Form tambah ----

func (a *App) equipmentCreate(w http.ResponseWriter, r *http.Request) {
	a.renderEquipmentForm(w, r, http.StatusOK, "create", nil, equipmentForm{Status: StatusAktif}, nil)
}

func (a *App) equipmentStore(w http.ResponseWriter, r *http.Request) {
	if !a.verifyCSRF(w, r) {
		return
	}

	form := readEquipmentForm(r)
	input, errs := a.validateEquipment(form, 0)
	if len(errs) > 0 {
		a.renderEquipmentForm(w, r, http.StatusUnprocessableEntity, "create", nil, form, errs)
		return
	}

	if _, err := a.store.createEquipment(input); err != nil {
		http.Error(w, "Internal Server Error", http.StatusInternalServerError)
		return
	}

	a.flash(r, "Peralatan berhasil ditambahkan.")
	http.Redirect(w, r, "/equipment", http.StatusFound)
}

// ---- Form ubah ----

func (a *App) equipmentEdit(w http.ResponseWriter, r *http.Request) {
	equipment, ok := a.findEquipment(w, r)
	if !ok {
		return
	}
	a.renderEquipmentForm(w, r, http.StatusOK, "edit", equipment, equipmentForm{
		Code:       equipment.Code,
		Name:       equipment.Name,
		CategoryID: strconv.FormatInt(equipment.CategoryID, 10),
		Status:     equipment.Status,
	}, nil)
}

func (a *App) equipmentUpdate(w http.ResponseWriter, r *http.Request) {
	if !a.verifyCSRF(w, r) {
		return
	}
	equipment, ok := a.findEquipment(w, r)
	if !ok {
		return
	}

	form := readEquipmentForm(r)
	input, errs := a.validateEquipment(form, equipment.ID)
	if len(errs) > 0 {
		a.renderEquipmentForm(w, r, http.StatusUnprocessableEntity, "edit", equipment, form, errs)
		return
	}

	if err := a.store.updateEquipment(equipment.ID, input); err != nil {
		http.Error(w, "Internal Server Error", http.StatusInternalServerError)
		return
	}

	a.flash(r, "Peralatan berhasil diperbarui.")
	http.Redirect(w, r, "/equipment", http.StatusFound)
}

// ---- Hapus ----

func (a *App) equipmentDestroy(w http.ResponseWriter, r *http.Request) {
	if !a.verifyCSRF(w, r) {
		return
	}
	equipment, ok := a.findEquipment(w, r)
	if !ok {
		return
	}

	if err := a.store.deleteEquipment(equipment.ID); err != nil {
		http.Error(w, "Internal Server Error", http.StatusInternalServerError)
		return
	}

	a.flash(r, "Peralatan berhasil dihapus.")
	http.Redirect(w, r, "/equipment", http.StatusFound)
}

func (a *App) findEquipment(w http.ResponseWriter, r *http.Request) (*Equipment, bool) {
	id, err := strconv.ParseInt(r.PathValue("id"), 10, 64)
	if err != nil || id < 1 {
		http.NotFound(w, r)
		return nil, false
	}
	equipment, err := a.store.equipmentByID(id)
	if err != nil {
		http.Error(w, "Internal Server Error", http.StatusInternalServerError)
		return nil, false
	}
	if equipment == nil {
		http.NotFound(w, r)
		return nil, false
	}
	return equipment, true
}

// renderEquipmentForm merender halaman tambah (mode "create") atau ubah
// (mode "edit") dengan nilai form dan pesan kesalahan yang sesuai.
func (a *App) renderEquipmentForm(w http.ResponseWriter, r *http.Request, status int, mode string, equipment *Equipment, form equipmentForm, errs map[string]string) {
	categories, err := a.store.categories()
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

	data := a.baseData(r, title)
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

	a.render(w, status, templateName, data)
}
