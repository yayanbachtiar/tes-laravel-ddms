// Package httpdelivery adalah lapisan delivery HTTP: routing, middleware,
// handler halaman web, handler REST API, dan rendering template HTML.
package httpdelivery

import (
	"embed"
	"html/template"
	"net/http"

	"katalog-peralatan/internal/config"
	"katalog-peralatan/internal/infrastructure/logging"
	"katalog-peralatan/internal/usecase"
)

//go:embed templates/*.html
var templateFS embed.FS

// Server menyatukan konfigurasi, usecase, template, dan logger untuk seluruh
// handler HTTP.
type Server struct {
	cfg       config.Config
	auth      *usecase.AuthService
	sessions  *usecase.SessionService
	equipment *usecase.EquipmentService
	tmpl      map[string]*template.Template
	log       *logging.Logger
}

// New membuat Server dan memuat seluruh template HTML.
func New(
	cfg config.Config,
	auth *usecase.AuthService,
	sessions *usecase.SessionService,
	equipment *usecase.EquipmentService,
	log *logging.Logger,
) (*Server, error) {
	tmpl, err := parseTemplates()
	if err != nil {
		return nil, err
	}
	if log == nil {
		log = logging.Nop()
	}
	return &Server{
		cfg:       cfg,
		auth:      auth,
		sessions:  sessions,
		equipment: equipment,
		tmpl:      tmpl,
		log:       log,
	}, nil
}

// Handler mengembalikan handler HTTP lengkap dengan seluruh middleware.
// Urutan dari luar ke dalam: recover → log akses/trace → sesi → method
// override → router.
func (s *Server) Handler() http.Handler {
	var h http.Handler = s.routes()
	h = methodOverride(h)
	h = s.withSession(h)
	h = s.withRequestLogging(h)
	h = s.withRecover(h)
	return h
}

func (s *Server) routes() *http.ServeMux {
	mux := http.NewServeMux()

	mux.HandleFunc("GET /{$}", func(w http.ResponseWriter, r *http.Request) {
		http.Redirect(w, r, "/equipment", http.StatusFound)
	})

	// Autentikasi
	mux.HandleFunc("GET /login", s.guestOnly(s.loginForm))
	mux.HandleFunc("POST /login", s.guestOnly(s.loginSubmit))
	mux.HandleFunc("POST /logout", s.requireAuth(s.logout))

	// CRUD peralatan (web)
	mux.HandleFunc("GET /equipment", s.requireAuth(s.equipmentIndex))
	mux.HandleFunc("GET /equipment/create", s.requireAdmin(s.equipmentCreate))
	mux.HandleFunc("POST /equipment", s.requireAdmin(s.equipmentStore))
	mux.HandleFunc("GET /equipment/{id}/edit", s.requireAdmin(s.equipmentEdit))
	mux.HandleFunc("PUT /equipment/{id}", s.requireAdmin(s.equipmentUpdate))
	mux.HandleFunc("DELETE /equipment/{id}", s.requireAdmin(s.equipmentDestroy))

	// REST API JSON — autentikasi sesi yang sama dengan web, tanpa login 401.
	mux.HandleFunc("GET /api/equipment", s.apiEquipmentIndex)

	return mux
}
