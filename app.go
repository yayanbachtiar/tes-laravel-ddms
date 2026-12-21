package main

import (
	"bytes"
	"embed"
	"encoding/json"
	"html/template"
	"log"
	"net/http"
	"strings"
	"unicode/utf8"
)

//go:embed templates/*.html
var templateFS embed.FS

// App menyatukan konfigurasi, database, dan template HTML.
type App struct {
	cfg   Config
	store *Store
	tmpl  map[string]*template.Template
}

func newApp(cfg Config, store *Store) (*App, error) {
	tmpl, err := parseTemplates()
	if err != nil {
		return nil, err
	}
	return &App{cfg: cfg, store: store, tmpl: tmpl}, nil
}

func parseTemplates() (map[string]*template.Template, error) {
	base := template.New("layout").Funcs(template.FuncMap{
		"seq": func(n int) []int {
			out := make([]int, n)
			for i := range out {
				out[i] = i
			}
			return out
		},
	})
	base, err := base.ParseFS(templateFS, "templates/layout.html")
	if err != nil {
		return nil, err
	}

	pages := map[string][]string{
		"login":            {"templates/login.html"},
		"equipment_index":  {"templates/equipment_index.html"},
		"equipment_create": {"templates/equipment_create.html", "templates/equipment_form.html"},
		"equipment_edit":   {"templates/equipment_edit.html", "templates/equipment_form.html"},
	}

	result := make(map[string]*template.Template, len(pages))
	for name, files := range pages {
		clone, err := base.Clone()
		if err != nil {
			return nil, err
		}
		if _, err := clone.ParseFS(templateFS, files...); err != nil {
			return nil, err
		}
		result[name] = clone
	}
	return result, nil
}

// PageData adalah data yang dikirim ke template HTML.
type PageData struct {
	Title        string
	User         *User
	UserInitial  string
	IsAdmin      bool
	NavEquipment bool
	CSRF         string
	FlashSuccess string
	Errors       map[string]string

	// Halaman login
	OldEmail string

	// Halaman daftar peralatan
	Categories []Category
	ConfigJSON template.JS

	// Form tambah/ubah peralatan
	Equipment     Equipment
	CodeValue     string
	NameValue     string
	CategoryValue string
	StatusValue   string
	FormAction    string
	SubmitLabel   string
	IsEdit        bool
}

func (a *App) baseData(r *http.Request, title string) PageData {
	sess := sessionFrom(r)
	user := userFrom(r)

	data := PageData{
		Title:   title,
		User:    user,
		IsAdmin: user.IsAdmin(),
		Errors:  map[string]string{},
	}
	if sess != nil {
		data.CSRF = sess.CSRFToken
		data.FlashSuccess = a.store.takeFlash(sess.ID)
	}
	if user != nil {
		data.UserInitial = initial(user.Name)
	}
	return data
}

func initial(name string) string {
	name = strings.TrimSpace(name)
	if name == "" {
		return "?"
	}
	_, size := utf8.DecodeRuneInString(name)
	return strings.ToUpper(name[:size])
}

// render menulis template ke buffer lebih dulu agar kesalahan render tidak
// menghasilkan halaman setengah jadi.
func (a *App) render(w http.ResponseWriter, status int, name string, data PageData) {
	var buf bytes.Buffer
	if err := a.tmpl[name].ExecuteTemplate(&buf, "layout", data); err != nil {
		log.Printf("render %s gagal: %v", name, err)
		http.Error(w, "Internal Server Error", http.StatusInternalServerError)
		return
	}
	w.Header().Set("Content-Type", "text/html; charset=utf-8")
	w.WriteHeader(status)
	_, _ = w.Write(buf.Bytes())
}

func (a *App) flash(r *http.Request, message string) {
	if s := sessionFrom(r); s != nil {
		_ = a.store.setFlash(s.ID, message)
	}
}

func writeJSON(w http.ResponseWriter, status int, payload any) {
	w.Header().Set("Content-Type", "application/json; charset=utf-8")
	w.WriteHeader(status)
	enc := json.NewEncoder(w)
	enc.SetEscapeHTML(false)
	_ = enc.Encode(payload)
}

// handler merangkai seluruh route aplikasi.
func (a *App) handler() http.Handler {
	mux := http.NewServeMux()

	mux.HandleFunc("GET /{$}", func(w http.ResponseWriter, r *http.Request) {
		http.Redirect(w, r, "/equipment", http.StatusFound)
	})

	// Autentikasi
	mux.HandleFunc("GET /login", a.guestOnly(a.loginForm))
	mux.HandleFunc("POST /login", a.guestOnly(a.loginSubmit))
	mux.HandleFunc("POST /logout", a.requireAuth(a.logout))

	// CRUD peralatan (web)
	mux.HandleFunc("GET /equipment", a.requireAuth(a.equipmentIndex))
	mux.HandleFunc("GET /equipment/create", a.requireAdmin(a.equipmentCreate))
	mux.HandleFunc("POST /equipment", a.requireAdmin(a.equipmentStore))
	mux.HandleFunc("GET /equipment/{id}/edit", a.requireAdmin(a.equipmentEdit))
	mux.HandleFunc("PUT /equipment/{id}", a.requireAdmin(a.equipmentUpdate))
	mux.HandleFunc("DELETE /equipment/{id}", a.requireAdmin(a.equipmentDestroy))

	// REST API JSON — autentikasi sesi yang sama dengan web, tanpa login 401.
	mux.HandleFunc("GET /api/equipment", a.apiEquipmentIndex)

	return a.withSession(methodOverride(mux))
}
