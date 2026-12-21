package httpdelivery

import (
	"bytes"
	"encoding/json"
	"net/http"

	"katalog-peralatan/internal/infrastructure/logging"
)

// render menulis template ke buffer lebih dulu agar kesalahan render tidak
// menghasilkan halaman setengah jadi.
func (s *Server) render(w http.ResponseWriter, r *http.Request, status int, name string, data PageData) {
	var buf bytes.Buffer
	if err := s.tmpl[name].ExecuteTemplate(&buf, "layout", data); err != nil {
		logging.FromContext(r.Context()).With(logging.Fields{"logger": "http"}).Error("template render failed", logging.Fields{
			"event_action":  "template.render_failed",
			"event_outcome": "failure",
			"error_type":    "template_error",
			"error_message": err.Error(),
			"template":      name,
		})
		http.Error(w, "Internal Server Error", http.StatusInternalServerError)
		return
	}
	w.Header().Set("Content-Type", "text/html; charset=utf-8")
	w.WriteHeader(status)
	_, _ = w.Write(buf.Bytes())
}

func writeJSON(w http.ResponseWriter, status int, payload any) {
	w.Header().Set("Content-Type", "application/json; charset=utf-8")
	w.WriteHeader(status)
	enc := json.NewEncoder(w)
	enc.SetEscapeHTML(false)
	_ = enc.Encode(payload)
}

func (s *Server) setSessionCookie(w http.ResponseWriter, r *http.Request, value string, maxAge int) {
	cookie := &http.Cookie{
		Name:     s.cfg.CookieName,
		Value:    value,
		Path:     "/",
		HttpOnly: true,
		SameSite: http.SameSiteLaxMode,
		MaxAge:   maxAge,
	}
	if maxAge < 0 {
		cookie.MaxAge = -1
	}
	if r.TLS != nil {
		cookie.Secure = true
	}
	http.SetCookie(w, cookie)
}
