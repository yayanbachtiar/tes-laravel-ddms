package httpdelivery

import (
	"bytes"
	"context"
	"database/sql"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"net/http/cookiejar"
	"net/http/httptest"
	"net/url"
	"regexp"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	"golang.org/x/crypto/bcrypt"

	"katalog-peralatan/internal/config"
	"katalog-peralatan/internal/domain"
	"katalog-peralatan/internal/infrastructure/logging"
	"katalog-peralatan/internal/infrastructure/persistence"
	"katalog-peralatan/internal/infrastructure/security"
	"katalog-peralatan/internal/usecase"
)

var (
	testDBSeq    int64
	csrfMetaRe   = regexp.MustCompile(`<meta name="csrf-token" content="([^"]+)">`)
	tokenInputRe = regexp.MustCompile(`name="_token" value="([^"]+)"`)
)

// syncBuffer menampung baris log dari server uji (aman antar goroutine).
type syncBuffer struct {
	mu  sync.Mutex
	buf bytes.Buffer
}

func (b *syncBuffer) Write(p []byte) (int, error) {
	b.mu.Lock()
	defer b.mu.Unlock()
	return b.buf.Write(p)
}

func (b *syncBuffer) String() string {
	b.mu.Lock()
	defer b.mu.Unlock()
	return b.buf.String()
}

func (b *syncBuffer) entries(t *testing.T) []map[string]any {
	t.Helper()
	raw := strings.TrimSpace(b.String())
	if raw == "" {
		return nil
	}
	entries := make([]map[string]any, 0)
	for _, line := range strings.Split(raw, "\n") {
		var entry map[string]any
		if err := json.Unmarshal([]byte(line), &entry); err != nil {
			t.Fatalf("baris log bukan JSON valid: %v; baris: %s", err, line)
		}
		entries = append(entries, entry)
	}
	return entries
}

type testApp struct {
	t          *testing.T
	server     *httptest.Server
	db         *persistence.DB
	cfg        config.Config
	users      *persistence.UserRepository
	categories *persistence.CategoryRepository
	equipment  *persistence.EquipmentRepository
	sessions   *persistence.SessionRepository
	seeder     *persistence.Seeder
	hasher     *security.BcryptHasher
	logs       *syncBuffer
}

func newTestApp(t *testing.T) *testApp {
	t.Helper()

	cfg := config.Config{
		AppName:          "Katalog Peralatan Kantor (Test)",
		Env:              "test",
		DBDriver:         "sqlite",
		DBName:           fmt.Sprintf("file:testdb%d?mode=memory&cache=shared", atomic.AddInt64(&testDBSeq, 1)),
		SessionLifetime:  time.Hour,
		RememberLifetime: 24 * time.Hour,
		CookieName:       "katalog_session",
		BcryptCost:       bcrypt.MinCost,
		LogLevel:         "debug",
		LogFormat:        "json",
	}

	db, err := persistence.Open(cfg)
	if err != nil {
		t.Fatalf("buka database: %v", err)
	}
	t.Cleanup(func() { _ = db.Close() })

	ctx := context.Background()
	if err := db.Migrate(ctx); err != nil {
		t.Fatalf("migrate: %v", err)
	}

	hasher := security.NewBcryptHasher(bcrypt.MinCost)
	logs := &syncBuffer{}
	log := logging.New(logging.Config{
		Service:     "katalog-peralatan",
		Version:     config.Version,
		Environment: "test",
		Level:       logging.LevelDebug,
		Format:      logging.FormatJSON,
		Out:         logs,
	})

	seeder := persistence.NewSeeder(db, hasher, log.With(logging.Fields{"logger": "database"}))
	if err := seeder.Seed(ctx); err != nil {
		t.Fatalf("seed: %v", err)
	}

	users := persistence.NewUserRepository(db)
	categories := persistence.NewCategoryRepository(db)
	equipment := persistence.NewEquipmentRepository(db)
	sessions := persistence.NewSessionRepository(db)

	sessionSvc := usecase.NewSessionService(sessions, cfg.SessionLifetime, cfg.RememberLifetime)
	authSvc := usecase.NewAuthService(users, sessionSvc, hasher)
	equipmentSvc := usecase.NewEquipmentService(equipment, categories)

	srv, err := New(cfg, authSvc, sessionSvc, equipmentSvc, log)
	if err != nil {
		t.Fatalf("new server: %v", err)
	}

	server := httptest.NewServer(srv.Handler())
	t.Cleanup(server.Close)

	return &testApp{
		t:          t,
		server:     server,
		db:         db,
		cfg:        cfg,
		users:      users,
		categories: categories,
		equipment:  equipment,
		sessions:   sessions,
		seeder:     seeder,
		hasher:     hasher,
		logs:       logs,
	}
}

type client struct {
	t    *testing.T
	base string
	http *http.Client
}

type response struct {
	status   int
	location string
	body     string
	header   http.Header
}

func (ta *testApp) newClient() *client {
	jar, _ := cookiejar.New(nil)
	return &client{
		t:    ta.t,
		base: ta.server.URL,
		http: &http.Client{
			Jar: jar,
			CheckRedirect: func(*http.Request, []*http.Request) error {
				return http.ErrUseLastResponse
			},
		},
	}
}

func (c *client) do(method, path string, form url.Values, headers map[string]string) response {
	c.t.Helper()
	var body io.Reader
	if form != nil {
		body = strings.NewReader(form.Encode())
	}
	req, err := http.NewRequest(method, c.base+path, body)
	if err != nil {
		c.t.Fatalf("buat request %s %s: %v", method, path, err)
	}
	if form != nil {
		req.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	}
	for k, v := range headers {
		req.Header.Set(k, v)
	}

	resp, err := c.http.Do(req)
	if err != nil {
		c.t.Fatalf("%s %s: %v", method, path, err)
	}
	defer resp.Body.Close()
	raw, _ := io.ReadAll(resp.Body)

	return response{
		status:   resp.StatusCode,
		location: resp.Header.Get("Location"),
		body:     string(raw),
		header:   resp.Header,
	}
}

func (c *client) get(path string) response {
	return c.do(http.MethodGet, path, nil, nil)
}

func (c *client) post(path string, form url.Values) response {
	return c.do(http.MethodPost, path, form, nil)
}

// csrf mengambil token CSRF dari halaman yang dirender.
func (c *client) csrf(path string) string {
	c.t.Helper()
	resp := c.get(path)
	if resp.status != http.StatusOK {
		c.t.Fatalf("GET %s: status %d, ingin 200", path, resp.status)
	}
	if m := csrfMetaRe.FindStringSubmatch(resp.body); len(m) == 2 {
		return m[1]
	}
	if m := tokenInputRe.FindStringSubmatch(resp.body); len(m) == 2 {
		return m[1]
	}
	c.t.Fatalf("token CSRF tidak ditemukan pada %s", path)
	return ""
}

func (c *client) login(email, password string) response {
	c.t.Helper()
	token := c.csrf("/login")
	return c.post("/login", url.Values{
		"_token":   {token},
		"email":    {email},
		"password": {password},
	})
}

// submitForm mengirim form POST dengan token CSRF yang diambil dari tokenPage.
func (c *client) submitForm(path, tokenPage string, values url.Values) response {
	c.t.Helper()
	if values.Get("_token") == "" {
		values.Set("_token", c.csrf(tokenPage))
	}
	return c.post(path, values)
}

func (c *client) mustLogin(email, password string) {
	c.t.Helper()
	resp := c.login(email, password)
	if resp.status != http.StatusFound || resp.location != "/equipment" {
		c.t.Fatalf("login %s gagal: status %d, location %q", email, resp.status, resp.location)
	}
}

func (ta *testApp) countEquipment(code string) int {
	ta.t.Helper()
	var n int
	if err := ta.db.SQL().QueryRowContext(context.Background(), `SELECT COUNT(*) FROM equipment WHERE code = ?`, code).Scan(&n); err != nil {
		ta.t.Fatalf("hitung equipment: %v", err)
	}
	return n
}

func (ta *testApp) equipmentByCode(code string) *domain.Equipment {
	ta.t.Helper()
	var id int64
	err := ta.db.SQL().QueryRowContext(context.Background(), `SELECT id FROM equipment WHERE code = ?`, code).Scan(&id)
	if err == sql.ErrNoRows {
		return nil
	}
	if err != nil {
		ta.t.Fatalf("cari equipment: %v", err)
	}
	e, err := ta.equipment.FindByID(context.Background(), id)
	if err != nil {
		ta.t.Fatalf("ambil equipment: %v", err)
	}
	return e
}

func (ta *testApp) categoryID(name string) int64 {
	ta.t.Helper()
	var id int64
	if err := ta.db.SQL().QueryRowContext(context.Background(), `SELECT id FROM categories WHERE name = ?`, name).Scan(&id); err != nil {
		ta.t.Fatalf("cari kategori %s: %v", name, err)
	}
	return id
}

func assertStatus(t *testing.T, resp response, want int) {
	t.Helper()
	if resp.status != want {
		t.Fatalf("status = %d, ingin %d; body: %.300s", resp.status, want, resp.body)
	}
}

func assertContains(t *testing.T, body, want string) {
	t.Helper()
	if !strings.Contains(body, want) {
		t.Fatalf("body tidak mengandung %q; body: %.300s", want, body)
	}
}

func assertNotContains(t *testing.T, body, unwanted string) {
	t.Helper()
	if strings.Contains(body, unwanted) {
		t.Fatalf("body tidak boleh mengandung %q", unwanted)
	}
}

// ---- Data awal & halaman ----

func TestSeedDataAwal(t *testing.T) {
	ta := newTestApp(t)
	ctx := context.Background()

	cats, err := ta.categories.List(ctx)
	if err != nil {
		t.Fatalf("kategori: %v", err)
	}
	if len(cats) != 4 {
		t.Fatalf("jumlah kategori = %d, ingin 4", len(cats))
	}

	users, err := ta.users.Count(ctx)
	if err != nil || users != 2 {
		t.Fatalf("jumlah user = %d (err %v), ingin 2", users, err)
	}

	var total int
	if err := ta.db.SQL().QueryRowContext(ctx, `SELECT COUNT(*) FROM equipment`).Scan(&total); err != nil {
		t.Fatal(err)
	}
	if total != 8 {
		t.Fatalf("jumlah peralatan = %d, ingin 8", total)
	}

	// Seeder idempoten: dijalankan ulang tidak menggandakan data.
	if err := ta.seeder.Seed(ctx); err != nil {
		t.Fatalf("seed ulang: %v", err)
	}
	if err := ta.db.SQL().QueryRowContext(ctx, `SELECT COUNT(*) FROM equipment`).Scan(&total); err != nil {
		t.Fatal(err)
	}
	if total != 8 {
		t.Fatalf("setelah seed ulang jumlah peralatan = %d, ingin 8", total)
	}
}

func TestHalamanLoginDapatDibuka(t *testing.T) {
	ta := newTestApp(t)
	c := ta.newClient()

	resp := c.get("/login")
	assertStatus(t, resp, http.StatusOK)
	assertContains(t, resp.body, "Selamat datang")
	assertContains(t, resp.body, "admin@example.com")
}

func TestPenggunaBelumLoginDiarahkanKeLogin(t *testing.T) {
	ta := newTestApp(t)
	c := ta.newClient()

	resp := c.get("/equipment")
	assertStatus(t, resp, http.StatusFound)
	if resp.location != "/login" {
		t.Fatalf("location = %q, ingin /login", resp.location)
	}
}

func TestAdminDapatLoginDanLogout(t *testing.T) {
	ta := newTestApp(t)
	c := ta.newClient()

	resp := c.login("admin@example.com", "password")
	assertStatus(t, resp, http.StatusFound)
	if resp.location != "/equipment" {
		t.Fatalf("location = %q, ingin /equipment", resp.location)
	}

	index := c.get("/equipment")
	assertStatus(t, index, http.StatusOK)
	assertContains(t, index.body, "Daftar Peralatan")
	assertContains(t, index.body, ">Admin<")
	assertContains(t, index.body, "Tambah Peralatan")

	logout := c.submitForm("/logout", "/equipment", url.Values{})
	assertStatus(t, logout, http.StatusFound)
	if logout.location != "/login" {
		t.Fatalf("location logout = %q, ingin /login", logout.location)
	}

	after := c.get("/equipment")
	assertStatus(t, after, http.StatusFound)
	if after.location != "/login" {
		t.Fatalf("setelah logout harus diarahkan ke /login, dapat %q", after.location)
	}
}

func TestLoginDenganPasswordSalahDitolak(t *testing.T) {
	ta := newTestApp(t)
	c := ta.newClient()

	resp := c.login("viewer@example.com", "password-salah")
	assertStatus(t, resp, http.StatusUnprocessableEntity)
	assertContains(t, resp.body, "Email atau password salah.")
	assertContains(t, resp.body, `value="viewer@example.com"`)

	// Tetap belum login.
	after := c.get("/equipment")
	assertStatus(t, after, http.StatusFound)
	if after.location != "/login" {
		t.Fatalf("harus diarahkan ke /login, dapat %q", after.location)
	}
}

func TestLoginTanpaTokenCSRFDitolak(t *testing.T) {
	ta := newTestApp(t)
	c := ta.newClient()

	_ = c.get("/login") // membuat sesi tamu + cookie
	resp := c.post("/login", url.Values{
		"email":    {"admin@example.com"},
		"password": {"password"},
	})
	assertStatus(t, resp, 419)
}

func TestAdminDapatMembukaFormTambahDanUbah(t *testing.T) {
	ta := newTestApp(t)
	c := ta.newClient()
	c.mustLogin("admin@example.com", "password")

	create := c.get("/equipment/create")
	assertStatus(t, create, http.StatusOK)
	assertContains(t, create.body, "Tambah Peralatan")
	assertContains(t, create.body, "Elektronik")
	assertContains(t, create.body, "Simpan Peralatan")

	eq := ta.equipmentByCode("ELK-001")
	edit := c.get(fmt.Sprintf("/equipment/%d/edit", eq.ID))
	assertStatus(t, edit, http.StatusOK)
	assertContains(t, edit.body, "Ubah Peralatan")
	assertContains(t, edit.body, eq.Code)
	assertContains(t, edit.body, "Simpan Perubahan")
}

func TestViewerDapatMelihatDaftarPeralatan(t *testing.T) {
	ta := newTestApp(t)
	c := ta.newClient()
	c.mustLogin("viewer@example.com", "password")

	resp := c.get("/equipment")
	assertStatus(t, resp, http.StatusOK)
	assertContains(t, resp.body, "Daftar Peralatan")
	assertContains(t, resp.body, "viewer")
	assertNotContains(t, resp.body, "Tambah Peralatan")
	assertNotContains(t, resp.body, `id="delete-modal"`)
}

// ---- Tes wajib 1: viewer ditolak di backend ----

func TestViewerTidakDapatMengubahDataMelaluiBackend(t *testing.T) {
	ta := newTestApp(t)
	admin := ta.newClient()
	admin.mustLogin("admin@example.com", "password")

	catID := ta.categoryID("Elektronik")
	valid := url.Values{
		"code":        {"ELK-100"},
		"name":        {"Laptop Uji"},
		"category_id": {fmt.Sprint(catID)},
		"status":      {domain.StatusAktif},
	}

	viewer := ta.newClient()
	viewer.mustLogin("viewer@example.com", "password")

	// Viewer tidak dapat menambah data.
	resp := viewer.submitForm("/equipment", "/equipment", cloneValues(valid))
	assertStatus(t, resp, http.StatusForbidden)
	if ta.countEquipment("ELK-100") != 0 {
		t.Fatal("viewer berhasil menambah data, seharusnya ditolak")
	}

	// Viewer tetap ditolak 403 meskipun payload tidak valid.
	resp = viewer.submitForm("/equipment", "/equipment", url.Values{})
	assertStatus(t, resp, http.StatusForbidden)

	// Viewer tidak dapat membuka form tambah/ubah.
	assertStatus(t, viewer.get("/equipment/create"), http.StatusForbidden)

	eq := ta.equipmentByCode("ELK-001")
	assertStatus(t, viewer.get(fmt.Sprintf("/equipment/%d/edit", eq.ID)), http.StatusForbidden)

	// Viewer tidak dapat mengubah data.
	update := cloneValues(valid)
	update.Set("code", eq.Code)
	update.Set("name", "Nama Diubah Viewer")
	update.Set("_method", "PUT")
	resp = viewer.submitForm(fmt.Sprintf("/equipment/%d", eq.ID), "/equipment", update)
	assertStatus(t, resp, http.StatusForbidden)
	if got := ta.equipmentByCode("ELK-001"); got == nil || got.Name != "Laptop Lenovo ThinkPad" {
		t.Fatal("data berubah setelah viewer mencoba mengubah, seharusnya ditolak")
	}

	// Viewer tidak dapat menghapus data.
	resp = viewer.submitForm(fmt.Sprintf("/equipment/%d", eq.ID), "/equipment", url.Values{"_method": {"DELETE"}})
	assertStatus(t, resp, http.StatusForbidden)
	if ta.countEquipment("ELK-001") != 1 {
		t.Fatal("data terhapus setelah viewer mencoba menghapus, seharusnya ditolak")
	}
}

// ---- Tes wajib 2: kode duplikat ditolak ----

func TestPenambahanDenganKodeDuplikatDitolak(t *testing.T) {
	ta := newTestApp(t)
	c := ta.newClient()
	c.mustLogin("admin@example.com", "password")

	catID := ta.categoryID("Elektronik")
	form := url.Values{
		"code":        {"ELK-100"},
		"name":        {"Laptop Uji"},
		"category_id": {fmt.Sprint(catID)},
		"status":      {domain.StatusAktif},
	}

	first := c.submitForm("/equipment", "/equipment/create", cloneValues(form))
	assertStatus(t, first, http.StatusFound)
	if first.location != "/equipment" {
		t.Fatalf("location = %q, ingin /equipment", first.location)
	}
	if ta.countEquipment("ELK-100") != 1 {
		t.Fatal("data pertama seharusnya tersimpan")
	}

	second := c.submitForm("/equipment", "/equipment/create", cloneValues(form))
	assertStatus(t, second, http.StatusUnprocessableEntity)
	assertContains(t, second.body, "Kode peralatan sudah digunakan, gunakan kode lain.")
	assertContains(t, second.body, `value="ELK-100"`)
	if ta.countEquipment("ELK-100") != 1 {
		t.Fatalf("kode ELK-100 tersimpan %d kali, ingin 1", ta.countEquipment("ELK-100"))
	}
}

// ---- Tes wajib 3: update tanpa mengganti kode berhasil ----

func TestPerubahanTanpaMenggantiKodeBerhasilDisimpan(t *testing.T) {
	ta := newTestApp(t)
	c := ta.newClient()
	c.mustLogin("admin@example.com", "password")

	eq := ta.equipmentByCode("ELK-100")
	if eq != nil {
		t.Fatal("data uji seharusnya belum ada")
	}
	catID := ta.categoryID("Elektronik")
	created := c.submitForm("/equipment", "/equipment/create", url.Values{
		"code":        {"ELK-100"},
		"name":        {"Nama Lama"},
		"category_id": {fmt.Sprint(catID)},
		"status":      {domain.StatusAktif},
	})
	assertStatus(t, created, http.StatusFound)
	eq = ta.equipmentByCode("ELK-100")
	if eq == nil {
		t.Fatal("data uji gagal dibuat")
	}

	resp := c.submitForm(fmt.Sprintf("/equipment/%d", eq.ID), "/equipment", url.Values{
		"_method":     {"PUT"},
		"code":        {"ELK-100"},
		"name":        {"Nama Baru"},
		"category_id": {fmt.Sprint(catID)},
		"status":      {domain.StatusNonaktif},
	})
	assertStatus(t, resp, http.StatusFound)
	if resp.location != "/equipment" {
		t.Fatalf("location = %q, ingin /equipment", resp.location)
	}

	updated := ta.equipmentByCode("ELK-100")
	if updated == nil || updated.ID != eq.ID || updated.Name != "Nama Baru" || updated.Status != domain.StatusNonaktif {
		t.Fatalf("data tidak terperbarui dengan benar: %+v", updated)
	}

	// Pesan sukses tampil sekali pada halaman berikutnya.
	index := c.get("/equipment")
	assertStatus(t, index, http.StatusOK)
	assertContains(t, index.body, "Peralatan berhasil diperbarui.")
	again := c.get("/equipment")
	assertNotContains(t, again.body, "Peralatan berhasil diperbarui.")
}

func TestAdminDapatMenambahDanMenghapusPeralatan(t *testing.T) {
	ta := newTestApp(t)
	c := ta.newClient()
	c.mustLogin("admin@example.com", "password")

	catID := ta.categoryID("Furnitur")
	created := c.submitForm("/equipment", "/equipment/create", url.Values{
		"code":        {"FRN-100"},
		"name":        {"Rak Buku"},
		"category_id": {fmt.Sprint(catID)},
		"status":      {domain.StatusAktif},
	})
	assertStatus(t, created, http.StatusFound)

	eq := ta.equipmentByCode("FRN-100")
	if eq == nil {
		t.Fatal("data baru tidak ditemukan")
	}

	index := c.get("/equipment")
	assertContains(t, index.body, "Peralatan berhasil ditambahkan.")

	deleted := c.submitForm(fmt.Sprintf("/equipment/%d", eq.ID), "/equipment", url.Values{"_method": {"DELETE"}})
	assertStatus(t, deleted, http.StatusFound)
	if deleted.location != "/equipment" {
		t.Fatalf("location = %q, ingin /equipment", deleted.location)
	}
	if ta.countEquipment("FRN-100") != 0 {
		t.Fatal("data seharusnya sudah terhapus")
	}
}

func TestValidasiMenolakInputKosong(t *testing.T) {
	ta := newTestApp(t)
	c := ta.newClient()
	c.mustLogin("admin@example.com", "password")

	resp := c.submitForm("/equipment", "/equipment/create", url.Values{
		"code":        {""},
		"name":        {""},
		"category_id": {""},
		"status":      {""},
	})
	assertStatus(t, resp, http.StatusUnprocessableEntity)
	assertContains(t, resp.body, "Kode peralatan wajib diisi.")
	assertContains(t, resp.body, "Nama peralatan wajib diisi.")
	assertContains(t, resp.body, "Kategori wajib dipilih.")
	assertContains(t, resp.body, "Status wajib dipilih.")
}

func TestUpdateKeKodeMilikPeralatanLainDitolak(t *testing.T) {
	ta := newTestApp(t)
	c := ta.newClient()
	c.mustLogin("admin@example.com", "password")

	first := ta.equipmentByCode("ELK-001")
	second := ta.equipmentByCode("ELK-002")
	if first == nil || second == nil {
		t.Fatal("data seed ELK-001/ELK-002 tidak ditemukan")
	}
	catID := ta.categoryID("Elektronik")

	resp := c.submitForm(fmt.Sprintf("/equipment/%d", second.ID), "/equipment", url.Values{
		"_method":     {"PUT"},
		"code":        {first.Code},
		"name":        {"Monitor Diubah"},
		"category_id": {fmt.Sprint(catID)},
		"status":      {domain.StatusAktif},
	})
	assertStatus(t, resp, http.StatusUnprocessableEntity)
	assertContains(t, resp.body, "Kode peralatan sudah digunakan, gunakan kode lain.")
	if got := ta.equipmentByCode("ELK-002"); got == nil {
		t.Fatal("kode ELK-002 seharusnya tetap milik data kedua")
	}
}

func TestUpdateDenganKategoriTidakValidDitolak(t *testing.T) {
	ta := newTestApp(t)
	c := ta.newClient()
	c.mustLogin("admin@example.com", "password")

	eq := ta.equipmentByCode("ELK-001")
	resp := c.submitForm(fmt.Sprintf("/equipment/%d", eq.ID), "/equipment", url.Values{
		"_method":     {"PUT"},
		"code":        {eq.Code},
		"name":        {eq.Name},
		"category_id": {"9999"},
		"status":      {domain.StatusAktif},
	})
	assertStatus(t, resp, http.StatusUnprocessableEntity)
	assertContains(t, resp.body, "Kategori yang dipilih tidak valid.")
}

func TestAdminTanpaTokenCSRFDitolak(t *testing.T) {
	ta := newTestApp(t)
	c := ta.newClient()
	c.mustLogin("admin@example.com", "password")

	resp := c.post("/equipment", url.Values{
		"code":        {"ELK-777"},
		"name":        {"Tanpa Token"},
		"category_id": {fmt.Sprint(ta.categoryID("Elektronik"))},
		"status":      {domain.StatusAktif},
	})
	assertStatus(t, resp, 419)
	if ta.countEquipment("ELK-777") != 0 {
		t.Fatal("data tanpa token CSRF seharusnya tidak tersimpan")
	}
}

// ---- REST API ----

type apiEquipmentResponse struct {
	Data    []domain.APIEquipment `json:"data"`
	Meta    domain.PaginationMeta `json:"meta"`
	Summary domain.Summary        `json:"summary"`
}

type apiErrorResponse struct {
	Message string              `json:"message"`
	Errors  map[string][]string `json:"errors"`
}

func decodeJSON(t *testing.T, body string, target any) {
	t.Helper()
	if err := json.Unmarshal([]byte(body), target); err != nil {
		t.Fatalf("JSON tidak valid: %v; body: %.300s", err, body)
	}
}

func TestAPIMenolakPenggunaBelumLoginDengan401(t *testing.T) {
	ta := newTestApp(t)
	c := ta.newClient()

	resp := c.do(http.MethodGet, "/api/equipment", nil, map[string]string{"Accept": "application/json"})
	assertStatus(t, resp, http.StatusUnauthorized)
	assertContains(t, resp.header.Get("Content-Type"), "application/json")

	var payload map[string]string
	decodeJSON(t, resp.body, &payload)
	if payload["message"] != "Unauthenticated." {
		t.Fatalf("message = %q, ingin %q", payload["message"], "Unauthenticated.")
	}
}

func TestAPIMengembalikanJSONUntukPenggunaLogin(t *testing.T) {
	ta := newTestApp(t)
	c := ta.newClient()
	c.mustLogin("viewer@example.com", "password")

	resp := c.do(http.MethodGet, "/api/equipment", nil, map[string]string{"Accept": "application/json"})
	assertStatus(t, resp, http.StatusOK)

	var payload apiEquipmentResponse
	decodeJSON(t, resp.body, &payload)

	if len(payload.Data) != 8 {
		t.Fatalf("jumlah data = %d, ingin 8", len(payload.Data))
	}
	// Data diurutkan berdasarkan kode (ASC): ATK-001, DPK-001, DPK-002, ELK-001, ...
	if payload.Data[0].Code != "ATK-001" {
		t.Fatalf("item pertama = %q, ingin ATK-001", payload.Data[0].Code)
	}
	elk := payload.Data[3]
	if elk.Code != "ELK-001" || elk.Name != "Laptop Lenovo ThinkPad" || elk.Category != "Elektronik" || elk.CategoryID != 1 || elk.Status != "aktif" {
		t.Fatalf("item ELK-001 tidak sesuai: %+v", elk)
	}
	if payload.Meta.Total != 8 || payload.Meta.CurrentPage != 1 || payload.Meta.LastPage != 1 || payload.Meta.PerPage != 8 {
		t.Fatalf("meta tidak sesuai: %+v", payload.Meta)
	}
	if payload.Meta.From == nil || *payload.Meta.From != 1 || payload.Meta.To == nil || *payload.Meta.To != 8 {
		t.Fatalf("from/to tidak sesuai: %+v", payload.Meta)
	}
	if payload.Summary.Total != 8 || payload.Summary.Aktif != 6 || payload.Summary.Nonaktif != 2 {
		t.Fatalf("summary tidak sesuai: %+v", payload.Summary)
	}
}

func TestAPIDapatMencariBerdasarkanKodeAtauNama(t *testing.T) {
	ta := newTestApp(t)
	c := ta.newClient()
	c.mustLogin("viewer@example.com", "password")
	accept := map[string]string{"Accept": "application/json"}

	cases := []struct {
		query     string
		wantCount int
		wantTotal int
	}{
		{"search=laptop", 1, 1},
		{"search=ELK", 3, 3},
		{"search=tidak-ada", 0, 0},
	}

	for _, tc := range cases {
		resp := c.do(http.MethodGet, "/api/equipment?"+tc.query, nil, accept)
		assertStatus(t, resp, http.StatusOK)

		var payload apiEquipmentResponse
		decodeJSON(t, resp.body, &payload)
		if len(payload.Data) != tc.wantCount || payload.Meta.Total != tc.wantTotal || payload.Summary.Total != tc.wantTotal {
			t.Fatalf("%s: data=%d total=%d summary=%d, ingin %d/%d/%d",
				tc.query, len(payload.Data), payload.Meta.Total, payload.Summary.Total, tc.wantCount, tc.wantTotal, tc.wantTotal)
		}
		if tc.wantCount == 0 && !strings.Contains(resp.body, `"data":[]`) {
			t.Fatalf("%s: data kosong harus berupa array JSON [], body: %s", tc.query, resp.body)
		}
	}

	laptop := c.do(http.MethodGet, "/api/equipment?search=laptop", nil, accept)
	var payload apiEquipmentResponse
	decodeJSON(t, laptop.body, &payload)
	if payload.Data[0].Code != "ELK-001" {
		t.Fatalf("pencarian laptop menghasilkan %q, ingin ELK-001", payload.Data[0].Code)
	}
}

func TestAPIDapatMemfilterKategoriDanStatus(t *testing.T) {
	ta := newTestApp(t)
	c := ta.newClient()
	c.mustLogin("viewer@example.com", "password")
	accept := map[string]string{"Accept": "application/json"}
	elektronik := ta.categoryID("Elektronik")

	resp := c.do(http.MethodGet, fmt.Sprintf("/api/equipment?category_id=%d", elektronik), nil, accept)
	assertStatus(t, resp, http.StatusOK)
	var payload apiEquipmentResponse
	decodeJSON(t, resp.body, &payload)
	if len(payload.Data) != 3 || payload.Summary.Total != 3 || payload.Summary.Aktif != 2 || payload.Summary.Nonaktif != 1 {
		t.Fatalf("filter kategori tidak sesuai: data=%d summary=%+v", len(payload.Data), payload.Summary)
	}

	resp = c.do(http.MethodGet, "/api/equipment?status=nonaktif", nil, accept)
	assertStatus(t, resp, http.StatusOK)
	payload = apiEquipmentResponse{}
	decodeJSON(t, resp.body, &payload)
	if len(payload.Data) != 2 || payload.Summary.Nonaktif != 2 || payload.Summary.Aktif != 0 {
		t.Fatalf("filter status tidak sesuai: data=%d summary=%+v", len(payload.Data), payload.Summary)
	}

	// Kombinasi kategori + status + pencarian.
	resp = c.do(http.MethodGet, fmt.Sprintf("/api/equipment?category_id=%d&status=aktif&search=ELK", elektronik), nil, accept)
	assertStatus(t, resp, http.StatusOK)
	payload = apiEquipmentResponse{}
	decodeJSON(t, resp.body, &payload)
	if len(payload.Data) != 2 || payload.Summary.Total != 2 || payload.Summary.Aktif != 2 {
		t.Fatalf("kombinasi filter tidak sesuai: data=%d summary=%+v", len(payload.Data), payload.Summary)
	}
	for _, item := range payload.Data {
		if item.CategoryID != elektronik || item.Status != domain.StatusAktif || !strings.HasPrefix(item.Code, "ELK") {
			t.Fatalf("item tidak sesuai filter: %+v", item)
		}
	}
}

func TestAPIMembagiHasilKeDalamHalaman(t *testing.T) {
	ta := newTestApp(t)
	ctx := context.Background()

	// Kosongkan data seed lalu isi 10 peralatan berurutan.
	if _, err := ta.db.SQL().ExecContext(ctx, `DELETE FROM equipment`); err != nil {
		t.Fatal(err)
	}
	catID := ta.categoryID("Elektronik")
	for i := 1; i <= 10; i++ {
		if _, err := ta.equipment.Create(ctx, domain.EquipmentInput{
			Code:       fmt.Sprintf("EQP-%03d", i),
			Name:       fmt.Sprintf("Peralatan %d", i),
			CategoryID: catID,
			Status:     domain.StatusAktif,
		}); err != nil {
			t.Fatal(err)
		}
	}

	c := ta.newClient()
	c.mustLogin("viewer@example.com", "password")
	accept := map[string]string{"Accept": "application/json"}

	resp := c.do(http.MethodGet, "/api/equipment", nil, accept)
	assertStatus(t, resp, http.StatusOK)
	var page1 apiEquipmentResponse
	decodeJSON(t, resp.body, &page1)
	if len(page1.Data) != 8 || page1.Meta.Total != 10 || page1.Meta.PerPage != 8 || page1.Meta.LastPage != 2 {
		t.Fatalf("halaman 1 tidak sesuai: data=%d meta=%+v", len(page1.Data), page1.Meta)
	}
	if page1.Meta.From == nil || *page1.Meta.From != 1 || page1.Meta.To == nil || *page1.Meta.To != 8 {
		t.Fatalf("from/to halaman 1 tidak sesuai: %+v", page1.Meta)
	}

	resp = c.do(http.MethodGet, "/api/equipment?page=2", nil, accept)
	assertStatus(t, resp, http.StatusOK)
	var page2 apiEquipmentResponse
	decodeJSON(t, resp.body, &page2)
	if len(page2.Data) != 2 || page2.Meta.CurrentPage != 2 || *page2.Meta.From != 9 || *page2.Meta.To != 10 {
		t.Fatalf("halaman 2 tidak sesuai: data=%d meta=%+v", len(page2.Data), page2.Meta)
	}
	if page2.Data[0].Code != "EQP-009" {
		t.Fatalf("item pertama halaman 2 = %q, ingin EQP-009", page2.Data[0].Code)
	}

	resp = c.do(http.MethodGet, "/api/equipment?per_page=3&page=2", nil, accept)
	assertStatus(t, resp, http.StatusOK)
	var custom apiEquipmentResponse
	decodeJSON(t, resp.body, &custom)
	if len(custom.Data) != 3 || custom.Meta.LastPage != 4 || custom.Meta.PerPage != 3 {
		t.Fatalf("per_page=3&page=2 tidak sesuai: data=%d meta=%+v", len(custom.Data), custom.Meta)
	}
	if custom.Data[0].Code != "EQP-004" {
		t.Fatalf("item pertama = %q, ingin EQP-004", custom.Data[0].Code)
	}
}

func TestAPIMenolakParameterFilterTidakValid(t *testing.T) {
	ta := newTestApp(t)
	c := ta.newClient()
	c.mustLogin("viewer@example.com", "password")
	accept := map[string]string{"Accept": "application/json"}

	cases := []struct {
		query string
		field string
	}{
		{"status=rusak", "status"},
		{"category_id=999", "category_id"},
		{"category_id=abc", "category_id"},
		{"page=0", "page"},
		{"per_page=100", "per_page"},
		{"per_page=0", "per_page"},
	}

	for _, tc := range cases {
		resp := c.do(http.MethodGet, "/api/equipment?"+tc.query, nil, accept)
		assertStatus(t, resp, http.StatusUnprocessableEntity)
		var payload apiErrorResponse
		decodeJSON(t, resp.body, &payload)
		if len(payload.Errors[tc.field]) == 0 {
			t.Fatalf("%s: errors.%s tidak ada; body: %s", tc.query, tc.field, resp.body)
		}
	}
}

func TestAPIHalamanDiLuarJangkauanMengembalikanDataKosong(t *testing.T) {
	ta := newTestApp(t)
	c := ta.newClient()
	c.mustLogin("viewer@example.com", "password")

	resp := c.do(http.MethodGet, "/api/equipment?page=99", nil, map[string]string{"Accept": "application/json"})
	assertStatus(t, resp, http.StatusOK)

	var payload apiEquipmentResponse
	decodeJSON(t, resp.body, &payload)
	if len(payload.Data) != 0 || payload.Meta.CurrentPage != 99 || payload.Meta.Total != 8 || payload.Meta.From != nil || payload.Meta.To != nil {
		t.Fatalf("halaman di luar jangkauan tidak sesuai: data=%d meta=%+v", len(payload.Data), payload.Meta)
	}
	if !strings.Contains(resp.body, `"data":[]`) {
		t.Fatalf("data harus array kosong, body: %s", resp.body)
	}
}

// ---- Log terstruktur ----

func findLogEntry(entries []map[string]any, match func(map[string]any) bool) map[string]any {
	for i := len(entries) - 1; i >= 0; i-- {
		if match(entries[i]) {
			return entries[i]
		}
	}
	return nil
}

func TestLogAksesRequestJSONDenganTraceID(t *testing.T) {
	ta := newTestApp(t)
	c := ta.newClient()

	resp := c.do(http.MethodGet, "/login", nil, map[string]string{
		"traceparent": "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01",
	})
	assertStatus(t, resp, http.StatusOK)
	if got := resp.header.Get("X-Request-ID"); got != "4bf92f3577b34da6a3ce929d0e0e4736" {
		t.Fatalf("X-Request-ID = %q, ingin trace id dari traceparent", got)
	}

	access := findLogEntry(ta.logs.entries(t), func(e map[string]any) bool {
		return e["event_action"] == "http.request" && e["http_request_path"] == "/login"
	})
	if access == nil {
		t.Fatal("baris log akses http.request untuk /login tidak ditemukan")
	}

	checks := map[string]any{
		"severity":             "INFO",
		"level":                "info",
		"logger":               "http",
		"message":              "http request completed",
		"service":              "katalog-peralatan",
		"service_version":      config.Version,
		"environment":          "test",
		"trace_id":             "4bf92f3577b34da6a3ce929d0e0e4736",
		"span_id":              "00f067aa0ba902b7",
		"event_action":         "http.request",
		"event_outcome":        "success",
		"http_request_method":  "GET",
		"http_request_path":    "/login",
		"http_response_status": float64(200),
	}
	for key, want := range checks {
		if access[key] != want {
			t.Fatalf("field %q = %v, ingin %v", key, access[key], want)
		}
	}
	for _, key := range []string{"timestamp", "http_response_latency_ms", "http_response_bytes", "client_ip", "user_agent"} {
		if _, ok := access[key]; !ok {
			t.Fatalf("field %q tidak ada pada log akses", key)
		}
	}
}

func TestLogTidakMemuatPasswordAtauTokenSesi(t *testing.T) {
	ta := newTestApp(t)
	c := ta.newClient()

	const secret = "sangat-rahasia-123"
	failed := c.login("admin@example.com", secret)
	assertStatus(t, failed, http.StatusUnprocessableEntity)
	c.mustLogin("admin@example.com", "password")

	raw := ta.logs.String()
	if strings.Contains(raw, secret) {
		t.Fatal("password yang dicoba saat login tidak boleh tercatat di log")
	}

	baseURL, _ := url.Parse(c.base)
	for _, cookie := range c.http.Jar.Cookies(baseURL) {
		if cookie.Value != "" && strings.Contains(raw, cookie.Value) {
			t.Fatal("nilai cookie sesi tidak boleh tercatat di log")
		}
	}

	for _, entry := range ta.logs.entries(t) {
		for _, forbidden := range []string{"password", "cookie", "csrf_token", "_token", "session_id"} {
			if _, ok := entry[forbidden]; ok {
				t.Fatalf("log tidak boleh memuat field %q", forbidden)
			}
		}
	}

	entries := ta.logs.entries(t)
	loginFailed := findLogEntry(entries, func(e map[string]any) bool {
		return e["event_action"] == "auth.login" && e["event_outcome"] == "failure"
	})
	if loginFailed == nil {
		t.Fatal("log auth.login gagal tidak ditemukan")
	}
	if loginFailed["severity"] != "WARNING" || loginFailed["level"] != "warn" || loginFailed["reason"] != "invalid_credentials" {
		t.Fatalf("log login gagal tidak sesuai: %+v", loginFailed)
	}

	loginOK := findLogEntry(entries, func(e map[string]any) bool {
		return e["event_action"] == "auth.login" && e["event_outcome"] == "success"
	})
	if loginOK == nil {
		t.Fatal("log auth.login berhasil tidak ditemukan")
	}
	if loginOK["severity"] != "INFO" || loginOK["email"] != "admin@example.com" || loginOK["user_role"] != "admin" {
		t.Fatalf("log login berhasil tidak sesuai: %+v", loginOK)
	}
	if loginOK["user_id"] == nil {
		t.Fatal("log login berhasil harus memuat user_id")
	}
	if trace, _ := loginOK["trace_id"].(string); trace == "" {
		t.Fatal("log login berhasil harus membawa trace_id request")
	}
}

func TestLogKeamananSaatViewerDitolak(t *testing.T) {
	ta := newTestApp(t)
	c := ta.newClient()
	c.mustLogin("viewer@example.com", "password")

	resp := c.submitForm("/equipment", "/equipment", url.Values{})
	assertStatus(t, resp, http.StatusForbidden)

	entries := ta.logs.entries(t)
	denied := findLogEntry(entries, func(e map[string]any) bool {
		return e["event_action"] == "security.access_denied"
	})
	if denied == nil {
		t.Fatal("log security.access_denied tidak ditemukan")
	}
	checks := map[string]any{
		"severity":            "WARNING",
		"level":               "warn",
		"logger":              "security",
		"event_outcome":       "denied",
		"reason":              "admin_role_required",
		"user_role":           "viewer",
		"http_request_method": "POST",
		"http_request_path":   "/equipment",
	}
	for key, want := range checks {
		if denied[key] != want {
			t.Fatalf("field %q = %v, ingin %v", key, denied[key], want)
		}
	}
	if denied["user_id"] == nil {
		t.Fatal("log access_denied harus memuat user_id")
	}

	access := findLogEntry(entries, func(e map[string]any) bool {
		return e["event_action"] == "http.request" && e["http_request_path"] == "/equipment" && e["http_response_status"] == float64(403)
	})
	if access == nil {
		t.Fatal("log akses 403 untuk /equipment tidak ditemukan")
	}
	if access["severity"] != "WARNING" || access["event_outcome"] != "failure" || access["user_role"] != "viewer" {
		t.Fatalf("log akses 403 tidak sesuai: %+v", access)
	}
}

func TestLogPermintaanAPITanpaLogin(t *testing.T) {
	ta := newTestApp(t)
	c := ta.newClient()

	resp := c.do(http.MethodGet, "/api/equipment", nil, map[string]string{
		"Accept":                "application/json",
		"X-Cloud-Trace-Context": "105445aa7843bc8bf206b120001000/1;o=1",
	})
	assertStatus(t, resp, http.StatusUnauthorized)
	if got := resp.header.Get("X-Request-ID"); got != "105445aa7843bc8bf206b120001000" {
		t.Fatalf("X-Request-ID = %q, ingin trace id dari X-Cloud-Trace-Context", got)
	}

	entries := ta.logs.entries(t)
	denied := findLogEntry(entries, func(e map[string]any) bool {
		return e["event_action"] == "security.unauthenticated"
	})
	if denied == nil {
		t.Fatal("log security.unauthenticated tidak ditemukan")
	}
	checks := map[string]any{
		"severity":      "WARNING",
		"event_outcome": "denied",
		"reason":        "unauthenticated",
		"trace_id":      "105445aa7843bc8bf206b120001000",
		"span_id":       "0000000000000001",
	}
	for key, want := range checks {
		if denied[key] != want {
			t.Fatalf("field %q = %v, ingin %v", key, denied[key], want)
		}
	}

	access := findLogEntry(entries, func(e map[string]any) bool {
		return e["event_action"] == "http.request" && e["http_request_path"] == "/api/equipment"
	})
	if access == nil || access["http_response_status"] != float64(401) || access["severity"] != "WARNING" {
		t.Fatalf("log akses 401 tidak sesuai: %+v", access)
	}
}

// ---- Helper ----

func cloneValues(v url.Values) url.Values {
	out := make(url.Values, len(v))
	for k, vals := range v {
		out[k] = append([]string(nil), vals...)
	}
	return out
}
