# Katalog Peralatan Kantor

Aplikasi katalog peralatan kantor berbasis **Laravel** dan **MySQL/MariaDB**,
dibuat untuk tes seleksi programmer Laravel. Aplikasi ini menyediakan login
dengan dua peran (admin dan viewer), pengelolaan data peralatan (CRUD), serta
endpoint REST API JSON yang dipakai halaman daftar untuk memuat data.

## Versi Lain: Laravel for Go & Laravel for Rust (Beta)

Selain versi Laravel di branch `main`, repository ini juga punya port aplikasi
yang sama (fitur, alur, validasi, REST API, dan tampilan identik) dalam **Go**
dan **Rust**, masing-masing di branch terpisah:

| Versi | Branch | Teknologi | Dokumentasi |
| --- | --- | --- | --- |
| Laravel (utama) | `main` | PHP 8.3+, Laravel 13, Blade, MySQL/SQLite | README ini |
| Go (Laravel for Go) | `golang` | Go 1.24+, `net/http`, `html/template`, MySQL/SQLite | [README branch `golang`](https://github.com/yayanbachtiar/tes-laravel-ddms/blob/golang/README.md) |
| Rust (Laravel for Rust) | `rust` | Rust edition 2024, axum 0.8, sqlx, minijinja, MySQL/SQLite | [README branch `rust`](https://github.com/yayanbachtiar/tes-laravel-ddms/blob/rust/README.md) |

> **Catatan beta:** [Laravel for Go](https://laravel.com/go/docs/installation)
> dan [Laravel for Rust](https://laravel.com/rust) adalah framework resmi
> Laravel untuk Go dan Rust yang saat ini masih berstatus **beta** — API dan
> konfigurasinya dapat berubah sebelum rilis 1.0. Port di branch `golang` dan
> `rust` mengikuti konteks tersebut dengan stack native masing-masing (Go
> `net/http` + `html/template`; Rust axum + tokio + sqlx + minijinja).

Untuk mencoba versi Go atau Rust:

```bash
git checkout golang   # versi Go
# atau
git checkout rust     # versi Rust
```

Kedua versi tersebut memakai arsitektur berlapis ala clean architecture
(domain → usecase → infrastructure → delivery) dan logging terstruktur JSON
satu baris ke stdout yang siap dikonsumsi Google Cloud Logging (Log Explorer),
ELK, maupun Grafana Loki — detail skema log dan contoh query ada di README
masing-masing branch.

## Benchmark: PHP vs Go vs Rust

Ketiga versi (Laravel di branch `main`, Go di branch `golang`, Rust di branch
`rust`) diuji dengan lima skenario HTTP end-to-end yang sama: request melewati
router → middleware → handler → template/JSON → SQLite in-memory, dikirim
berurutan tanpa beban jaringan. Framework sudah dalam keadaan boot (in-process),
jadi yang diukur adalah overhead penanganan request.

![Hasil benchmark PHP vs Go vs Rust](docs/benchmark.png)

| Skenario | PHP mean (µs) | Go mean (µs) | Rust mean (µs) | PHP req/s | Go req/s | Rust req/s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `GET /login` | 966,3 | 36,5 | 92,7 | 1.035 | 27.412 | 10.787 |
| `GET /equipment` (admin) | 2.321,9 | 92,3 | 162,7 | 431 | 10.829 | 6.146 |
| `GET /api/equipment` | 2.760,3 | 87,8 | 133,2 | 362 | 11.396 | 7.508 |
| `GET /api/equipment?search=laptop&status=aktif` | 3.736,5 | 94,5 | 167,0 | 268 | 10.582 | 5.988 |
| `POST /equipment` (admin) | 5.102,6 | 71,9 | 235,2 | 196 | 13.900 | 4.252 |

- **Lingkungan:** Apple M1 (arm64); PHP 8.6.0 + Laravel 13.47 (2000 iterasi
  per skenario, 500 untuk `POST /equipment`); Go 1.26.5 (`testing.B`,
  `-benchtime=1s`); Rust 1.99 (profil `release`, 2000 iterasi per skenario,
  500 untuk `POST /equipment`). Semua memakai SQLite in-memory dan sesi
  database. Angka adalah median dari 3 run.
- **Lokasi benchmark:** Laravel `benchmarks/benchmark.php` (branch `main`),
  Go `internal/delivery/http/bench_test.go` (branch `golang`), Rust
  `benches/benchmark.rs` (branch `rust`).
- **Cara menjalankan ulang:**

  ```bash
  # branch main (Laravel)
  php benchmarks/benchmark.php
  # branch golang
  go test -run '^$' -bench=. -benchmem ./internal/delivery/http/
  # branch rust
  cargo bench --bench benchmark
  ```

- **Catatan:** pengukuran dilakukan di dalam proses (tanpa server HTTP dan
  jaringan sungguhan). Untuk Laravel, ini setara Laravel Octane (framework
  sudah boot); deployment PHP-FPM klasik masih menambah waktu boot framework
  di setiap request sehingga selisihnya dengan Go/Rust akan lebih besar.
  Angka dapat berbeda tergantung mesin, versi compiler, dan kondisi beban
  (variasi antar-run sekitar 10–25%); fokus benchmark ini membandingkan
  overhead relatif ketiga implementasi pada skenario yang identik, bukan
  angka produksi.

## Fitur

| Ketentuan tes | Implementasi |
| --- | --- |
| Login dua peran | Admin dapat menambah, melihat, mengubah, menghapus; viewer hanya melihat |
| Otorisasi di backend | `EquipmentPolicy` + `Gate::authorize()` di setiap aksi controller, bukan hanya menyembunyikan tombol |
| Data peralatan | Kode unik, nama, kategori, status aktif/nonaktif |
| Kategori dari seeder | `CategorySeeder` (Elektronik, Furnitur, Alat Tulis, Peralatan Dapur Kantor) |
| Halaman daftar, form tambah, form ubah | Blade + Tailwind CSS (CDN), responsif untuk desktop dan ponsel |
| Validasi backend | `EquipmentRequest` (Form Request); kode duplikat ditolak; update tanpa mengganti kode tetap berhasil (`Rule::unique()->ignore()`) |
| REST API JSON | `GET /api/equipment`, hanya untuk pengguna terautentikasi; tanpa login ditolak HTTP 401 |
| Daftar memuat data via API | Halaman daftar mengambil data dengan `fetch()` (AJAX) ke endpoint API di atas |
| Pencarian, filter, pagination | Pencarian kode/nama, filter kategori & status, pagination 8 baris per halaman — semuanya via AJAX tanpa reload halaman |
| Pengalaman pengguna | Pesan validasi, pesan sukses, tampilan data kosong, pesan gagal memuat + tombol coba lagi, konfirmasi sebelum menghapus |

Fitur yang sengaja **tidak** dibuat sesuai ketentuan: registrasi, lupa
password, integrasi API eksternal, dan modul tambahan.

## Teknologi

- PHP 8.3 atau lebih baru (dikembangkan dan diuji dengan PHP 8.4)
- Laravel 13
- MySQL 8 / MariaDB 10.4+ (database utama)
- Blade + Tailwind CSS via CDN (tidak perlu build npm)
- PHPUnit (tes otomatis, memakai SQLite in-memory)

## Prasyarat

Pastikan sudah terpasang di komputer Anda:

1. **PHP >= 8.3** beserta ekstensi umum Laravel (`pdo_mysql`, `mbstring`,
   `xml`, `curl`, `zip`, `bcmath`, `intl`). Cek dengan `php -v`.
2. **Composer** versi 2. Cek dengan `composer --version`.
3. **MySQL** atau **MariaDB** yang berjalan di lokal (misalnya lewat
   XAMPP/Laragon/Docker/instalasi native), beserta akses untuk membuat
   database.

## Instalasi

### 1. Clone repository dan masuk ke folder proyek

```bash
git clone https://github.com/yayanbachtiar/tes-laravel-ddms.git tes-laravel-ddms
cd tes-laravel-ddms
```

### 2. Install dependensi PHP

```bash
composer install
```

### 3. Salin file konfigurasi environment

```bash
cp .env.example .env
php artisan key:generate
```

Di Windows (PowerShell/CMD) gunakan `copy .env.example .env`.

### 4. Siapkan database MySQL/MariaDB

Buat database kosong, contoh lewat MySQL client:

```sql
CREATE DATABASE katalog_peralatan;
```

Lalu sesuaikan nilai berikut di file `.env` dengan konfigurasi database Anda:

```dotenv
DB_CONNECTION=mysql
DB_HOST=127.0.0.1
DB_PORT=3306
DB_DATABASE=katalog_peralatan
DB_USERNAME=root
DB_PASSWORD=
```

Isi `DB_PASSWORD` bila user database Anda memakai password.

### 5. Jalankan migration dan seeder

```bash
php artisan migrate --seed
```

Perintah ini membuat tabel (`users`, `categories`, `equipment`, dan tabel
bawaan Laravel) lalu mengisi:

- 4 kategori peralatan,
- akun uji admin dan viewer,
- 8 data peralatan contoh.

Untuk mengulang dari awal (menghapus semua data lalu seed ulang):

```bash
php artisan migrate:fresh --seed
```

### 6. Jalankan aplikasi

```bash
php artisan serve
```

Buka <http://localhost:8000> di browser. Anda akan diarahkan ke halaman
login, lalu ke daftar peralatan setelah masuk.

> Tidak ada langkah build frontend: tampilan memakai Tailwind CSS dari CDN,
> jadi `npm install` tidak diperlukan. Koneksi internet diperlukan agar
> file CSS dari CDN termuat.

## Akun Uji

Akun berikut dibuat oleh seeder khusus untuk keperluan penilaian:

| Peran | Email | Password | Hak akses |
| --- | --- | --- | --- |
| Admin | `admin@example.com` | `password` | Melihat, menambah, mengubah, menghapus peralatan |
| Viewer | `viewer@example.com` | `password` | Hanya melihat daftar peralatan |

## Mencoba REST API

Endpoint daftar peralatan:

```http
GET /api/equipment
Accept: application/json
```

- Autentikasi memakai **session login web** yang sama (cookie session).
- Request **tanpa login** ditolak dengan **HTTP 401** dan body JSON
  `{"message":"Unauthenticated."}`.
- Query string opsional:
  - `search` — cari pada kode atau nama (contoh: `?search=laptop`)
  - `category_id` — filter kategori (contoh: `?category_id=1`)
  - `status` — filter status: `aktif` atau `nonaktif`
  - `page` — halaman (default `1`)
  - `per_page` — jumlah per halaman (default `8`, maks `50`)
- Request dengan session login (admin maupun viewer) mengembalikan JSON
  berisi `data`, `meta` (pagination), dan `summary` (ringkasan hasil filter):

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

Cara mencobanya:

1. **Lewat browser** — login dulu di <http://localhost:8000/login>, lalu buka
   <http://localhost:8000/api/equipment> di tab yang sama. JSON akan tampil
   karena cookie session ikut terkirim.
2. **Tanpa login (membuktikan 401):**

   ```bash
   curl -i -H "Accept: application/json" http://localhost:8000/api/equipment
   ```

3. **Dengan cookie session lewat curl** — ambil cookie dari browser setelah
   login (DevTools → Application → Cookies), lalu ganti nama cookie sesuai
   yang terlihat di browser (default: `katalog-peralatan-kantor-session`,
   berasal dari `APP_NAME`):

   ```bash
   curl -H "Accept: application/json" \
        -b "katalog-peralatan-kantor-session=<nilai-cookie-session>" \
        http://localhost:8000/api/equipment
   ```

Halaman daftar peralatan (`/equipment`) memuat datanya melalui request HTTP
`fetch()` ke endpoint ini, lengkap dengan status memuat, data kosong, dan
gagal memuat.

## Menjalankan Tes Otomatis

```bash
php artisan test
```

Tes memakai SQLite in-memory (diatur di `phpunit.xml`), jadi tidak
mengganggu database MySQL Anda dan tidak butuh konfigurasi tambahan.

Tiga tes wajib sesuai ketentuan ada di `tests/Feature/EquipmentTest.php`:

1. `test_viewer_tidak_dapat_mengubah_data_melalui_backend` — viewer ditolak
   (HTTP 403) saat mencoba menambah, membuka form tambah/ubah, mengubah, dan
   menghapus data lewat request langsung ke backend.
2. `test_penambahan_dengan_kode_duplikat_ditolak` — menambah peralatan
   dengan kode yang sudah dipakai ditolak validasi.
3. `test_perubahan_tanpa_mengganti_kode_berhasil_disimpan` — mengubah data
   tanpa mengganti kode berhasil tersimpan.

Tes pendukung lain: CRUD admin, validasi input kosong, update ke kode milik
peralatan lain ditolak, redirect login, API menolak tanpa login (401), API
mengembalikan JSON untuk pengguna login, serta login/logout.

### Benchmark

```bash
php benchmarks/benchmark.php
# atau
make bench
```

Menjalankan benchmark HTTP in-process untuk lima skenario utama (SQLite
in-memory, sesi database). Hasil dan perbandingannya dengan versi Go dan Rust
ada di bagian "Benchmark: PHP vs Go vs Rust" di atas.

## Struktur Proyek (bagian penting)

```
app/
├── Http/
│   ├── Controllers/
│   │   ├── Auth/LoginController.php      # login & logout
│   │   ├── EquipmentController.php       # CRUD peralatan (web)
│   │   └── Api/EquipmentController.php   # endpoint JSON daftar peralatan
│   ├── Middleware/
│   │   └── EnsureApiAuthenticated.php    # API tanpa login -> HTTP 401
│   └── Requests/
│       └── EquipmentRequest.php          # validasi backend (kode unik, dll.)
├── Models/
│   ├── Category.php                      # hasMany Equipment
│   ├── Equipment.php                     # belongsTo Category
│   └── User.php                          # peran admin/viewer
└── Policies/
    └── EquipmentPolicy.php               # otorisasi backend per peran

database/
├── migrations/                           # users(+role), categories, equipment
├── factories/                            # factory untuk tes
└── seeders/                              # kategori, akun uji, peralatan contoh

resources/views/
├── layouts/app.blade.php                 # layout utama + header + flash message
├── auth/login.blade.php                  # halaman login
└── equipment/
    ├── index.blade.php                   # daftar (fetch ke API)
    ├── create.blade.php                  # form tambah
    ├── edit.blade.php                    # form ubah
    └── _form.blade.php                   # partial form bersama

routes/web.php                            # route web + endpoint /api/equipment
tests/Feature/                            # tes otomatis (PHPUnit)
benchmarks/benchmark.php                  # benchmark HTTP in-process (SQLite in-memory)
docs/benchmark.png                        # screenshot hasil benchmark PHP vs Go vs Rust
```

## Catatan

- File `.env` tidak ikut ter-commit; gunakan `.env.example` sebagai acuan.
- Password akun uji di atas hanya untuk penilaian lokal, bukan untuk
  produksi.
- Aplikasi cukup dijalankan di komputer lokal dengan `php artisan serve`;
  tidak memerlukan hosting.
