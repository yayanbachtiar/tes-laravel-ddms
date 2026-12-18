# Deployment Strategy — Google Cloud Platform

**Application:** Katalog Peralatan Kantor (Laravel 13, PHP 8.4, MySQL)
**Target platform:** Google Cloud Platform — Cloud Run + Cloud SQL + Secret Manager + Cloud Build
**Status:** Baseline deployment strategy for this repository

---

## 1. Overview & Objectives

This document describes how the application is built, released, configured, secured,
observed, and rolled back on Google Cloud Platform (GCP).

The application is a small, session-authenticated Laravel monolith with a MySQL
database. The strategy therefore optimises for:

| Objective | How it is achieved |
| --- | --- |
| **Simple operations** | One container, one managed database, no Kubernetes or VM fleet |
| **Zero-downtime releases** | Cloud Run revisions + startup probe on `/up`; traffic shifts only after the new revision is healthy |
| **No secrets in code or images** | `APP_KEY`, `DB_PASSWORD` (and optional `MAIL_PASSWORD`) live in Secret Manager and are injected at runtime |
| **Repeatable, auditable releases** | Declarative `cloudbuild.yaml` pipeline triggered from Git; tests gate every deploy |
| **Low cost at low traffic** | Cloud Run scales to zero (`_MIN_INSTANCES=0` default); Cloud SQL smallest tier for non-production |
| **Safe database changes** | Migrations run as a Cloud Run Job **before** the new revision receives traffic |
| **Fast recovery** | Roll back by shifting 100% of traffic to the previous Cloud Run revision |

**Non-goals for this baseline:** multi-region active/active, Kubernetes (GKE),
blue/green with a separate production stack, and CI/CD of frontend assets
(the UI currently loads Tailwind from a CDN — see [Risks](#13-risks-limitations--roadmap)).

---

## 2. Target Architecture

```mermaid
flowchart LR
    dev[Developer] -->|git push / PR| gh[GitHub repository]
    gh -->|trigger on main| cb[Cloud Build]
    cb -->|1. run PHPUnit| test[Test stage]
    test -->|2. build runtime image| ar[(Artifact Registry<br/>Docker repo)]
    ar -->|3. deploy revision| cr[Cloud Run<br/>katalog-app :8080]
    cb -->|4. deploy + execute| job[Cloud Run Job<br/>katalog-app-migrate]
    cr -->|Unix socket /cloudsql| sql[(Cloud SQL<br/>MySQL 8.0)]
    job -->|Unix socket /cloudsql| sql
    sm[(Secret Manager<br/>app-key, db-password)] -.->|secretAccessor| cr
    sm -.->|secretAccessor| job
    cr -->|stdout/stderr| log[Cloud Logging &<br/>Monitoring]
    users[Users] -->|HTTPS| cr
```

### 2.1 Components

| Component | GCP product | Purpose / configuration |
| --- | --- | --- |
| Compute | **Cloud Run** (managed, `katalog-app`) | Runs the container image; 1 vCPU / 512 MiB, concurrency 40, 0–10 instances, public HTTPS endpoint, port 8080 |
| Database | **Cloud SQL for MySQL 8.0** (`katalog-mysql`) | Managed MySQL in the same region; database `katalog_peralatan`, user `katalog_app`; automated backups + point-in-time recovery |
| DB connectivity | **Cloud SQL connector** (built into Cloud Run) | Cloud Run mounts the Unix socket at `/cloudsql/<project>:<region>:<instance>`; no public database port is exposed to the app |
| Secrets | **Secret Manager** | Stores `APP_KEY`, `DB_PASSWORD` (and `MAIL_PASSWORD` when SMTP is enabled); per-secret IAM access |
| Image registry | **Artifact Registry** (Docker, `katalog`) | Stores immutable images tagged with the Cloud Build ID |
| CI/CD | **Cloud Build** | `cloudbuild.yaml`: tests → build → push → migrate → deploy |
| Runtime identity | **Service account** `katalog-run-sa@<project>.iam.gserviceaccount.com` | Used by both the Cloud Run service and the migration job; least-privilege roles |
| Config | **Cloud Run env vars** (`deploy/env.production.yaml`) + **Secret Manager** | Non-sensitive config in the env file; sensitive values as secret-backed env vars |
| Observability | **Cloud Logging / Monitoring / Error Reporting** | Container logs go to stderr; uptime check on `/up`; alerts on 5xx, failed jobs, DB health |

### 2.2 Request flow

1. User opens the Cloud Run HTTPS URL (or a custom domain mapped to the service).
2. Google Front End terminates TLS and forwards the request to the container on port `8080`.
3. nginx serves static files from `public/` and forwards PHP requests to php-fpm on `127.0.0.1:9000`.
4. Laravel handles the request. Sessions, cache, and queue metadata are stored in MySQL (database drivers), so any Cloud Run instance can serve any request.
5. The database connection goes through the Cloud SQL Unix socket mounted by Cloud Run; credentials come from Secret Manager via environment variables.
6. Logs are written to stderr and appear in Cloud Logging.

### 2.3 Key design decisions

| Decision | Rationale |
| --- | --- |
| Cloud Run instead of GKE / Compute Engine | No cluster to operate; built-in HTTPS, autoscaling, revisions and traffic splitting; pay-per-use |
| nginx + php-fpm + supervisord in one container | Standard, predictable Laravel runtime; PHP-FPM gives real process management (unlike `artisan serve`) |
| Laravel caches built at container start, not image build | `config:cache` freezes `env()` values; building it at image build time would bake in empty secrets. The entrypoint builds caches after Cloud Run injects env vars and secrets |
| Migration as a Cloud Run Job | Runs once per release with the new image, completes before traffic shifts, and does not require a shell inside a running instance |
| Non-secret config in `deploy/env.production.yaml` | Reviewable in Git, no secret sprawl; only sensitive values need Secret Manager versioning and auditing |
| Sessions/cache in Cloud SQL | Cloud Run instances are stateless and ephemeral; the existing `database` drivers already work across instances |
| Image tag = `BUILD_ID` | Unique and immutable for every build, available for both triggered and manual builds (unlike `SHORT_SHA`, which is only populated for triggered builds) |

---

## 3. Environments & Configuration

### 3.1 Environments

| Environment | Where it runs | Database | Secrets prefix | Trigger |
| --- | --- | --- | --- | --- |
| **Local** | Developer machine (`php artisan serve` or Docker) | Local MySQL / SQLite for tests | `.env` (git-ignored) | n/a |
| **Production** | GCP project, Cloud Run `katalog-app` | Cloud SQL `katalog-mysql` | `katalog-prod` | Push to `main` |
| **Staging (recommended)** | Separate GCP project (or same project with different names) | Separate Cloud SQL instance | `katalog-stg` | Push to `develop` / release branch |

> Recommendation: use a **separate GCP project per environment**. It gives
> independent IAM, billing, quotas, and blast radius. If staging shares a
> project, run `scripts/bootstrap-gcp.sh` with different `SA_NAME`, `AR_REPO`,
> `DB_INSTANCE`, and `SECRET_PREFIX` values and deploy with different
> `_SERVICE_NAME` / `_DB_INSTANCE` / `_SECRET_PREFIX` substitutions.

### 3.2 Configuration split

Configuration follows the twelve-factor principle: everything that differs
between environments is injected as environment variables; nothing is baked
into the image.

**A. Non-sensitive runtime configuration — `deploy/env.production.yaml`**

Passed to Cloud Run via `gcloud run deploy --env-vars-file` (and to the
migration job). `cloudbuild.yaml` renders a copy into `/workspace/runtime-env.yaml`
and replaces the placeholder `__CLOUD_SQL_CONNECTION__` with
`<project-id>:<region>:<instance>`.

**B. Secrets — Secret Manager**

Injected via `--set-secrets` as environment variables. Cloud Build never reads
the secret values; only the Cloud Run runtime service account can access them.

| Env var | Source | Notes |
| --- | --- | --- |
| `APP_KEY` | Secret `<prefix>-app-key` | Laravel encryption key (`base64:` + 32 random bytes). Required |
| `DB_PASSWORD` | Secret `<prefix>-db-password` | Password of Cloud SQL user `katalog_app`. Required |
| `MAIL_PASSWORD` | Secret `<prefix>-mail-password` | Optional, only when `MAIL_MAILER=smtp` is enabled |

**C. Runtime env vars in `deploy/env.production.yaml`**

| Variable | Value | Notes |
| --- | --- | --- |
| `APP_NAME` | `Katalog Peralatan Kantor` | Display name |
| `APP_ENV` | `production` | Enables production mode; required for `migrate --force` |
| `APP_DEBUG` | `false` | Never expose stack traces in production |
| `APP_URL` | `https://katalog.example.com` | **Change** after first deploy to the Cloud Run URL or custom domain |
| `APP_LOCALE` / `APP_FALLBACK_LOCALE` / `APP_FAKER_LOCALE` | `id` / `en` / `id_ID` | Indonesian UI |
| `LOG_CHANNEL` / `LOG_LEVEL` | `stderr` / `warning` | Logs go to Cloud Logging |
| `DB_CONNECTION` | `mysql` | |
| `DB_SOCKET` | `/cloudsql/__CLOUD_SQL_CONNECTION__` | Rendered to the real Cloud SQL socket path at build time |
| `DB_HOST` / `DB_PORT` | `localhost` / `3306` | Ignored when `DB_SOCKET` is set |
| `DB_DATABASE` / `DB_USERNAME` | `katalog_peralatan` / `katalog_app` | Must match `scripts/bootstrap-gcp.sh` |
| `SESSION_DRIVER` | `database` | Shared across instances; requires the `sessions` table |
| `SESSION_SECURE_COOKIE` | `true` | Cookies only over HTTPS |
| `CACHE_STORE` / `QUEUE_CONNECTION` | `database` | Uses existing Laravel tables in Cloud SQL |
| `MAIL_MAILER` | `log` | No email sending in the current app |

> When a value becomes sensitive (for example an API key for a new
> integration), add it to Secret Manager and to the `--set-secrets` flag in
> `cloudbuild.yaml` — do not add it to `deploy/env.production.yaml`.

---

## 4. Container Image

### 4.1 Dockerfile stages

`Dockerfile` is a multi-stage build based on `php:8.4-fpm-alpine`:

| Stage | Purpose | Key details |
| --- | --- | --- |
| `base` | Shared PHP runtime | Installs `bcmath`, `intl`, `opcache`, `pcntl`, `pdo_mysql`, `zip`; copies Composer binary |
| `composer-deps` | Production `vendor/` | `composer install --no-dev --no-scripts --no-autoloader` (layer cached on `composer.lock`) |
| `test` | CI test runner | Installs dev dependencies, copies source, runs `php artisan test` (SQLite in-memory per `phpunit.xml`) |
| `runtime` | Final image | Adds nginx + supervisor, copies app + prod `vendor/`, runs `composer dump-autoload --no-dev --optimize --classmap-authoritative`, removes Composer, fixes permissions, exposes port 8080 |

**Why tests run inside the Docker build:** `cloudbuild.yaml` runs
`docker build --target=test .` as the first step. If any test fails, the build
fails before an image is pushed or deployed, and the test environment matches
the production base image.

### 4.2 Runtime process model

`docker/entrypoint.sh` starts on container boot:

1. Verifies `APP_KEY` and `DB_PASSWORD` are present — the container exits
   immediately if Secret Manager values were not injected (fail fast, Cloud Run
   keeps the previous healthy revision).
2. Creates writable `storage/` and `bootstrap/cache` directories.
3. Runs `php artisan config:cache`, `route:cache`, `view:cache` **at runtime**
   so cached configuration contains the real env/secret values.
4. Fixes ownership and `exec`s supervisord, which runs:
   - `php-fpm -F` (pool `www`, listens on `127.0.0.1:9000`, `clear_env = no`,
     dynamic `pm.max_children = 10`)
   - `nginx -g "daemon off;"` (listens on `0.0.0.0:8080`, document root
     `/var/www/html/public`)

`docker/php/production.ini` disables `expose_php`/`display_errors`, caps memory
at 256M, sends PHP errors to stderr, and enables OPcache with
`validate_timestamps=0` (the image is immutable; a new revision refreshes code).

### 4.3 Health checks

| Probe | Path | Behaviour |
| --- | --- | --- |
| Cloud Run startup probe | `GET /up` on port 8080 | Laravel's built-in health route. Traffic is not routed until it returns 200. Configured with `initialDelaySeconds=5`, `periodSeconds=5`, `failureThreshold=12` (~65 s budget for cache warm-up) |
| Cloud Run liveness probe | `GET /up` on port 8080 | Restarts an unhealthy instance (`periodSeconds=30`, `failureThreshold=3`) |

### 4.4 Local verification

```bash
# Run the test suite exactly as CI does
docker build --target test -t katalog-app:test .

# Build and run the production image locally (needs a MySQL database)
docker build --target runtime -t katalog-app:local .
docker run --rm -p 8080:8080 \
  -e APP_KEY="base64:$(openssl rand -base64 32)" \
  -e APP_ENV=production -e APP_DEBUG=false \
  -e DB_CONNECTION=mysql -e DB_HOST=host.docker.internal -e DB_PORT=3306 \
  -e DB_DATABASE=katalog_peralatan -e DB_USERNAME=katalog_app -e DB_PASSWORD=secret \
  -e SESSION_DRIVER=database -e CACHE_STORE=database -e QUEUE_CONNECTION=database \
  -e LOG_CHANNEL=stderr \
  katalog-app:local
# open http://localhost:8080
```

---

## 5. One-Time GCP Provisioning

`scripts/bootstrap-gcp.sh` provisions all infrastructure idempotently. It
requires `gcloud` (authenticated with `gcloud auth login`) and `openssl`.

```bash
export PROJECT_ID="my-project-id"
export REGION="asia-southeast1"          # choose the region closest to users
export DB_INSTANCE="katalog-mysql"
export SECRET_PREFIX="katalog-prod"
export SQL_TIER="db-custom-1-3840"       # use db-f1-micro only for dev/staging

./scripts/bootstrap-gcp.sh
```

### 5.1 What the script creates

| Resource | Details |
| --- | --- |
| **APIs** | Cloud Run, Cloud Build, Artifact Registry, Cloud SQL Admin, Secret Manager, IAM, Logging, Monitoring |
| **Artifact Registry** | Docker repository `katalog` in `$REGION` |
| **Runtime service account** | `katalog-run-sa@$PROJECT_ID.iam.gserviceaccount.com` |
| **Runtime IAM (project level)** | `roles/cloudsql.client`, `roles/logging.logWriter`, `roles/monitoring.metricWriter` |
| **Cloud SQL** | MySQL 8.0 instance in `$REGION`; SSD 10 GB auto-growing; daily backups at 03:00 with 7-day retention; point-in-time recovery; maintenance window Sunday 04:00; availability type `ZONAL` by default (`REGIONAL` for HA in production) |
| **Database & user** | Database `katalog_peralatan` (`utf8mb4` / `utf8mb4_unicode_ci`), user `katalog_app` with a generated 24-character password (or `DB_PASSWORD` if provided) |
| **Secrets** | `<prefix>-app-key`, `<prefix>-db-password` created in Secret Manager; `secretAccessor` granted to the runtime SA on each secret |
| **Cloud Build IAM** | `<project-number>@cloudbuild.gserviceaccount.com` receives `roles/run.admin`, `roles/artifactregistry.writer`, and `roles/iam.serviceAccountUser` on the runtime SA |
| **Cloud Run service agent** | `service-<project-number>@serverless-robot-prod.iam.gserviceaccount.com` receives `roles/artifactregistry.reader` |

**Idempotency:** re-running the script leaves existing resources unchanged.
Passing `DB_PASSWORD=...` explicitly updates the Cloud SQL user password and
adds a new secret version. An existing `APP_KEY` secret is never rotated
implicitly.

### 5.2 Create the Cloud Build trigger

1. Open **Cloud Build → Triggers → Create trigger** in the GCP console.
2. Connect the GitHub repository (Cloud Build GitHub App / 2nd-gen connection).
3. Configure:
   - **Event:** Push to a branch
   - **Branch:** `^main$`
   - **Configuration:** Cloud Build configuration file → `cloudbuild.yaml`
   - **Substitutions (optional overrides):** `_REGION`, `_DB_INSTANCE`,
     `_SERVICE_NAME`, `_SECRET_PREFIX`, `_MIN_INSTANCES`, `_MAX_INSTANCES`
     (defaults live in `cloudbuild.yaml`)
4. Grant the Cloud Build service account the permissions listed above (done by
   `bootstrap-gcp.sh`).
5. Optional: add a second trigger on pull requests running the `run-tests`
   step only (see [Pipeline](#6-cicd-pipeline)).

### 5.3 IAM summary

| Principal | Role | Scope | Why |
| --- | --- | --- | --- |
| `katalog-run-sa@...` | `roles/cloudsql.client` | Project | Connect to Cloud SQL |
| `katalog-run-sa@...` | `roles/logging.logWriter` | Project | Write container logs |
| `katalog-run-sa@...` | `roles/monitoring.metricWriter` | Project | Emit metrics |
| `katalog-run-sa@...` | `roles/secretmanager.secretAccessor` | **Per secret** | Read `app-key`, `db-password` |
| `<project-number>@cloudbuild...` | `roles/run.admin` | Project | Deploy service and jobs |
| `<project-number>@cloudbuild...` | `roles/artifactregistry.writer` | Project | Push images |
| `<project-number>@cloudbuild...` | `roles/iam.serviceAccountUser` | Runtime SA only | Act as the runtime SA during deploy |
| `service-<project-number>@serverless-robot-prod...` | `roles/artifactregistry.reader` | Project | Pull images into Cloud Run |

No human user needs standing access to the runtime SA or secret values; use
`gcloud secrets versions access` with IAM-authorized accounts only when
operating a rotation.

---

## 6. CI/CD Pipeline

### 6.1 Pipeline steps (`cloudbuild.yaml`)

| # | Step ID | Tool | What it does | Fails pipeline if |
| --- | --- | --- | --- | --- |
| 1 | `run-tests` | Docker | `docker build --target=test .` runs PHPUnit in the test stage | Any test fails |
| 2 | `build-image` | Docker | Builds the `runtime` target, tags it with `${BUILD_ID}` | Build error |
| 3 | `push-image` | Docker | Pushes to `${_REGION}-docker.pkg.dev/${PROJECT_ID}/${_ARTIFACT_REPO}/${_SERVICE_NAME}:${BUILD_ID}` | Push error |
| 4 | `render-runtime-env` | Cloud SDK | Replaces `__CLOUD_SQL_CONNECTION__` in `deploy/env.production.yaml` with `<project>:<region>:<instance>` → `/workspace/runtime-env.yaml` | Placeholder/sed error |
| 5 | `deploy-migration-job` | Cloud SDK | Creates/updates Cloud Run Job `${_MIGRATION_JOB_NAME}` with the new image, Cloud SQL instance, env file, and secrets; command `php artisan migrate --force` | Invalid config/permissions |
| 6 | `run-migrations` | Cloud SDK | `gcloud run jobs execute ... --wait` | Migration fails → deploy stops, old revision stays live |
| 7 | `deploy-service` | Cloud SDK | `gcloud run deploy` creates a new revision with the new image, env file, secrets, Cloud SQL instance, probes, scaling settings | Deploy error; Cloud Run keeps serving the previous healthy revision |

### 6.2 Substitutions

| Substitution | Default | Description |
| --- | --- | --- |
| `_REGION` | `asia-southeast1` | Region for Artifact Registry, Cloud Run, Cloud SQL connection string |
| `_SERVICE_NAME` | `katalog-app` | Cloud Run service name |
| `_MIGRATION_JOB_NAME` | `katalog-app-migrate` | Cloud Run Job name for migrations |
| `_ARTIFACT_REPO` | `katalog` | Artifact Registry Docker repository |
| `_DB_INSTANCE` | `katalog-mysql` | Cloud SQL instance name (not the full connection name) |
| `_SECRET_PREFIX` | `katalog-prod` | Prefix of Secret Manager secrets |
| `_RUNTIME_SA_NAME` | `katalog-run-sa` | Runtime service account name (email is built as `<name>@<project>.iam.gserviceaccount.com`) |
| `_MIN_INSTANCES` | `0` | Cloud Run minimum instances (`1` avoids cold starts at extra cost) |
| `_MAX_INSTANCES` | `10` | Cloud Run maximum instances; keep aligned with DB connection limits |

Built-in substitutions used: `PROJECT_ID`, `BUILD_ID`. The image is tagged with
`BUILD_ID` (unique per build, works for triggered and manual builds).

### 6.3 Triggers & build behaviour

- **Production trigger:** push to `main` → full `cloudbuild.yaml`.
- **Pull request validation (recommended):** a separate trigger on PRs running
  only the test step, so broken code is caught before merge.
- **Concurrency:** multiple pushes can trigger overlapping builds. Cloud Build
  builds are independent; the last deploy wins. If you need strict ordering,
  configure the trigger to not run concurrently or require PR approvals.
- **Zero-downtime mechanics:** `gcloud run deploy` creates a new revision.
  Cloud Run starts instances, waits for the startup probe on `/up`, and only
  then shifts traffic. If the new revision fails to become healthy, traffic
  remains on the previous revision and the deploy command fails.
- **Database ordering:** migrations run *before* the new revision is deployed.
  They must therefore be backward compatible with the previous revision still
  serving traffic (see [Database Strategy](#7-database-strategy)).

### 6.4 Manual build & deploy

```bash
# Full pipeline (uses defaults from cloudbuild.yaml)
gcloud builds submit --config=cloudbuild.yaml

# Override substitutions
gcloud builds submit --config=cloudbuild.yaml \
  --substitutions=_MIN_INSTANCES=1,_MAX_INSTANCES=5
```

---

## 7. Secret Management

### 7.1 Secret inventory

| Secret name | Env var | Format | Created by | Rotation impact |
| --- | --- | --- | --- | --- |
| `<prefix>-app-key` | `APP_KEY` | `base64:<32 random bytes>` | `bootstrap-gcp.sh` / `setup-secrets.sh` (auto-generated if missing) | Rotating invalidates all existing sessions and encrypted cookies; users must log in again |
| `<prefix>-db-password` | `DB_PASSWORD` | 24 alphanumeric chars | `bootstrap-gcp.sh` (kept in sync with Cloud SQL user) | Must match the Cloud SQL user password; see rotation steps below |
| `<prefix>-mail-password` | `MAIL_PASSWORD` | SMTP password | `setup-secrets.sh` when provided | Only when `MAIL_MAILER=smtp`; update `cloudbuild.yaml` `--set-secrets` to inject it |

### 7.2 How secrets are created and updated

Use `scripts/setup-secrets.sh` (also invoked by `bootstrap-gcp.sh`):

```bash
cp .env.production.example .env.production
# fill APP_KEY / DB_PASSWORD (leave blank to generate when the secret is missing)
PROJECT_ID=my-project ./scripts/setup-secrets.sh
```

Script behaviour:

- Non-empty value → **adds a new secret version** (or creates the secret).
- Empty value and secret exists → **left unchanged** (no accidental rotation).
- Empty value and secret missing → `APP_KEY` / `DB_PASSWORD` are generated.
  For `DB_PASSWORD` the script prints a warning: the generated value must match
  the Cloud SQL user, so prefer `bootstrap-gcp.sh` for initial provisioning.
- On every run, `roles/secretmanager.secretAccessor` is granted on each secret
  to the runtime service account.

`.env.production` is git-ignored (`.gitignore` contains `.env.production`), and
`.dockerignore` excludes `.env*`, so it can never end up in the image. The
committed template is `.env.production.example` with empty values.

### 7.3 How Cloud Run consumes secrets

```yaml
--set-secrets=APP_KEY=${_SECRET_PREFIX}-app-key:latest,DB_PASSWORD=${_SECRET_PREFIX}-db-password:latest
```

- Cloud Run resolves the secret versions **when starting an instance** and
  injects them as environment variables; the container never calls the Secret
  Manager API itself.
- Cloud Build only passes the secret **names**, never the values, so build logs
  and build configuration cannot leak secrets.
- The entrypoint runs `php artisan config:cache` at start, so the values are
  read from the injected environment, not from a file on disk.
- `:latest` means a new Cloud Run revision (or a new instance after the secret
  is updated and the service is redeployed) picks up the newest version. For
  stricter change control, pin versions (e.g. `:3`) and bump them explicitly in
  `cloudbuild.yaml`.

### 7.4 Rotation procedures

**APP_KEY rotation**

1. Generate a new key: `echo "base64:$(openssl rand -base64 32)"`.
2. Add a new version: `PROJECT_ID=... APP_KEY='base64:...' ./scripts/setup-secrets.sh`.
3. Redeploy (or force a new revision) so new instances pick it up:
   `gcloud run services update katalog-app --region=... --update-secrets=APP_KEY=<prefix>-app-key:latest`.
   Rolling update creates new instances with the new key; sessions created with
   the old key become invalid and users log in again. Schedule during low
   traffic if that matters.

**DB_PASSWORD rotation (single-user setup)**

Existing instances keep the old password in their environment until replaced,
so changing the database password and the secret are not atomic. Safe options:

- *Maintenance-window rotation:* add new secret version, update the Cloud SQL
  user password, immediately redeploy the service so all instances restart with
  the new password (brief connection errors possible during the rollout).
- *Zero-downtime rotation (recommended for production):* create a second
  database user (e.g. `katalog_app2`) with the new password, add the new
  password as a secret version, deploy a revision with `DB_USERNAME=katalog_app2`
  and the new secret, then remove the old user and old secret versions.

```bash
# Maintenance-window example
NEW_PW="$(openssl rand -base64 32 | tr -dc 'A-Za-z0-9' | head -c 24)"
PROJECT_ID=my-project DB_PASSWORD="$NEW_PW" ./scripts/setup-secrets.sh
gcloud sql users set-password katalog_app --instance=katalog-mysql --password="$NEW_PW"
gcloud run services update katalog-app --region=asia-southeast1 \
  --update-secrets=DB_PASSWORD=katalog-prod-db-password:latest
```

### 7.5 Guardrails

- Never commit `.env`, `.env.production`, or any real credential; only
  `.env.production.example` with empty values is tracked.
- Never echo secret values into build logs or `set -x` output.
- Keep `roles/secretmanager.secretAccessor` scoped to individual secrets, not
  project-wide.
- Enable Secret Manager audit logging (Data Access logs) if compliance requires
  it; review `gcloud secrets versions list` during access reviews.
- Disable old secret versions after rotation (`gcloud secrets versions disable`)
  rather than deleting them immediately, so rollbacks remain possible.

---

## 8. Database Strategy

### 8.1 Connectivity

Cloud Run connects to Cloud SQL through the **Cloud SQL connector** using a
Unix socket:

- Cloud Run flag: `--set-cloudsql-instances=<project>:<region>:<instance>`
- Mounted socket: `/cloudsql/<project>:<region>:<instance>`
- Laravel config: `DB_SOCKET=/cloudsql/<connection-name>` (rendered from
  `deploy/env.production.yaml`), `DB_CONNECTION=mysql`.

The Cloud SQL instance has a public IP by default but no authorized networks
are configured, so direct connections are rejected; only IAM-authorized
connectors can connect. For stricter compliance, use **private IP** with
Direct VPC egress (`--network` / `--subnet` on Cloud Run) and
`--no-assign-ip` on Cloud SQL; no application code changes are required beyond
network flags.

### 8.2 Migration strategy

- **Runner:** Cloud Run Job `${_MIGRATION_JOB_NAME}` with the same image, env
  file, secrets, and Cloud SQL instance as the service, executing
  `php artisan migrate --force`.
- **Ordering:** job runs and completes **before** `gcloud run deploy`.
- **Backward-compatible (expand/contract) migrations** are required because the
  previous revision serves traffic while migrations run:
  1. *Expand:* add nullable columns / new tables / indexes (safe with old code).
  2. *Deploy:* release code that writes both old and new shape.
  3. *Backfill:* run data migrations via a one-off job if needed.
  4. *Contract:* drop old columns in a later release after no revision uses them.
- **Never edit an already-applied migration**; add a new migration instead.
- **Long-running or destructive DDL** (large table rebuilds, drops) should be
  reviewed and scheduled in a maintenance window; Cloud SQL maintenance windows
  are Sunday 04:00 by default.
- **Schema check in CI (optional):** run `php artisan migrate:fresh --seed` or
  `migrate` against a disposable database in the test stage to validate new
  migrations before they reach production.

### 8.3 Seeding policy

**Do not run `DatabaseSeeder` in production.** It creates demo accounts
(`admin@example.com` / `viewer@example.com` with password `password`) intended
only for evaluation. Create the first production admin user through a one-off
Cloud Run Job or a secured artisan command with a strong, unique password, then
rotate it after handover.

### 8.4 Backups & recovery

| Control | Configuration |
| --- | --- |
| Automated backups | Daily at 03:00 (instance local time zone), 7 retained backups |
| Point-in-time recovery | Enabled (binary logging); recover to any second in the retention window |
| Restore procedure | Restore to a **new** instance (`gcloud sql instances clone ... --point-in-time ...`), verify, then repoint/rename as needed. Never overwrite production directly |
| Restore drills | Quarterly: restore the latest backup to a temporary instance, run `php artisan migrate:status` and a smoke query, then delete the instance |
| Data retention | Adjust `--retained-backups-count` and PITR window based on business requirements |

```bash
# Example: clone production to a recovery instance at a point in time
gcloud sql instances clone katalog-mysql katalog-mysql-restore \
  --point-in-time="2026-12-17T03:00:00.000Z"
```

### 8.5 Connection capacity

Cloud Run scales horizontally, and each instance opens up to `pm.max_children`
(10) database connections. Keep:

```
_MAX_INSTANCES × pm.max_children  ≤  Cloud SQL max_connections (with headroom)
```

- `db-f1-micro` has a small connection limit (~25). With 10 workers per
  instance, set `_MAX_INSTANCES=2` for that tier, or use a larger tier.
- Recommended production tier: `db-custom-1-3840` (1 vCPU, 3.75 GB) with
  `_MAX_INSTANCES=10` → at most 100 connections; check
  `SHOW VARIABLES LIKE 'max_connections'` on the instance and adjust either
  `_MAX_INSTANCES` or `pm.max_children` (`docker/php/www.conf`).
- If connection pressure grows, add a connection pooler (Cloud SQL Proxy
  server-side pooling / PgBouncer-style) or lower concurrency per instance.

---

## 9. Networking, Security & Access

| Area | Control |
| --- | --- |
| **TLS** | Cloud Run terminates TLS with a managed certificate on `*.run.app`; custom domains get managed certificates |
| **Public access** | `--allow-unauthenticated` is required because the app has its own login. Access control is enforced by Laravel (`auth` middleware, `EquipmentPolicy`, `EnsureApiAuthenticated`) |
| **Trusted proxies** | `bootstrap/app.php` calls `$middleware->trustProxies(at: '*')` so Laravel honours `X-Forwarded-Proto/Host` from Google Front End and generates HTTPS URLs / secure cookies correctly |
| **Cookies** | `SESSION_SECURE_COOKIE=true`; `SESSION_HTTP_ONLY` default true; `SESSION_SAME_SITE=lax` default |
| **Debug mode** | `APP_DEBUG=false`, `APP_ENV=production`, `display_errors=Off`, `expose_php=Off` |
| **Database** | No authorized networks; access only through Cloud SQL connector (IAM + TLS); application user has privileges on `katalog_peralatan` only (not root) |
| **Secrets** | Secret Manager only; least-privilege per-secret IAM; no values in repo, image, or Cloud Build logs |
| **Container** | Non-dev dependencies only, Composer removed from final image, immutable image with OPcache timestamp validation disabled; runs under gVisor sandbox provided by Cloud Run |
| **Request limits** | nginx `client_max_body_size 12m`, PHP `upload_max_filesize 10M`, `post_max_size 12M`, Cloud Run request timeout 60 s |
| **Optional hardening** | Put an external HTTPS Load Balancer + Cloud Armor (WAF, rate limiting, IP allowlists) in front of Cloud Run via a serverless NEG; require IAM/IAP for internal-only deployments; run the container as a non-root user |

**Container user note:** the baseline runs nginx master and php-fpm master as
root with workers as `www-data` (standard official-image pattern). For stricter
pod security, switch to a non-root image variant (e.g. run nginx on an
unprivileged port with writable `/tmp` and `/var/cache/nginx`, php-fpm as
`www-data`) and set `USER www-data`.

---

## 10. Scaling, Performance & Cost

### 10.1 Cloud Run sizing

| Setting | Value | Rationale |
| --- | --- | --- |
| CPU / memory | 1 vCPU / 512 MiB | Enough for nginx + php-fpm (10 workers) for this app; watch memory in Monitoring and raise to 1 GiB if OOM occurs |
| Concurrency | 40 requests per instance | Keeps PHP-FPM queueing low relative to `pm.max_children=10` |
| Min instances | `0` default (`1` recommended for production) | Scale-to-zero saves cost; `1` eliminates cold-start latency for the first request |
| Max instances | `10` | Caps cost and DB connections; align with Cloud SQL limits |
| Request timeout | 60 s | Matches PHP `max_execution_time` |
| Startup CPU boost | default | Helps cache warm-up; can be enabled with `--cpu-boost` if cold starts are slow |

### 10.2 Application-level considerations

- **Sessions / cache / queue:** all use the `database` driver in Cloud SQL, so
  they work across stateless instances. This adds small read/write load to the
  database; fine at this scale. For higher traffic, move cache/sessions to
  Memorystore (Redis) later.
- **Queue workers:** the app currently dispatches no queued jobs. If
  asynchronous jobs are added, deploy a second Cloud Run service (or worker
  pool) using the same image with `--command=php --args=artisan,queue:work,--sleep=3,--tries=3,--max-time=3600`
  and no ingress (`--no-allow-unauthenticated` / internal only), or use Cloud
  Tasks. Do not run queue workers inside the web container.
- **Filesystem:** Cloud Run's filesystem is in-memory and ephemeral. The app
  currently stores no user uploads (the only filesystem use is Laravel's local
  cache/views/logs). If file uploads are added, store them in **Cloud Storage**
  (add `league/flysystem-google-cloud-storage`, set `FILESYSTEM_DISK=gcs`, and
  grant the runtime SA `roles/storage.objectAdmin` on the bucket).
- **Frontend assets:** the layout currently loads Tailwind from
  `https://cdn.tailwindcss.com`. This adds an external runtime dependency and
  is not recommended for production. Compile assets with Vite (`npm run build`,
  the repo already has `package.json`/`vite.config.js`) and switch the layout to
  `@vite(...)`; add a Node build stage to the Dockerfile at that point.

### 10.3 Estimated monthly cost (asia-southeast1, list prices, approximate)

| Item | Low-traffic production | Notes |
| --- | --- | --- |
| Cloud Run | ~$1–5 | Scale-to-zero or 1 min instance; billed per 100 ms of CPU/memory and requests |
| Cloud SQL MySQL (`db-custom-1-3840`, ZONAL) | ~$50–60 + storage ~$2 | Largest fixed cost; `db-f1-micro` is ~$10–12 for dev/staging |
| Artifact Registry | < $1 | ~$0.10/GB-month; image is ~200–300 MB |
| Secret Manager | < $1 | Per active secret version + access operations |
| Cloud Build | ~$0–5 | Daily builds on E2_HIGHCPU_8; free tier covers light usage |
| Cloud Logging / Monitoring | ~$0–2 | Within free allotment for low volume |
| **Total (approx.)** | **~$55–75 / month** | Verify with the GCP Pricing Calculator before budgeting |

Cost controls: use `db-f1-micro` and `_MIN_INSTANCES=0` for staging/dev, set
budget alerts, and review Cloud SQL tier before scaling up.

---

## 11. Observability & Operations

| Signal | Where | What to watch |
| --- | --- | --- |
| Container logs (nginx, php-fpm, Laravel) | Cloud Logging (`resource.type=cloud_run_revision`) | 5xx responses, PHP fatal errors, startup failures (`APP_KEY is not set`, DB connection errors) |
| Migration job logs | Cloud Logging (`resource.type=cloud_run_job`) | Failed migrations, timeout |
| Request metrics | Cloud Monitoring (Cloud Run built-in) | Request count, latency p50/p95, 5xx rate, instance count, CPU/memory utilization |
| Database metrics | Cloud Monitoring (Cloud SQL) | CPU, memory, disk usage, active connections, replication/backup status |
| Uptime | Cloud Monitoring uptime check on `https://<service-url>/up` | Availability from multiple regions |
| Errors | Error Reporting | Aggregated exceptions from Laravel logs |

**Recommended alerts:**

1. Cloud Run 5xx rate > 1% over 5 minutes.
2. Cloud Run instance count at `_MAX_INSTANCES` for 10 minutes (saturation).
3. Cloud SQL CPU > 80% or disk > 80% for 10 minutes.
4. Cloud SQL active connections > 80% of `max_connections`.
5. Uptime check failing for 2 consecutive minutes.
6. Cloud Build failure notification (Cloud Build → Notifications / Pub/Sub).

Useful commands:

```bash
# Recent service logs
gcloud logging read 'resource.type="cloud_run_revision" AND resource.labels.service_name="katalog-app"' \
  --limit=50 --format='value(timestamp,severity,textPayload)'

# Current revision, URL, and traffic
gcloud run services describe katalog-app --region=asia-southeast1 \
  --format='value(status.url,status.latestReadyRevisionName)'

gcloud run revisions list --service=katalog-app --region=asia-southeast1

# Migration job executions
gcloud run jobs executions list --job=katalog-app-migrate --region=asia-southeast1
```

---

## 12. Release, Rollback & Disaster Recovery

### 12.1 Standard release flow

1. Developer opens a PR; PR trigger (optional) runs the test stage.
2. PR approved and merged to `main`.
3. Cloud Build trigger runs `cloudbuild.yaml`:
   tests → build image → push to Artifact Registry → update migration job →
   execute migrations → deploy new Cloud Run revision.
4. Cloud Run starts the new revision, waits for the `/up` startup probe, then
   shifts 100% of traffic. The previous revision is kept (by default) for
   instant rollback.
5. Post-deploy verification: check `/up`, login, equipment list (which calls
   `GET /api/equipment`), create/update/delete as admin, and check 5xx rate.

### 12.2 Application rollback

Cloud Run keeps previous revisions; rolling back does not require a rebuild:

```bash
# List revisions (newest first)
gcloud run revisions list --service=katalog-app --region=asia-southeast1

# Send 100% of traffic to a specific healthy revision
gcloud run services update-traffic katalog-app \
  --region=asia-southeast1 \
  --to-revisions=<revision-name>=100
```

Or redeploy a known-good image tag:

```bash
gcloud run deploy katalog-app \
  --image=asia-southeast1-docker.pkg.dev/<project>/katalog/katalog-app:<previous-build-id> \
  --region=asia-southeast1
```

**Database caveat:** rollback of the application does not roll back the
database. This is why migrations must be backward compatible (expand/contract):
the previous revision must still work against the migrated schema. If a
migration is destructive, roll forward with a fix rather than reverting code
against a changed schema.

### 12.3 Database rollback / recovery

- **Accidental data change:** restore to a point in time into a new Cloud SQL
  instance, extract the affected data, and repair production (or repoint the
  app if a full restore is required).
- **Failed migration:** fix forward with a new migration; only restore from
  backup if data integrity is compromised.
- **RPO / RTO targets (baseline):** RPO ≈ seconds–minutes (PITR), RTO ≈ 30–60
  minutes (restore + verify + repoint). Confirm these meet business needs.

### 12.4 Disaster recovery scenarios

| Scenario | Response |
| --- | --- |
| Bad application release | Shift traffic to previous revision (~seconds) |
| Bad migration | Roll forward with corrective migration; restore PITR clone if data corrupted |
| Cloud Run regional outage | No automatic multi-region in baseline; rebuild/redeploy image to another region from Artifact Registry (multi-region repo optional) and restore Cloud SQL backup there |
| Secret compromise | Rotate `APP_KEY` / `DB_PASSWORD` using procedures in §7.4, redeploy, audit access logs |
| Accidental secret deletion | Restore secret version if soft-deleted (`gcloud secrets versions access` on prior version / recreate from secure backup); redeploy |
| Artifact Registry loss | Rebuild from the tagged Git commit; images are reproducible from source |

---

## 13. Risks, Limitations & Roadmap

| Risk / limitation | Impact | Mitigation / next step |
| --- | --- | --- |
| Tailwind CSS loaded from CDN | External dependency; production console warning; CSP harder | Compile assets with Vite and serve from the container (add Node build stage) |
| `APP_KEY` rotation invalidates sessions | Users logged out | Rotate during low-traffic window; document for support |
| Single DB user password rotation is not atomic | Brief errors during rotation | Use dual-user rotation procedure (§7.4) |
| Ephemeral filesystem | Uploads/logs lost on instance restart | Use Cloud Storage for any future uploads; logs go to Cloud Logging |
| Cloud SQL is a single regional instance (ZONAL by default) | Downtime during zone outage / maintenance | Use `SQL_AVAILABILITY_TYPE=REGIONAL` for HA in production; maintenance windows are configurable |
| `_MAX_INSTANCES=10` × 10 workers can exceed small DB connection limits | Connection exhaustion | Align max instances with Cloud SQL tier (§8.5); consider connection pooling |
| Container runs nginx/php-fpm masters as root | Broader container privileges | Move to non-root runtime image for stricter security posture |
| No WAF/rate limiting in baseline | Abuse / credential stuffing | Add HTTPS LB + Cloud Armor; add Laravel rate limiting on `/login` |
| Single region | Regional outage affects availability | Documented DR rebuild procedure; multi-region is future work |
| `:latest` secret versions | New revision may pick up an unexpected secret version | Pin versions in `cloudbuild.yaml` for stricter change control |
| `SHORT_SHA` not used for image tags | Tag is build ID, not commit hash | Build metadata links to commit; optionally add commit SHA as a label in CI |

---

## 14. Runbook — First Deployment Checklist

```bash
# 0. Prerequisites
gcloud auth login
gcloud config set project "$PROJECT_ID"
gcloud services enable cloudresourcemanager.googleapis.com   # if not already enabled

# 1. One-time infrastructure + secrets + IAM
PROJECT_ID="$PROJECT_ID" REGION=asia-southeast1 \
DB_INSTANCE=katalog-mysql SECRET_PREFIX=katalog-prod \
SQL_TIER=db-custom-1-3840 SQL_AVAILABILITY_TYPE=REGIONAL \
./scripts/bootstrap-gcp.sh

# 2. Edit deploy/env.production.yaml
#    - set APP_URL (temporary value is fine for the first deploy)
#    - verify DB_DATABASE / DB_USERNAME match the script values

# 3. First build & deploy (or push to main to trigger Cloud Build)
gcloud builds submit --config=cloudbuild.yaml

# 4. Get the service URL and update APP_URL
SERVICE_URL="$(gcloud run services describe katalog-app \
  --region=asia-southeast1 --format='value(status.url)')"
echo "$SERVICE_URL"
# edit APP_URL in deploy/env.production.yaml, then redeploy via trigger or:
gcloud builds submit --config=cloudbuild.yaml

# 5. Smoke test
curl -fsS "$SERVICE_URL/up"                  # expect HTTP 200
curl -sS -o /dev/null -w '%{http_code}\n' "$SERVICE_URL/login"          # expect 200
curl -sS -o /dev/null -w '%{http_code}\n' -H 'Accept: application/json' "$SERVICE_URL/api/equipment"  # expect 401

# 6. Create the first production admin user (do NOT run DatabaseSeeder)
#    One-off Cloud Run Job using the deployed image, e.g. override the command
#    to run a tinker/one-off script that inserts an admin with a strong password.

# 7. Optional: restrict/verify IAM, enable budget alerts, configure uptime check
#    on $SERVICE_URL/up and alert policies from section 11.
```

**Definition of done for a release:**

- [ ] Cloud Build pipeline green (tests, image, migrations, deploy)
- [ ] New revision is `latestReadyRevisionName` and serves 100% traffic
- [ ] `/up` returns 200; `/login` renders; `/api/equipment` returns 401 without a session
- [ ] Admin login works and equipment list loads through `GET /api/equipment`
- [ ] No new ERROR entries in Cloud Logging for 10 minutes after deploy
- [ ] 5xx rate and latency within normal range in Cloud Monitoring
- [ ] Rollback revision noted in the release ticket

---

## 15. File Map

| File | Purpose |
| --- | --- |
| `Dockerfile` | Multi-stage image build: base, production vendor, test stage, runtime (nginx + php-fpm + supervisor) |
| `.dockerignore` | Keeps `.git`, `.env*`, `vendor`, tests artifacts, and deployment files out of the image context |
| `docker/entrypoint.sh` | Runtime cache warm-up (`config:cache`, `route:cache`, `view:cache`) and supervisord start |
| `docker/nginx/default.conf` | nginx server on port 8080, Laravel front controller, PHP-FPM upstream |
| `docker/php/production.ini` | Production PHP/OPcache settings |
| `docker/php/www.conf` | PHP-FPM pool (`clear_env = no`, worker limits) |
| `docker/supervisord.conf` | Runs php-fpm and nginx in one container, logs to stdout/stderr |
| `cloudbuild.yaml` | CI/CD pipeline: test → build → push → render env → migrate → deploy |
| `deploy/env.production.yaml` | Non-secret runtime env vars for Cloud Run and migration job |
| `.env.production.example` | Template for secret values consumed by `setup-secrets.sh` |
| `scripts/bootstrap-gcp.sh` | One-time idempotent GCP provisioning (APIs, AR, SA, Cloud SQL, secrets, IAM) |
| `scripts/setup-secrets.sh` | Create/update Secret Manager secrets and grant access to the runtime SA |
| `bootstrap/app.php` | Trusts Cloud Run proxy headers (`trustProxies(at: '*')`) |
