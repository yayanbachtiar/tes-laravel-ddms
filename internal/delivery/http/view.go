package httpdelivery

import (
	"html/template"
	"net/http"
	"strings"
	"unicode/utf8"

	"katalog-peralatan/internal/domain"
)

// PageData adalah data yang dikirim ke template HTML.
type PageData struct {
	Title        string
	User         *domain.User
	UserInitial  string
	IsAdmin      bool
	NavEquipment bool
	CSRF         string
	FlashSuccess string
	Errors       map[string]string

	// Halaman login
	OldEmail string

	// Halaman daftar peralatan
	Categories []domain.Category
	ConfigJSON template.JS

	// Form tambah/ubah peralatan
	Equipment     domain.Equipment
	CodeValue     string
	NameValue     string
	CategoryValue string
	StatusValue   string
	FormAction    string
	SubmitLabel   string
	IsEdit        bool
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

func initial(name string) string {
	name = strings.TrimSpace(name)
	if name == "" {
		return "?"
	}
	_, size := utf8.DecodeRuneInString(name)
	return strings.ToUpper(name[:size])
}

func (s *Server) baseData(r *http.Request, title string) PageData {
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
		if flash, err := s.sessions.TakeFlash(r.Context(), sess.ID); err == nil {
			data.FlashSuccess = flash
		}
	}
	if user != nil {
		data.UserInitial = initial(user.Name)
	}
	return data
}
