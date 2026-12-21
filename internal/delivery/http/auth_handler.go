package httpdelivery

import (
	"errors"
	"net/http"
	"strings"

	"katalog-peralatan/internal/domain"
	"katalog-peralatan/internal/usecase"
)

const loginTitle = "Masuk — Katalog Peralatan Kantor"

func (s *Server) loginForm(w http.ResponseWriter, r *http.Request) {
	data := s.baseData(r, loginTitle)
	s.render(w, r, http.StatusOK, "login", data)
}

func (s *Server) loginSubmit(w http.ResponseWriter, r *http.Request) {
	if !s.verifyCSRF(w, r) {
		return
	}

	email := strings.TrimSpace(r.PostFormValue("email"))
	oldSessionID := ""
	if sess := sessionFrom(r); sess != nil {
		oldSessionID = sess.ID
	}

	result, err := s.auth.Login(r.Context(), usecase.LoginInput{
		Email:        email,
		Password:     r.PostFormValue("password"),
		Remember:     r.PostFormValue("remember") != "",
		OldSessionID: oldSessionID,
	})
	if err != nil {
		var fieldErrs domain.FieldErrors
		if errors.As(err, &fieldErrs) {
			data := s.baseData(r, loginTitle)
			data.OldEmail = email
			data.Errors = fieldErrs
			s.render(w, r, http.StatusUnprocessableEntity, "login", data)
			return
		}
		http.Error(w, "Internal Server Error", http.StatusInternalServerError)
		return
	}

	maxAge := 0
	if result.Remember {
		maxAge = s.sessions.RememberMaxAge()
	}
	s.setSessionCookie(w, r, result.Session.ID, maxAge)

	intended := result.IntendedURL
	if intended == "" || !strings.HasPrefix(intended, "/") || strings.HasPrefix(intended, "//") {
		intended = "/equipment"
	}
	http.Redirect(w, r, intended, http.StatusFound)
}

func (s *Server) logout(w http.ResponseWriter, r *http.Request) {
	if !s.verifyCSRF(w, r) {
		return
	}
	if sess := sessionFrom(r); sess != nil {
		_ = s.auth.Logout(r.Context(), sess.ID, userFrom(r))
	}
	s.setSessionCookie(w, r, "", -1)
	http.Redirect(w, r, "/login", http.StatusFound)
}
