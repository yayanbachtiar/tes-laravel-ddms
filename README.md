# Katalog Peralatan Kantor — Versi Go

Versi **Go** dari aplikasi katalog peralatan kantor (aplikasi tes seleksi
programmer Laravel) dengan fitur, alur, dan tampilan yang sama. Kode Laravel
berada di branch `main`; versi Rust berada di branch `rust`.

Aplikasi ini menyediakan login dengan dua peran (admin dan viewer),
pengelolaan data peralatan (CRUD), serta endpoint REST API JSON yang dipakai
halaman daftar untuk memuat data.

## Fitur (paritas dengan versi Laravel)

| Ketentuan tes | Implementasi di versi Go |
| --- | --- |
| Login dua peran | Admin dapat menambah, melihat, mengubah, menghapus; viewer hanya melihat |
| Otorisasi di backend | Pemeriksaan peran di middleware `requireAdmin` untuk setiap aksi tulis; viewer selalu mendapat HTTP 403 sebelum validasi berjalan |
| Data peralatan | Kode unik, nama, kategori, status aktif/nonaktif |
| Kategori dari seeder | 4 kategori: Elektronik, Furnitur, Alat Tulis, Peralatan Dapur Kantor |
| Halaman daftar, form tambah, form ubah | Template HTML (`html/template`) + Tailwind CSS (CDN), responsif desktop & ponsel |
| Validasi backend | `validateEquipment` — kode wajib & unik (duplikat ditolak), update tanpa mengganti kode tetap berhasil |
| REST API JSON | `GET /api/equipment`, hanya untuk pengguna terautentikasi; tanpa login ditolak HTTP 401 |
| Daftar memuat data via API | Halaman daftar mengambil data dengan `fetch()` (AJAX) ke endpoint API |
| Pencarian, filter, pagination | Pencarian kode/nama, filter kategori & status, pagination 8 baris per halaman — semuanya via AJAX tanpa reload |
| Pengalaman pengguna | Pesan validasi, pesan sukses (flash), tampilan data kosong, pesan gagal memuat + tombol coba lagi, konfirmasi sebelum menghapus, menu dummy dengan toast "belum tersedia" |

Fitur yang sengaja **tidak** dibuat sesuai ketentuan: registrasi, lupa
password, integrasi API eksternal, dan modul tambahan.

## Teknologi

- **Go 1.24+** (dikembangkan dan diuji dengan Go 1.26), hanya memakai standard library `net/http` dengan pola routing `GET /equipment/{id}/edit`
- **MySQL 8 / MariaDB 10.4+** sebagai database utama (`github.com/go-sql-driver/mysql`); didukung juga **SQLite** (`modernc.org/sqlite`, tanpa CGO) lewat `DB_CONNECTION=sqlite`
- `html/template` dengan file template di-embed ke binary (`embed.FS`) — tidak perlu build frontend, Tailwind CSS dimuat dari CDN
- Sesi login disimpan di tabel `sessions` (cookie `katalog_session`, HttpOnly, SameSite=Lax), token CSRF per sesi, password di-hash dengan bcrypt
- Tes otomatis `go test ./...` memakai SQLite in-memory

## Prasyarat

1. **Go 1.24 atau lebih baru** — cek dengan `go version`.
2. **MySQL** atau **MariaDB** yang berjalan di lokal beserta akses untuk membuat database (atau gunakan mode SQLite tanpa server database).

## Instalasi & Menjalankan

### 1. Masuk ke branch `golang`

```bash
git clone https://github.com/yayanbachtiar/tes-laravel-ddms.git
cd tes-laravel-ddms
git checkout golang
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
```

File `.env` dibaca otomatis saat aplikasi start (variabel environment yang
sudah di-set tetap diutamakan).

### 4. Jalankan aplikasi

```bash
go run .
```

Saat pertama kali jalan, aplikasi otomatis:

- menjalankan migrasi (membuat tabel `users`, `categories`, `equipment`, `sessions` bila belum ada), lalu
- mengisi data awal **hanya jika database masih kosong**: 4 kategori, 2 akun uji, dan 8 peralatan contoh.

Buka <http://localhost:8000>. Anda akan diarahkan ke halaman login, lalu ke
daftar peralatan setelah masuk.

Perintah lain yang tersedia:

```bash
go run . -migrate   # hanya menjalankan migrasi
go run . -seed      # menjalankan seeder (update-or-create, aman diulang)
go run . -fresh     # hapus semua tabel, migrasi ulang, lalu seed
```

Atau lewat Makefile: `make run`, `make test`, `make build`, `make fresh`.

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
go test ./...
```

Tes memakai SQLite in-memory, jadi tidak mengganggu database MySQL Anda.

Tiga tes wajib sesuai ketentuan ada di `app_test.go`:

1. `TestViewerTidakDapatMengubahDataMelaluiBackend` — viewer ditolak (HTTP 403) saat mencoba menambah, membuka form tambah/ubah, mengubah, dan menghapus data lewat request langsung ke backend.
2. `TestPenambahanDenganKodeDuplikatDitolak` — menambah peralatan dengan kode yang sudah dipakai ditolak validasi.
3. `TestPerubahanTanpaMenggantiKodeBerhasilDisimpan` — mengubah data tanpa mengganti kode berhasil tersimpan.

Tes pendukung lain: data seed, login/logout, password salah, CSRF, CRUD admin,
validasi input kosong, update ke kode milik peralatan lain, update ke kategori
tidak valid, redirect login, API menolak tanpa login (401), API mengembalikan
JSON untuk pengguna login, pencarian, filter kategori/status/kombinasi,
pagination, parameter filter tidak valid (422), dan halaman di luar jangkauan.

## Struktur Proyek

```
main.go              # entry point, flag -migrate/-seed/-fresh, HTTP server
config.go            # konfigurasi dari environment + pembaca .env
database.go          # koneksi DB, migrasi, seeder, seluruh query (Store)
models.go            # struct User, Category, Equipment, Session, dll.
auth.go              # sesi, cookie, CSRF, bcrypt, middleware auth/admin
validate.go          # aturan validasi form peralatan
handlers_web.go      # handler halaman web (login, daftar, tambah, ubah, hapus)
handlers_api.go      # handler GET /api/equipment
app.go               # routing, parsing template, render halaman
app_test.go          # tes otomatis (httptest + SQLite in-memory)
templates/
├── layout.html             # layout utama + sidebar + bottom nav + flash
├── login.html              # halaman login
├── equipment_index.html    # daftar peralatan (fetch ke API + filter + modal hapus)
├── equipment_create.html   # halaman tambah
├── equipment_edit.html     # halaman ubah
└── equipment_form.html     # partial form bersama
```

## Catatan

- File `.env` tidak ikut ter-commit; gunakan `.env.example` sebagai acuan.
- Password akun uji hanya untuk penilaian lokal, bukan untuk produksi.
- Aplikasi cukup dijalankan lokal dengan `go run .`.
