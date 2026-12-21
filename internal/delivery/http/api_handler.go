package httpdelivery

import (
	"errors"
	"net/http"

	"katalog-peralatan/internal/domain"
	"katalog-peralatan/internal/infrastructure/logging"
	"katalog-peralatan/internal/usecase"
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
func (s *Server) apiEquipmentIndex(w http.ResponseWriter, r *http.Request) {
	if userFrom(r) == nil {
		logging.FromContext(r.Context()).With(logging.Fields{"logger": "security"}).Warn("unauthenticated api request", logging.Fields{
			"event_action":        "security.unauthenticated",
			"event_outcome":       "denied",
			"reason":              "unauthenticated",
			"http_request_method": r.Method,
			"http_request_path":   r.URL.Path,
		})
		writeJSON(w, http.StatusUnauthorized, map[string]string{"message": "Unauthenticated."})
		return
	}

	query := r.URL.Query()
	page, err := s.equipment.Search(r.Context(), usecase.EquipmentQuery{
		Search:     query.Get("search"),
		CategoryID: query.Get("category_id"),
		Status:     query.Get("status"),
		Page:       query.Get("page"),
		PerPage:    query.Get("per_page"),
	})
	if err != nil {
		var fieldErrs domain.FieldErrors
		if errors.As(err, &fieldErrs) {
			errs := make(map[string][]string, len(fieldErrs))
			for field, message := range fieldErrs {
				errs[field] = []string{message}
			}
			writeJSON(w, http.StatusUnprocessableEntity, map[string]any{
				"message": "Data yang diberikan tidak valid.",
				"errors":  errs,
			})
			return
		}
		writeJSON(w, http.StatusInternalServerError, map[string]string{"message": "Terjadi kesalahan pada server."})
		return
	}

	writeJSON(w, http.StatusOK, map[string]any{
		"data":    page.Items,
		"meta":    page.Meta,
		"summary": page.Summary,
	})
}
