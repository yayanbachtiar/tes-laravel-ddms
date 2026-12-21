# Katalog Peralatan Kantor — Versi Rust (Laravel for Rust)

Versi **Rust** dari aplikasi katalog peralatan kantor (aplikasi tes seleksi
programmer Laravel) dengan fitur, alur, dan tampilan yang sama. Kode Laravel
berada di branch `main`; versi Go berada di branch `golang`.

> **Catatan beta:** [Laravel for Rust](https://laravel.com/rust) adalah
> framework resmi Laravel untuk Rust yang saat ini masih berstatus **beta** —
> API dan konfigurasinya dapat berubah sebelum rilis 1.0. Branch `rust` ini
> adalah port fitur aplikasi Laravel ke Rust dengan stack native (axum +
> tokio + sqlx + minijinja), mengikuti konteks Laravel for Rust tanpa
> bergantung pada framework yang masih beta tersebut.

Aplikasi ini menyediakan login dengan dua peran (admin dan viewer),
pengelolaan data peralatan (CRUD), endpoint REST API JSON yang dipakai halaman
daftar, serta **logging terstruktur (JSON)** yang siap dikonsumsi Google Cloud
Logging, Elastic Stack (ELK), maupun Grafana Loki.

## Fitur (paritas dengan versi Laravel)

| Ketentuan tes | Implementasi di versi Rust |
| --- | --- |
| Login dua peran | Admin dapat menambah, melihat, mengubah, menghapus; viewer hanya melihat |
| Otorisasi di backend | Pemeriksaan peran di `require_admin` (middleware handler) untuk setiap aksi tulis; viewer selalu mendapat HTTP 403 sebelum CSRF dan validasi berjalan |
| Data peralatan | Kode unik, nama, kategori, status aktif/nonaktif |
| Kategori dari seeder | 4 kategori: Elektronik, Furnitur, Alat Tulis, Peralatan Dapur Kantor |
| Halaman daftar, form tambah, form ubah | Template HTML (`minijinja`, di-embed ke binary) + Tailwind CSS (CDN), responsif desktop & ponsel |
| Validasi backend | `EquipmentService::validate` — kode wajib & unik (duplikat ditolak), update tanpa mengganti kode tetap berhasil |
| REST API JSON | `GET /api/equipment`, hanya untuk pengguna terautentikasi; tanpa login ditolak HTTP 401 |
| Daftar memuat data via API | Halaman daftar mengambil data dengan `fetch()` (AJAX) ke endpoint API |
| Pencarian, filter, pagination | Pencarian kode/nama, filter kategori & status, pagination 8 baris per halaman — semuanya via AJAX tanpa reload |
| Pengalaman pengguna | Pesan validasi, pesan sukses (flash), tampilan data kosong, pesan gagal memuat + tombol coba lagi, konfirmasi sebelum menghapus, menu dummy dengan toast "belum tersedia" |

Fitur yang sengaja **tidak** dibuat sesuai ketentuan: registrasi, lupa
password, integrasi API eksternal, dan modul tambahan.

## Teknologi

- **Rust** (edition 2024; dikembangkan dan diuji dengan Rust 1.99)
- **axum 0.8** + **tokio** untuk HTTP server
- **sqlx 0.8** dengan driver `Any` (satu jalur kode untuk **MySQL/MariaDB** dan **SQLite**; tanpa kompilasi C)
- **minijinja 2** untuk template HTML yang di-embed ke binary — tidak perlu build frontend, Tailwind CSS dimuat dari CDN
- Sesi login disimpan di tabel `sessions` (cookie `katalog_session`, HttpOnly, SameSite=Lax), token CSRF per sesi, password di-hash dengan bcrypt
- Arsitektur berlapis ala **clean architecture** (domain → usecase → infrastructure/delivery), dirakit manual di `src/main.rs`
- Logging terstruktur JSON satu baris per log (lihat bagian [Logging](#logging))
- Tes otomatis `cargo test` memakai SQLite in-memory

## Arsitektur

Arah dependensi hanya ke dalam: `delivery` dan `infrastructure` boleh
bergantung pada `usecase` dan `domain`; `usecase` hanya bergantung pada
`domain`; `domain` tidak bergantung pada crate/framework apa pun.

```
src/main.rs           → composition root: flag, config, logger, wiring, graceful shutdown
src/
├── domain            → entitas (User, Category, Equipment, Session), error domain,
│                       aturan murni (is_valid_email), dan trait repository
├── usecase           → logika bisnis: AuthService (login/logout), SessionService
│                       (sesi, flash, intended URL), EquipmentService (validasi, CRUD,
│                       pencarian); mendefinisikan port PasswordHasher
├── infrastructure
│   ├── persistence   → implementasi repository SQL (MySQL & SQLite), migrasi, seeder
│   ├── security      → implementasi PasswordHasher dengan bcrypt
│   └── logging       → logger JSON terstruktur + konteks trace request
└── delivery/http     → router, middleware (log akses/trace + panic, sesi, CSRF,
                        otorisasi, method override), handler web & API, template HTML
```

Prinsip yang diterapkan:

- **Dependency inversion** — usecase tidak tahu MySQL/SQLite; ia hanya memanggil
  trait di `src/domain/repository.rs` (`#[async_trait]`). Implementasi SQL ada di
  `infrastructure::persistence` dan dirakit di `src/main.rs`.
- **Domain bebas framework** — tipe `Session` memakai `Option<i64>` /
  `Option<String>`, bukan tipe sqlx; error domain (`UseCaseError`,
  `FieldErrors`) tidak tahu HTTP.
- **Delivery tipis** — handler hanya membaca request, memanggil usecase, dan
  memetakan hasil/error ke HTTP (422 untuk `UseCaseError::Validation`, 404 untuk
  `UseCaseError::NotFound`, 500 untuk error tak terduga).
- **Validasi di usecase** — aturan dan pesan validasi (identik dengan
  `EquipmentRequest` Laravel) berada di `EquipmentService`, bukan di handler.
- **Cross-cutting concern sebagai middleware** — otorisasi admin dicek sebelum
  CSRF/validasi sehingga viewer selalu 403; log akses, trace id, dan penangkapan
  panic (`catch_unwind`) ditangani middleware terluar.

## Logging

Aplikasi menulis **satu baris JSON per log ke stdout** (12-factor). Skema field
sama untuk semua log sehingga bisa langsung dipakai di Google Cloud Logging,
ELK, dan Loki.

### Konfigurasi

| Env | Nilai | Default | Keterangan |
| --- | --- | --- | --- |
| `LOG_LEVEL` | `debug` \| `info` \| `warn` \| `error` | `info` | Log di bawah level ini tidak ditulis |
| `LOG_FORMAT` | `json` \| `text` | `json` | `text` hanya untuk dibaca manusia saat development lokal |
| `APP_ENV` | mis. `development` \| `staging` \| `production` | `development` | Mengisi field `environment` |
| `GOOGLE_CLOUD_PROJECT` | ID proyek GCP (opsional) | — | Bila diisi, log request menambahkan `logging.googleapis.com/trace` dan `logging.googleapis.com/spanId` |

### Skema field

| Field | Tipe | Keterangan |
| --- | --- | --- |
| `timestamp` | string | RFC3339 UTC dengan milidetik, mis. `2026-12-21T04:24:11.123Z` (field khusus Cloud Logging) |
| `severity` | string | `DEBUG` / `INFO` / `WARNING` / `ERROR` (field khusus Cloud Logging) |
| `level` | string | `debug` / `info` / `warn` / `error` (untuk Loki/ELK) |
| `message` | string | Pesan singkat yang mudah dibaca |
| `service`, `service_version`, `environment` | string | Identitas layanan (`katalog-peralatan`, `1.0.0`, `APP_ENV`) |
| `logger` | string | Komponen: `http`, `auth`, `session`, `equipment`, `security`, `database`, `server` |
| `trace_id`, `span_id` | string | Trace/span request (32 & 16 karakter hex) |
| `logging.googleapis.com/trace` | string | `projects/<GOOGLE_CLOUD_PROJECT>/traces/<trace_id>` (hanya bila env di-set) |
| `logging.googleapis.com/spanId` | string | `span_id` (hanya bila env di-set) |
| `event_action` | string | Nama aksi/kejadian, mis. `http.request`, `auth.login`, `equipment.create`, `security.access_denied` |
| `event_outcome` | string | `success`, `failure`, atau `denied` |
| `reason` | string | Alasan mesin saat gagal/ditolak, mis. `invalid_credentials`, `validation_failed`, `admin_role_required`, `csrf_token_mismatch`, `unauthenticated` |
| `http_request_method`, `http_request_path` | string | Method & path request |
| `http_response_status` | number | Status HTTP respons |
| `http_response_latency_ms` | number | Durasi request (milidetik, 2 desimal) |
| `http_response_bytes` | number | Ukuran body respons |
| `client_ip`, `user_agent` | string | IP klien (menghormati `X-Forwarded-For`) dan User-Agent (maks. 512 karakter) |
| `user_id`, `user_role` | number/string | Diisi otomatis bila pengguna login |
| `email` | string | Hanya pada event `auth.login` |
| `equipment_id`, `equipment_code` | number/string | Hanya pada event `equipment.*` |
| `invalid_fields` | string | Nama field yang gagal validasi, dipisah koma (mis. `code,name`) |
| `error_type`, `error_message` | string | Jenis error (`db_error`, `template_error`, `panic`, `server_error`, `fatal`) dan pesannya |

Field yang nilainya kosong tidak ditulis. **Password, token CSRF, cookie sesi,
dan isi form tidak pernah dicatat.**

> Catatan: saat panic terjadi, event `http.panic` mencatat `error_type=panic`
> dan `error_message`; stack trace tetap dicetak runtime Rust ke stderr.

### Event yang dicatat

| `event_action` | Level | Kapan |
| --- | --- | --- |
| `http.request` | info (2xx/3xx), warn (4xx), error (5xx) | Satu baris untuk setiap request selesai |
| `auth.login` | info (berhasil) / warn (gagal) | Login berhasil, kredensial salah, atau validasi gagal |
| `auth.logout` | info | Logout berhasil |
| `equipment.create`, `equipment.update`, `equipment.delete` | info | Perubahan data berhasil, atau ditolak validasi (`event_outcome=failure`) |
| `equipment.list` | info | Parameter query API tidak valid |
| `security.access_denied` | warn | Viewer mencoba aksi admin (403) |
| `security.csrf_failed` | warn | Token CSRF tidak cocok (419) |
| `security.unauthenticated` | warn | Request API tanpa login (401) |
| `server.started`, `server.stopped` | info | Server mulai / berhenti dengan graceful shutdown |
| `database.migrated`, `database.seeded`, `database.refreshed` | info | Migrasi / seeder / `-fresh` selesai |
| `http.panic` | error | Panic tertangkap middleware (`catch_unwind`) |
| `template.render_failed` | error | Template gagal dirender |

### Korelasi trace

Setiap request mendapat `trace_id` dan `span_id`:

1. Header W3C `traceparent: 00-<32 hex>-<16 hex>-01` dipakai bila valid.
2. Selain itu `X-Cloud-Trace-Context: <trace>/<span>;o=1` (format Google Cloud).
3. Selain itu `X-Request-ID` yang berisi 32 karakter hex.
4. Bila tidak ada, dibuat acak (16 byte untuk trace, 8 byte untuk span).

Nilai `trace_id` juga dikembalikan di header respons `X-Request-ID`. Semua log
yang terjadi selama satu request (log akses, `auth.login`, `equipment.create`,
error database, dst.) membawa `trace_id` yang sama sehingga bisa ditelusuri
sebagai satu kesatuan.

Contoh satu baris log akses:

```json
{"client_ip":"127.0.0.1","environment":"production","event_action":"http.request","event_outcome":"success","http_request_method":"GET","http_request_path":"/equipment","http_response_bytes":5120,"http_response_latency_ms":12.34,"http_response_status":200,"level":"info","logger":"http","logging.googleapis.com/spanId":"00f067aa0ba902b7","logging.googleapis.com/trace":"projects/demo-project/traces/4bf92f3577b34da6a3ce929d0e0e4736","message":"http request completed","service":"katalog-peralatan","service_version":"1.0.0","severity":"INFO","span_id":"00f067aa0ba902b7","timestamp":"2026-12-21T04:24:11.123Z","trace_id":"4bf92f3577b34da6a3ce929d0e0e4736","user_agent":"Mozilla/5.0","user_id":1,"user_role":"admin"}
```

### Contoh query

**Google Cloud Logging (Log Explorer)** — JSON dengan `severity`, `message`, dan
`timestamp` otomatis dikenali sebagai structured log:

```
severity>=WARNING
jsonPayload.event_action="security.access_denied"
jsonPayload.event_action="auth.login" AND jsonPayload.event_outcome="failure"
jsonPayload.trace_id="4bf92f3577b34da6a3ce929d0e0e4736"
jsonPayload.http_response_status>=500
```

Set `GOOGLE_CLOUD_PROJECT` (biasanya sudah tersedia di Cloud Run/GCE) agar
`trace:<trace_id>` di Log Explorer langsung terhubung ke Cloud Trace.

**Elastic Stack (Filebeat → Elasticsearch/Kibana)** — aktifkan decode JSON:

```yaml
filebeat.inputs:
  - type: filestream
    id: katalog-peralatan
    paths:
      - /var/log/katalog-peralatan/app.log
    parsers:
      - ndjson:
          target: ""
          add_error_key: true
          overwrite_keys: true
```

Query Kibana (KQL): `event_action: "auth.login" and event_outcome: "failure"`,
`level: "error"`, atau `trace_id: "4bf92f3577b34da6a3ce929d0e0e4736"`.

**Grafana Loki (Promtail → Loki → Grafana)** — karena semua field berada di
level atas JSON, `| json` di LogQL langsung mengekstrak semuanya:

```yaml
scrape_configs:
  - job_name: katalog-peralatan
    static_configs:
      - targets: [localhost]
        labels:
          service: katalog-peralatan
          __path__: /var/log/katalog-peralatan/app.log
    pipeline_stages:
      - json:
          expressions:
            level: level
            logger: logger
      - labels:
          level:
          logger:
```

Contoh LogQL:

```logql
{service="katalog-peralatan"} | json | level="error"
{service="katalog-peralatan"} | json | event_action="auth.login" | event_outcome="failure"
{service="katalog-peralatan"} | json | trace_id="4bf92f3577b34da6a3ce929d0e0e4736"
```

Untuk development lokal, `LOG_FORMAT=text` menghasilkan baris yang mudah
dibaca:

```
2026-12-21T04:24:11.123Z INFO http request completed event_action=http.request http_request_method=GET http_request_path=/login http_response_status=200
```

## Prasyarat

1. **Rust toolchain** (disarankan lewat [rustup](https://rustup.rs)) — cek dengan `cargo --version`.
2. **MySQL** atau **MariaDB** yang berjalan di lokal beserta akses untuk membuat database (atau gunakan mode SQLite tanpa server database).

## Instalasi & Menjalankan

### 1. Masuk ke branch `rust`

```bash
git clone https://github.com/yayanbachtiar/tes-laravel-ddms.git
cd tes-laravel-ddms
git checkout rust
```

### 2. Siapkan database MySQL

```sql
CREATE DATABASE katalog_peralatan;
```

### 3. Siapkan konfigurasi environment

```bash
cp .env.example .env
```

Sesuaikan nilai berikut di `.env` bila perlu:

```dotenv
DB_CONNECTION=mysql
DB_HOST=127.0.0.1
DB_PORT=3306
DB_DATABASE=katalog_peralatan
DB_USERNAME=root
DB_PASSWORD=
LOG_LEVEL=info
LOG_FORMAT=json
```

File `.env` dibaca otomatis saat aplikasi start (variabel environment yang
sudah di-set tetap diutamakan).

### 4. Jalankan aplikasi

```bash
cargo run
```

Build pertama akan mengunduh dan mengompilasi dependensi (perlu koneksi
internet). Setelah itu aplikasi otomatis:

- menjalankan migrasi (membuat tabel `users`, `categories`, `equipment`, `sessions` bila belum ada), lalu
- mengisi data awal **hanya jika database masih kosong**: 4 kategori, 2 akun uji, dan 8 peralatan contoh.

Buka <http://localhost:8000>. Anda akan diarahkan ke halaman login, lalu ke
daftar peralatan setelah masuk. Semua log muncul di stdout dalam format JSON.

Perintah lain yang tersedia:

```bash
cargo run -- -migrate   # hanya menjalankan migrasi
cargo run -- -seed      # menjalankan seeder (update-or-create, aman diulang)
cargo run -- -fresh     # hapus semua tabel, migrasi ulang, lalu seed
```

Atau lewat Makefile: `make run`, `make test`, `make build`, `make fresh`,
`make fmt`, `make check`.

### Mode SQLite (opsional, tanpa MySQL)

```dotenv
DB_CONNECTION=sqlite
DB_DATABASE=katalog.sqlite
```

## Akun Uji

| Peran | Email | Password | Hak akses |
| --- | --- | --- | --- |
| Admin | `admin@example.com` | `password` | Melihat, menambah, mengubah, menghapus peralatan |
| Viewer | `viewer@example.com` | `password` | Hanya melihat daftar peralatan |

## Mencoba REST API

```http
GET /api/equipment
Accept: application/json
```

- Autentikasi memakai **cookie sesi login web** yang sama (login dulu lewat `/login`).
- Request **tanpa login** ditolak **HTTP 401** dengan body JSON
  `{"message":"Unauthenticated."}`.
- Query string opsional:
  - `search` — cari pada kode atau nama (contoh: `?search=laptop`)
  - `category_id` — filter kategori (contoh: `?category_id=1`)
  - `status` — filter status: `aktif` atau `nonaktif`
  - `page` — halaman (default `1`)
  - `per_page` — jumlah per halaman (default `8`, maks `50`)
- Parameter tidak valid (mis. `status=rusak`, `category_id=999`, `per_page=100`)
  ditolak **HTTP 422** dengan `{"message": "...", "errors": {...}}`.
- Respons berisi `data`, `meta` (pagination), dan `summary` (ringkasan hasil filter):

```json
{
  "data": [
    {
      "id": 1,
      "code": "ELK-001",
      "name": "Laptop Lenovo ThinkPad",
      "category": "Elektronik",
      "category_id": 1,
      "status": "aktif"
    }
  ],
  "meta": {
    "current_page": 1,
    "last_page": 1,
    "per_page": 8,
    "total": 1,
    "from": 1,
    "to": 1
  },
  "summary": {
    "total": 1,
    "aktif": 1,
    "nonaktif": 0
  }
}
```

Cara mencoba:

1. **Lewat browser** — login di <http://localhost:8000/login>, lalu buka
   <http://localhost:8000/api/equipment> di tab yang sama.
2. **Tanpa login (membuktikan 401):**

   ```bash
   curl -i -H "Accept: application/json" http://localhost:8000/api/equipment
   ```

3. **Dengan cookie sesi lewat curl:**

   ```bash
   # ambil token CSRF dari halaman login
   curl -s -c cookie.txt http://localhost:8000/login | grep -o 'name="_token" value="[^"]*"'
   # login (ganti <TOKEN> dengan hasil perintah di atas)
   curl -s -b cookie.txt -c cookie.txt -X POST http://localhost:8000/login \
        -d "_token=<TOKEN>&email=admin@example.com&password=password"
   # panggil API dengan cookie sesi
   curl -s -b cookie.txt -H "Accept: application/json" http://localhost:8000/api/equipment
   ```

## Menjalankan Tes Otomatis

```bash
cargo test
```

Tes memakai SQLite in-memory, jadi tidak mengganggu database MySQL Anda.

Tiga tes wajib sesuai ketentuan ada di `src/tests.rs`:

1. `test_viewer_tidak_dapat_mengubah_data_melalui_backend` — viewer ditolak (HTTP 403) saat mencoba menambah, membuka form tambah/ubah, mengubah, dan menghapus data lewat request langsung ke backend.
2. `test_penambahan_dengan_kode_duplikat_ditolak` — menambah peralatan dengan kode yang sudah dipakai ditolak validasi.
3. `test_perubahan_tanpa_mengganti_kode_berhasil_disimpan` — mengubah data tanpa mengganti kode berhasil tersimpan.

Tes pendukung lain: data seed, login/logout, password salah, CSRF, CRUD admin,
validasi input kosong, update ke kode milik peralatan lain, update ke kategori
tidak valid, redirect login, API menolak tanpa login (401), API mengembalikan
JSON untuk pengguna login, pencarian, filter kategori/status/kombinasi,
pagination, parameter filter tidak valid (422), dan halaman di luar jangkauan.

Tes logging:

- `src/infrastructure/logging.rs` (modul `tests`) — format JSON, pemetaan
  severity, filter level, field trace GCP, format text.
- `src/tests.rs` — log akses membawa `trace_id` dari `traceparent` dan header
  `X-Request-ID`; password dan cookie sesi tidak pernah tercatat; event
  `auth.login`, `security.access_denied`, dan `security.unauthenticated`
  tercatat dengan level yang benar.

## Benchmark

Benchmark HTTP end-to-end ada di `benches/benchmark.rs` (target `[[bench]]`
dengan `harness = false` di `Cargo.toml`). Request dikirim lewat router axum
memakai `tower::ServiceExt::oneshot` (router → middleware → handler →
repository → SQLite in-memory), berurutan, tanpa jaringan.

```bash
cargo bench --bench benchmark
# atau
make bench
```

Hasil pada Apple M1 (arm64), Rust 1.99, profil `release` (2000 iterasi per
skenario, 500 untuk `POST /equipment`, median dari 3 run):

| Skenario | mean (µs) | p50 (µs) | p95 (µs) | req/s |
| --- | ---: | ---: | ---: | ---: |
| `GET /login` | 92,7 | 84,7 | 130,4 | 10.787 |
| `GET /equipment` (admin) | 162,7 | 141,5 | 214,2 | 6.146 |
| `GET /api/equipment` | 133,2 | 126,2 | 172,7 | 7.508 |
| `GET /api/equipment?search=laptop&status=aktif` | 167,0 | 146,6 | 227,8 | 5.988 |
| `POST /equipment` (admin) | 235,2 | 214,8 | 339,2 | 4.252 |

Perbandingan tiga versi (PHP/Laravel vs Go vs Rust) untuk skenario yang sama:

![Hasil benchmark PHP vs Go vs Rust](docs/benchmark.png)

| Skenario | PHP mean (µs) | Go mean (µs) | Rust mean (µs) | PHP req/s | Go req/s | Rust req/s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `GET /login` | 966,3 | 36,5 | 92,7 | 1.035 | 27.412 | 10.787 |
| `GET /equipment` (admin) | 2.321,9 | 92,3 | 162,7 | 431 | 10.829 | 6.146 |
| `GET /api/equipment` | 2.760,3 | 87,8 | 133,2 | 362 | 11.396 | 7.508 |
| `GET /api/equipment?search=laptop&status=aktif` | 3.736,5 | 94,5 | 167,0 | 268 | 10.582 | 5.988 |
| `POST /equipment` (admin) | 5.102,6 | 71,9 | 235,2 | 196 | 13.900 | 4.252 |

> Semua versi diukur in-process (tanpa jaringan) dengan SQLite in-memory dan
> sesi database; detail lingkungan serta cara menjalankan versi PHP dan Go
> ada di README branch `main`. Angka dapat berbeda tergantung mesin dan
> kondisi beban.

## Struktur Proyek

```
benches/
└── benchmark.rs                   # benchmark HTTP end-to-end (release)
docs/
└── benchmark.png                  # screenshot hasil benchmark Go vs Rust
src/
├── main.rs                        # composition root: flag, config, logger, wiring, server
├── lib.rs                         # deklarasi modul crate
├── config.rs                      # konfigurasi env + pembaca .env
├── domain/
│   ├── user.rs                    # User, peran, is_admin/is_viewer
│   ├── email.rs                   # is_valid_email
│   ├── category.rs                # Category
│   ├── equipment.rs               # Equipment, filter, API DTO, pagination, summary
│   ├── session.rs                 # Session
│   ├── errors.rs                  # FieldErrors, RepositoryError, UseCaseError
│   └── repository.rs              # trait User/Category/Equipment/Session repository
├── usecase/
│   ├── ports.rs                   # port PasswordHasher
│   ├── session.rs                 # SessionService (sesi, flash, intended URL)
│   ├── auth.rs                    # AuthService (login, logout, event log)
│   └── equipment.rs               # EquipmentService (validasi, CRUD, pencarian)
├── infrastructure/
│   ├── persistence/
│   │   ├── db.rs                  # koneksi MySQL/SQLite, DDL, migrasi, drop, helper query
│   │   ├── user_repository.rs
│   │   ├── category_repository.rs
│   │   ├── equipment_repository.rs
│   │   ├── session_repository.rs
│   │   └── seeder.rs              # data awal idempoten
│   ├── security.rs                # implementasi PasswordHasher (bcrypt)
│   └── logging.rs                 # logger JSON/text + konteks trace request
├── delivery/
│   └── http/
│       ├── mod.rs                 # AppState, Server, router, urutan middleware
│       ├── middleware.rs          # log akses/trace + panic, sesi, auth, CSRF
│       ├── context.rs             # SessionContext, RequestInfo
│       ├── response.rs            # render template, JSON, cookie
│       ├── view.rs                # base_context, helper template
│       ├── templates.rs           # memuat template minijinja yang di-embed
│       ├── auth_handler.rs        # login/logout
│       ├── equipment_handler.rs   # daftar, form, simpan, ubah, hapus
│       ├── api_handler.rs         # GET /api/equipment
│       └── templates/             # layout, login, daftar, form (di-embed)
└── tests.rs                       # tes integrasi + tes logging (tower oneshot + SQLite in-memory)
```

## Catatan

- File `.env` tidak ikut ter-commit; gunakan `.env.example` sebagai acuan.
- Password akun uji hanya untuk penilaian lokal, bukan untuk produksi.
- Aplikasi cukup dijalankan lokal dengan `cargo run`.
- Log ditulis ke stdout; arahkan ke file/collector (Fluent Bit, Filebeat,
  Promtail) sesuai platform yang dipakai.
- Form HTML memakai field `_method=PUT` / `_method=DELETE` (seperti `@method` Laravel); route `PUT /equipment/{id}` dan `DELETE /equipment/{id}` juga tersedia langsung.
