package httpdelivery

import (
	"context"
	"crypto/rand"
	"crypto/subtle"
	"encoding/hex"
	"fmt"
	"math"
	"net"
	"net/http"
	"runtime/debug"
	"strconv"
	"strings"
	"time"

	"katalog-peralatan/internal/domain"
	"katalog-peralatan/internal/infrastructure/logging"
)

// statusRecorder mencatat status dan jumlah byte respons untuk log akses.
type statusRecorder struct {
	http.ResponseWriter
	status int
	bytes  int
}

func (r *statusRecorder) WriteHeader(code int) {
	if r.status == 0 {
		r.status = code
		r.ResponseWriter.WriteHeader(code)
	}
}

func (r *statusRecorder) Write(b []byte) (int, error) {
	if r.status == 0 {
		r.status = http.StatusOK
	}
	n, err := r.ResponseWriter.Write(b)
	r.bytes += n
	return n, err
}

// withRecover menangkap panic agar server tetap hidup dan panic tercatat
// sebagai log error lengkap dengan stack trace.
func (s *Server) withRecover(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		defer func() {
			if rec := recover(); rec != nil {
				logging.FromContext(r.Context()).With(logging.Fields{"logger": "http"}).Error("panic recovered", logging.Fields{
					"event_action":        "http.panic",
					"event_outcome":       "failure",
					"error_type":          "panic",
					"error_message":       fmt.Sprint(rec),
					"error_stack":         truncate(string(debug.Stack()), 4096),
					"http_request_method": r.Method,
					"http_request_path":   r.URL.Path,
				})
				if strings.HasPrefix(r.URL.Path, "/api/") {
					writeJSON(w, http.StatusInternalServerError, map[string]string{"message": "Terjadi kesalahan pada server."})
				} else {
					http.Error(w, "Internal Server Error", http.StatusInternalServerError)
				}
			}
		}()
		next.ServeHTTP(w, r)
	})
}

// withRequestLogging memberi setiap request trace_id/span_id (dari header
// traceparent, X-Cloud-Trace-Context, atau X-Request-ID bila ada; selain itu
// dibuat acak), menaruh logger ke context, lalu menulis satu baris log akses
// setelah request selesai.
func (s *Server) withRequestLogging(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		traceID, spanID := traceFromRequest(r)
		reqLog := s.log.WithRequest(traceID, spanID).With(logging.Fields{"logger": "http"})
		state := &requestState{}

		ctx := logging.WithContext(r.Context(), reqLog)
		ctx = context.WithValue(ctx, ctxKeyRequestState, state)

		rec := &statusRecorder{ResponseWriter: w}
		rec.Header().Set("X-Request-ID", traceID)

		start := time.Now()
		next.ServeHTTP(rec, r.WithContext(ctx))
		elapsed := time.Since(start)

		status := rec.status
		if status == 0 {
			status = http.StatusOK
		}

		fields := logging.Fields{
			"event_action":             "http.request",
			"event_outcome":            outcomeForStatus(status),
			"http_request_method":      r.Method,
			"http_request_path":        r.URL.Path,
			"http_response_status":     status,
			"http_response_latency_ms": round2(float64(elapsed.Microseconds()) / 1000.0),
			"http_response_bytes":      rec.bytes,
			"client_ip":                clientIP(r),
			"user_agent":               truncate(r.UserAgent(), 512),
		}
		if userID, role := state.actor(); userID != 0 {
			fields["user_id"] = userID
			fields["user_role"] = role
		}

		const message = "http request completed"
		switch {
		case status >= 500:
			reqLog.Error(message, fields)
		case status >= 400:
			reqLog.Warn(message, fields)
		default:
			reqLog.Info(message, fields)
		}
	})
}

// withSession memuat sesi dari cookie (atau membuat sesi tamu untuk halaman
// web), menaruh sesi dan pengguna ke context, serta memperkaya logger dengan
// identitas pengguna.
func (s *Server) withSession(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		ctx := r.Context()
		reqLog := logging.FromContext(ctx)

		var (
			sess *domain.Session
			user *domain.User
		)
		if c, err := r.Cookie(s.cfg.CookieName); err == nil && c.Value != "" {
			sess, user, _ = s.sessions.Resolve(ctx, c.Value)
		}

		isAPI := strings.HasPrefix(r.URL.Path, "/api/")
		if sess == nil && !isAPI {
			guest, err := s.sessions.CreateGuest(ctx)
			if err != nil {
				http.Error(w, "Internal Server Error", http.StatusInternalServerError)
				return
			}
			sess = guest
			s.setSessionCookie(w, r, sess.ID, 0)
		}

		if user != nil {
			reqLog = reqLog.With(logging.Fields{"user_id": user.ID, "user_role": user.Role})
			ctx = logging.WithContext(ctx, reqLog)
		}
		if state := requestStateFrom(r); state != nil {
			state.setUser(user)
		}
		ctx = context.WithValue(ctx, ctxKeySession, sess)
		ctx = context.WithValue(ctx, ctxKeyUser, user)

		next.ServeHTTP(w, r.WithContext(ctx))
	})
}

// requireAuth mengarahkan pengguna yang belum login ke halaman login dan
// menyimpan URL yang dituju (untuk request GET).
func (s *Server) requireAuth(next http.HandlerFunc) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if userFrom(r) == nil {
			if sess := sessionFrom(r); sess != nil && r.Method == http.MethodGet {
				_ = s.sessions.SetIntended(r.Context(), sess.ID, r.URL.RequestURI())
			}
			http.Redirect(w, r, "/login", http.StatusFound)
			return
		}
		next(w, r)
	}
}

// requireAdmin menolak pengguna non-admin dengan HTTP 403. Pemeriksaan ini
// dilakukan di backend sebelum CSRF dan validasi apa pun dijalankan.
func (s *Server) requireAdmin(next http.HandlerFunc) http.HandlerFunc {
	return s.requireAuth(func(w http.ResponseWriter, r *http.Request) {
		if !userFrom(r).IsAdmin() {
			logging.FromContext(r.Context()).With(logging.Fields{"logger": "security"}).Warn("access denied", logging.Fields{
				"event_action":        "security.access_denied",
				"event_outcome":       "denied",
				"reason":              "admin_role_required",
				"http_request_method": r.Method,
				"http_request_path":   r.URL.Path,
			})
			http.Error(w, "403 Forbidden — Anda tidak memiliki akses untuk aksi ini.", http.StatusForbidden)
			return
		}
		next(w, r)
	})
}

// guestOnly mengarahkan pengguna yang sudah login menjauh dari halaman login.
func (s *Server) guestOnly(next http.HandlerFunc) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if userFrom(r) != nil {
			http.Redirect(w, r, "/equipment", http.StatusFound)
			return
		}
		next(w, r)
	}
}

// verifyCSRF membandingkan token _token pada form dengan token milik sesi.
func (s *Server) verifyCSRF(w http.ResponseWriter, r *http.Request) bool {
	sess := sessionFrom(r)
	token := r.PostFormValue("_token")
	if sess == nil || token == "" || subtle.ConstantTimeCompare([]byte(token), []byte(sess.CSRFToken)) != 1 {
		logging.FromContext(r.Context()).With(logging.Fields{"logger": "security"}).Warn("csrf verification failed", logging.Fields{
			"event_action":        "security.csrf_failed",
			"event_outcome":       "denied",
			"reason":              "csrf_token_mismatch",
			"http_request_method": r.Method,
			"http_request_path":   r.URL.Path,
		})
		http.Error(w, "419 Page Expired — CSRF token tidak cocok.", 419)
		return false
	}
	return true
}

// methodOverride memungkinkan form HTML mengirim PUT/DELETE lewat field _method.
func methodOverride(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Method == http.MethodPost {
			ct := r.Header.Get("Content-Type")
			if ct == "" || strings.HasPrefix(ct, "application/x-www-form-urlencoded") || strings.HasPrefix(ct, "multipart/form-data") {
				_ = r.ParseForm()
				switch strings.ToUpper(r.PostFormValue("_method")) {
				case "PUT", "PATCH":
					r.Method = http.MethodPut
				case "DELETE":
					r.Method = http.MethodDelete
				}
			}
		}
		next.ServeHTTP(w, r)
	})
}

// traceFromRequest menentukan trace_id dan span_id request. Sumber yang
// dikenali: header W3C traceparent, X-Cloud-Trace-Context (Google Cloud),
// atau X-Request-ID 32 karakter hex. Bila tidak ada, dibuat acak.
func traceFromRequest(r *http.Request) (traceID, spanID string) {
	if tp := r.Header.Get("traceparent"); tp != "" {
		parts := strings.Split(tp, "-")
		if len(parts) >= 4 && isHex(parts[1], 32) && isHex(parts[2], 16) {
			return strings.ToLower(parts[1]), strings.ToLower(parts[2])
		}
	}
	if c := r.Header.Get("X-Cloud-Trace-Context"); c != "" {
		tracePart, rest, _ := strings.Cut(c, "/")
		if isHexRange(tracePart, 16, 32) {
			spanPart, _, _ := strings.Cut(rest, ";")
			if n, err := strconv.ParseUint(spanPart, 10, 64); err == nil {
				return strings.ToLower(tracePart), fmt.Sprintf("%016x", n)
			}
			return strings.ToLower(tracePart), randomHex(8)
		}
	}
	if id := r.Header.Get("X-Request-ID"); isHex(id, 32) {
		return strings.ToLower(id), randomHex(8)
	}
	return randomHex(16), randomHex(8)
}

func isHex(s string, length int) bool {
	if len(s) != length {
		return false
	}
	return isHexRange(s, length, length)
}

// isHexRange menerima string heksadesimal dengan panjang antara min dan max
// (inklusif). Dipakai untuk X-Cloud-Trace-Context yang panjang trace id-nya
// bisa bervariasi.
func isHexRange(s string, min, max int) bool {
	if len(s) < min || len(s) > max {
		return false
	}
	for i := 0; i < len(s); i++ {
		c := s[i]
		if !(c >= '0' && c <= '9' || c >= 'a' && c <= 'f' || c >= 'A' && c <= 'F') {
			return false
		}
	}
	return true
}

func randomHex(nBytes int) string {
	buf := make([]byte, nBytes)
	if _, err := rand.Read(buf); err != nil {
		panic("gagal membuat trace id: " + err.Error())
	}
	return hex.EncodeToString(buf)
}

func clientIP(r *http.Request) string {
	if xff := r.Header.Get("X-Forwarded-For"); xff != "" {
		first, _, _ := strings.Cut(xff, ",")
		if ip := strings.TrimSpace(first); ip != "" {
			return ip
		}
	}
	if host, _, err := net.SplitHostPort(r.RemoteAddr); err == nil {
		return host
	}
	return r.RemoteAddr
}

func outcomeForStatus(status int) string {
	if status >= 400 {
		return "failure"
	}
	return "success"
}

func round2(v float64) float64 {
	return math.Round(v*100) / 100
}

func truncate(s string, max int) string {
	if len(s) <= max {
		return s
	}
	return s[:max]
}
