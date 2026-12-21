# =============================================================================
# Katalog Peralatan Kantor - Makefile for local development
#
# Mode host (butuh PHP 8.3+ dan Composer terpasang di mesin):
#   make setup     siapkan .env, dependency, APP_KEY, database, migrate + seed
#   make serve     jalankan server di http://127.0.0.1:8000
#   make test      jalankan PHPUnit
#
# Mode Docker (cukup Docker, tanpa install PHP/MySQL di host):
#   make docker-setup   build image dev, siapkan .env, dependency, migrate + seed
#   make docker-up      jalankan app + MySQL di background
#   make docker-test    jalankan PHPUnit di container (SQLite in-memory)
#   make docker-down    hentikan container
#
# Semua target: make help
# =============================================================================

SHELL := /bin/bash
.DEFAULT_GOAL := help

PHP      ?= php
COMPOSER ?= composer
HOST     ?= 127.0.0.1
PORT     ?= 8000
ARGS     ?=
FILTER   ?=

ARTISAN  := $(PHP) artisan
DC       := docker compose -f compose.dev.yaml

# --- Guards ------------------------------------------------------------------
define check_php
	@command -v $(PHP) >/dev/null 2>&1 || { \
		echo "PHP ('$(PHP)') tidak ditemukan."; \
		echo "  Opsi 1 (host)  : brew install php composer"; \
		echo "  Opsi 2 (Docker): make docker-setup && make docker-up"; \
		exit 1; }
endef

define check_vendor
	@test -f vendor/autoload.php || { \
		echo "Dependency belum terpasang (vendor/ tidak ada)."; \
		echo "  Host  : make setup"; \
		echo "  Docker: make docker-setup"; \
		exit 1; }
endef

.PHONY: help setup env install key db-create migrate seed fresh serve dev test bench \
        tinker routes format lint cache-clear logs db-shell \
        docker-build docker-setup docker-up docker-down docker-reset docker-logs \
        docker-test docker-migrate docker-seed docker-fresh docker-artisan docker-db

##@ Umum
help: ## Tampilkan daftar target
	@awk 'BEGIN {FS = ":.*## "} \
		/^##@/ { printf "\n\033[1m%s\033[0m\n", substr($$0, 5) } \
		/^[a-zA-Z0-9_-]+:.*## / { printf "  \033[36m%-18s\033[0m %s\n", $$1, $$2 }' $(MAKEFILE_LIST)

##@ Host (PHP + MySQL lokal)
env: ## Buat .env dari .env.example jika belum ada
	@if [ -f .env ]; then echo ".env sudah ada"; else cp .env.example .env && echo ".env dibuat dari .env.example"; fi

install: ## Install dependency PHP (composer install)
	$(check_php)
	@command -v $(COMPOSER) >/dev/null 2>&1 || { echo "Composer tidak ditemukan. Install: brew install composer"; exit 1; }
	$(COMPOSER) install

key: env ## Generate APP_KEY jika belum diisi
	$(check_php)
	$(check_vendor)
	@grep -Eq '^APP_KEY=.+' .env || $(ARTISAN) key:generate

db-create: env ## Buat database MySQL sesuai isi .env jika belum ada
	@set -a; source ./.env; set +a; \
		DB_HOST="$${DB_HOST:-127.0.0.1}"; DB_PORT="$${DB_PORT:-3306}"; \
		DB_DATABASE="$${DB_DATABASE:-katalog_peralatan}"; DB_USERNAME="$${DB_USERNAME:-root}"; \
		MYSQL_ARGS=(-h "$$DB_HOST" -P "$$DB_PORT" -u "$$DB_USERNAME"); \
		if [ -n "$${DB_PASSWORD:-}" ]; then MYSQL_ARGS=("$${MYSQL_ARGS[@]}" -p"$${DB_PASSWORD}"); fi; \
		OUT=$$(mysql "$${MYSQL_ARGS[@]}" \
			-e "CREATE DATABASE IF NOT EXISTS \`$$DB_DATABASE\` CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;" 2>&1) \
		&& echo "Database '$$DB_DATABASE' siap" || { \
			if grep -qE "mysql_native_password|Authentication plugin" <<<"$$OUT" && command -v $(PHP) >/dev/null 2>&1; then \
				echo "Client mysql lokal tidak mendukung plugin autentikasi server; mencoba lewat PHP PDO..."; \
				DB_HOST="$$DB_HOST" DB_PORT="$$DB_PORT" DB_DATABASE="$$DB_DATABASE" \
				DB_USERNAME="$$DB_USERNAME" DB_PASSWORD="$${DB_PASSWORD:-}" \
				MYSQL_ATTR_SSL_CA="$${MYSQL_ATTR_SSL_CA:-}" \
				$(PHP) scripts/db-create.php; \
			else \
				echo "$$OUT" >&2; \
				if grep -q "Missing user name prefix" <<<"$$OUT"; then \
					echo "" >&2; \
					echo "Hint: DB_HOST '$$DB_HOST' adalah TiDB Cloud, username harus '<prefix>.root'." >&2; \
					echo "  Ambil prefix di TiDB Cloud Console > Connect > User name (contoh: 3Kx9aBc.root)," >&2; \
					echo "  lalu isi DB_USERNAME dan DB_PASSWORD di .env." >&2; \
					echo "  Atau pakai MySQL lokal: DB_HOST=127.0.0.1 DB_PORT=3306 DB_USERNAME=root DB_PASSWORD=" >&2; \
				fi; \
				exit 1; \
			fi; }

migrate: ## Jalankan migrasi database
	$(check_php)
	$(check_vendor)
	$(ARTISAN) migrate

seed: ## Jalankan database seeder
	$(check_php)
	$(check_vendor)
	$(ARTISAN) db:seed

fresh: ## Hapus semua tabel lalu migrasi + seed ulang (DESTRUKTIF)
	$(check_php)
	$(check_vendor)
	$(ARTISAN) migrate:fresh --seed

setup: env install key db-create ## Setup awal di host: .env, dependency, APP_KEY, DB, migrate + seed
	$(check_php)
	$(check_vendor)
	$(ARTISAN) migrate --seed
	@echo ""
	@echo "Setup selesai. Jalankan: make serve"
	@echo "Login: admin@example.com / password (admin) | viewer@example.com / password (viewer)"

serve: env key ## Jalankan server development (HOST=127.0.0.1 PORT=8000)
	$(check_php)
	$(check_vendor)
	$(ARTISAN) serve --host=$(HOST) --port=$(PORT)

dev: serve ## Alias untuk serve

test: ## Jalankan test suite PHPUnit (SQLite in-memory)
	$(check_php)
	$(check_vendor)
	$(ARTISAN) test $(if $(FILTER),--filter=$(FILTER),)

bench: ## Jalankan benchmark HTTP in-process (SQLite in-memory)
	$(check_php)
	$(check_vendor)
	$(PHP) benchmarks/benchmark.php

tinker: ## Buka Laravel Tinker
	$(check_php)
	$(check_vendor)
	$(ARTISAN) tinker

routes: ## Tampilkan daftar route
	$(check_php)
	$(check_vendor)
	$(ARTISAN) route:list

format: ## Rapikan format kode dengan Laravel Pint
	$(check_php)
	$(check_vendor)
	vendor/bin/pint

lint: ## Cek format kode tanpa mengubah file (Pint --test)
	$(check_php)
	$(check_vendor)
	vendor/bin/pint --test

cache-clear: ## Bersihkan cache config/route/view/application
	$(check_php)
	$(check_vendor)
	$(ARTISAN) optimize:clear

logs: ## Ikuti log Laravel (storage/logs/laravel.log)
	@tail -F storage/logs/laravel.log

db-shell: env ## Buka MySQL client sesuai isi .env
	@set -a; source ./.env; set +a; \
		DB_HOST="$${DB_HOST:-127.0.0.1}"; DB_PORT="$${DB_PORT:-3306}"; \
		DB_DATABASE="$${DB_DATABASE:-katalog_peralatan}"; DB_USERNAME="$${DB_USERNAME:-root}"; \
		MYSQL_ARGS=(-h "$$DB_HOST" -P "$$DB_PORT" -u "$$DB_USERNAME"); \
		if [ -n "$${DB_PASSWORD:-}" ]; then MYSQL_ARGS=("$${MYSQL_ARGS[@]}" -p"$${DB_PASSWORD}"); fi; \
		if mysql "$${MYSQL_ARGS[@]}" -e "SELECT 1" >/dev/null 2>&1; then \
			exec mysql "$${MYSQL_ARGS[@]}" "$$DB_DATABASE"; \
		elif command -v docker >/dev/null 2>&1; then \
			echo "Client mysql lokal tidak kompatibel dengan server; membuka shell via container mysql:8.0 (TLS)..." >&2; \
			exec docker run --rm -it -e MYSQL_PWD="$${DB_PASSWORD:-}" mysql:8.0 \
				mysql -h "$$DB_HOST" -P "$$DB_PORT" -u "$$DB_USERNAME" --ssl-mode=REQUIRED "$$DB_DATABASE"; \
		else \
			echo "Tidak bisa membuka shell: client mysql lokal gagal dan docker tidak tersedia." >&2; \
			exit 1; \
		fi

##@ Docker (tanpa PHP/MySQL di host)
docker-build: ## Build image development (Dockerfile target "dev")
	$(DC) build

docker-setup: ## Setup awal Docker: .env, build, MySQL, composer install, APP_KEY, migrate + seed
	@if [ -f .env ]; then echo ".env sudah ada"; else cp .env.example .env && echo ".env dibuat dari .env.example"; fi
	$(DC) build
	$(DC) up -d db
	@echo "Menunggu MySQL siap..."
	@until $(DC) exec -T db mysqladmin ping -h 127.0.0.1 -uroot -proot --silent >/dev/null 2>&1; do sleep 2; done
	$(DC) run --rm app composer install
	@$(DC) run --rm app sh -c 'grep -Eq "^APP_KEY=.+" .env || php artisan key:generate'
	$(DC) run --rm app php artisan migrate --seed
	@echo ""
	@echo "Setup Docker selesai. Jalankan: make docker-up (http://localhost:$(PORT))"

docker-up: ## Jalankan app + MySQL di background (http://localhost:8000)
	$(DC) up -d
	@echo "App : http://localhost:$(PORT)"
	@echo "Logs: make docker-logs"

docker-down: ## Hentikan container Docker (volume database tetap disimpan)
	$(DC) down

docker-reset: ## Hentikan container dan hapus volume database dev (DESTRUKTIF)
	$(DC) down -v

docker-logs: ## Ikuti log container app + db
	$(DC) logs -f

docker-test: ## Jalankan PHPUnit di container (SQLite in-memory)
	$(DC) run --rm app php artisan test $(if $(FILTER),--filter=$(FILTER),)

docker-migrate: ## Jalankan migrasi di container
	$(DC) run --rm app php artisan migrate

docker-seed: ## Jalankan seeder di container
	$(DC) run --rm app php artisan db:seed

docker-fresh: ## migrate:fresh --seed di container (DESTRUKTIF)
	$(DC) run --rm app php artisan migrate:fresh --seed

docker-artisan: ## Jalankan perintah artisan di container (ARGS="route:list")
	$(DC) run --rm app php artisan $(ARGS)

docker-db: ## Buka MySQL client di container db
	$(DC) exec db mysql -ukatalog_app -pkatalog_dev_password katalog_peralatan
