#!/usr/bin/env bash
# One-time bootstrap of the Google Cloud resources for Katalog Peralatan Kantor:
#   - enables required APIs
#   - creates the Artifact Registry Docker repository
#   - creates the Cloud Run runtime service account and grants its roles
#   - creates the Cloud SQL (MySQL 8.0) instance, database and application user
#   - creates Secret Manager secrets (APP_KEY, DB_PASSWORD) and grants access
#   - grants Cloud Build permission to push images and deploy Cloud Run
#
# Usage:
#   PROJECT_ID=my-project ./scripts/bootstrap-gcp.sh
#
# Optional environment overrides:
#   REGION=asia-southeast1          DB_INSTANCE=katalog-mysql
#   DB_NAME=katalog_peralatan       DB_USER=katalog_app
#   SQL_TIER=db-f1-micro            SQL_AVAILABILITY_TYPE=ZONAL
#   AR_REPO=katalog                 SA_NAME=katalog-run-sa
#   SECRET_PREFIX=katalog-prod
#   APP_KEY=...  DB_PASSWORD=...  MAIL_PASSWORD=...
#
# The script is idempotent: existing resources are left untouched. Passing
# DB_PASSWORD explicitly rotates the Cloud SQL user password and adds a new
# secret version; leaving APP_KEY empty keeps an existing APP_KEY secret.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

PROJECT_ID="${PROJECT_ID:-$(gcloud config get-value project 2>/dev/null || true)}"
REGION="${REGION:-asia-southeast1}"
DB_INSTANCE="${DB_INSTANCE:-katalog-mysql}"
DB_NAME="${DB_NAME:-katalog_peralatan}"
DB_USER="${DB_USER:-katalog_app}"
SQL_TIER="${SQL_TIER:-db-f1-micro}"
SQL_AVAILABILITY_TYPE="${SQL_AVAILABILITY_TYPE:-ZONAL}"
AR_REPO="${AR_REPO:-katalog}"
SA_NAME="${SA_NAME:-katalog-run-sa}"
SECRET_PREFIX="${SECRET_PREFIX:-katalog-prod}"

APP_KEY="${APP_KEY:-}"
DB_PASSWORD="${DB_PASSWORD:-}"
MAIL_PASSWORD="${MAIL_PASSWORD:-}"

log()  { printf '==> %s\n' "$*"; }
die()  { printf 'ERROR: %s\n' "$*" >&2; exit 1; }

command -v gcloud >/dev/null 2>&1 || die "gcloud CLI is required"
command -v openssl >/dev/null 2>&1 || die "openssl is required"
[ -n "$PROJECT_ID" ] || die "PROJECT_ID is not set (export PROJECT_ID=... or run gcloud config set project ...)"

RUNTIME_SA="${SA_NAME}@${PROJECT_ID}.iam.gserviceaccount.com"
PROJECT_NUMBER="$(gcloud projects describe "$PROJECT_ID" --format='value(projectNumber)')"
CLOUDBUILD_SA="${PROJECT_NUMBER}@cloudbuild.gserviceaccount.com"
RUN_SERVICE_AGENT="service-${PROJECT_NUMBER}@serverless-robot-prod.iam.gserviceaccount.com"

gen_password() {
  openssl rand -base64 32 | tr -dc 'A-Za-z0-9' | head -c 24
}

# 1. Enable APIs ------------------------------------------------------------
log "Enabling required Google Cloud APIs"
gcloud services enable \
  run.googleapis.com \
  cloudbuild.googleapis.com \
  artifactregistry.googleapis.com \
  sqladmin.googleapis.com \
  secretmanager.googleapis.com \
  iam.googleapis.com \
  logging.googleapis.com \
  monitoring.googleapis.com \
  --project="$PROJECT_ID" --quiet

# 2. Artifact Registry ------------------------------------------------------
if gcloud artifacts repositories describe "$AR_REPO" \
    --location="$REGION" --project="$PROJECT_ID" >/dev/null 2>&1; then
  log "Artifact Registry repository ${AR_REPO} already exists"
else
  log "Creating Artifact Registry repository ${AR_REPO} (${REGION})"
  gcloud artifacts repositories create "$AR_REPO" \
    --project="$PROJECT_ID" \
    --location="$REGION" \
    --repository-format=docker \
    --description="Docker images for Katalog Peralatan Kantor" \
    --quiet
fi

# 3. Runtime service account ------------------------------------------------
if gcloud iam service-accounts describe "$RUNTIME_SA" --project="$PROJECT_ID" >/dev/null 2>&1; then
  log "Runtime service account ${RUNTIME_SA} already exists"
else
  log "Creating runtime service account ${RUNTIME_SA}"
  gcloud iam service-accounts create "$SA_NAME" \
    --project="$PROJECT_ID" \
    --display-name="Katalog Cloud Run runtime" \
    --quiet
fi

for role in roles/cloudsql.client roles/logging.logWriter roles/monitoring.metricWriter; do
  gcloud projects add-iam-policy-binding "$PROJECT_ID" \
    --member="serviceAccount:${RUNTIME_SA}" \
    --role="$role" \
    --condition=None \
    --quiet >/dev/null
done
log "Granted Cloud SQL client, logging and monitoring roles to ${RUNTIME_SA}"

# 4. Cloud SQL instance -----------------------------------------------------
if gcloud sql instances describe "$DB_INSTANCE" --project="$PROJECT_ID" >/dev/null 2>&1; then
  log "Cloud SQL instance ${DB_INSTANCE} already exists"
else
  log "Creating Cloud SQL instance ${DB_INSTANCE} (MySQL 8.0, ${SQL_TIER}, ${REGION})"
  gcloud sql instances create "$DB_INSTANCE" \
    --project="$PROJECT_ID" \
    --database-version=MYSQL_8_0 \
    --region="$REGION" \
    --tier="$SQL_TIER" \
    --availability-type="$SQL_AVAILABILITY_TYPE" \
    --storage-type=SSD \
    --storage-size=10GB \
    --storage-auto-increase \
    --backup \
    --backup-start-time=03:00 \
    --retained-backups-count=7 \
    --enable-point-in-time-recovery \
    --maintenance-window-day=SUN \
    --maintenance-window-hour=4 \
    --quiet
fi

# 5. Database ---------------------------------------------------------------
if gcloud sql databases describe "$DB_NAME" \
    --instance="$DB_INSTANCE" --project="$PROJECT_ID" >/dev/null 2>&1; then
  log "Cloud SQL database ${DB_NAME} already exists"
else
  log "Creating Cloud SQL database ${DB_NAME}"
  gcloud sql databases create "$DB_NAME" \
    --instance="$DB_INSTANCE" \
    --project="$PROJECT_ID" \
    --charset=utf8mb4 \
    --collation=utf8mb4_unicode_ci \
    --quiet
fi

# 6. Application DB user ----------------------------------------------------
if gcloud sql users list --instance="$DB_INSTANCE" --project="$PROJECT_ID" \
    --format='value(name)' | grep -qx "$DB_USER"; then
  if [ -n "$DB_PASSWORD" ]; then
    log "Updating password for Cloud SQL user ${DB_USER}"
    gcloud sql users set-password "$DB_USER" \
      --instance="$DB_INSTANCE" \
      --project="$PROJECT_ID" \
      --password="$DB_PASSWORD" \
      --quiet
  else
    log "Cloud SQL user ${DB_USER} already exists - password unchanged"
  fi
else
  if [ -z "$DB_PASSWORD" ]; then
    DB_PASSWORD="$(gen_password)"
  fi
  log "Creating Cloud SQL user ${DB_USER}"
  gcloud sql users create "$DB_USER" \
    --instance="$DB_INSTANCE" \
    --project="$PROJECT_ID" \
    --password="$DB_PASSWORD" \
    --quiet
fi

# 7. Secrets ----------------------------------------------------------------
# Delegated to setup-secrets.sh so both scripts share the same logic.
log "Syncing secrets to Secret Manager"
PROJECT_ID="$PROJECT_ID" \
SECRET_PREFIX="$SECRET_PREFIX" \
RUNTIME_SA="$RUNTIME_SA" \
APP_KEY="$APP_KEY" \
DB_PASSWORD="$DB_PASSWORD" \
MAIL_PASSWORD="$MAIL_PASSWORD" \
  "${SCRIPT_DIR}/setup-secrets.sh" /dev/null

# 8. Cloud Build permissions ------------------------------------------------
log "Granting Cloud Build permissions"
for role in roles/run.admin roles/artifactregistry.writer; do
  gcloud projects add-iam-policy-binding "$PROJECT_ID" \
    --member="serviceAccount:${CLOUDBUILD_SA}" \
    --role="$role" \
    --condition=None \
    --quiet >/dev/null
done

gcloud iam service-accounts add-iam-policy-binding "$RUNTIME_SA" \
  --project="$PROJECT_ID" \
  --member="serviceAccount:${CLOUDBUILD_SA}" \
  --role="roles/iam.serviceAccountUser" \
  --quiet >/dev/null

gcloud projects add-iam-policy-binding "$PROJECT_ID" \
  --member="serviceAccount:${RUN_SERVICE_AGENT}" \
  --role="roles/artifactregistry.reader" \
  --condition=None \
  --quiet >/dev/null

cat <<EOF

Bootstrap complete.

  Project:           ${PROJECT_ID}
  Region:            ${REGION}
  Artifact Registry: ${REGION}-docker.pkg.dev/${PROJECT_ID}/${AR_REPO}
  Runtime SA:        ${RUNTIME_SA}
  Cloud SQL:         ${PROJECT_ID}:${REGION}:${DB_INSTANCE} (db: ${DB_NAME}, user: ${DB_USER})
  Secret prefix:     ${SECRET_PREFIX}

Next steps:
  1. Update APP_URL in deploy/env.production.yaml (and cloudbuild.yaml defaults
     if you changed region/instance/service names).
  2. Create the Cloud Build trigger (see docs/DEPLOYMENT_STRATEGY.md), or run:
       gcloud builds submit --config=cloudbuild.yaml
  3. After the first deploy, create a production admin user manually.
     Do NOT run DatabaseSeeder in production (it creates demo accounts).
EOF
