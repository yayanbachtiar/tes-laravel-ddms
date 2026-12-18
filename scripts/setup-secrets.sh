#!/usr/bin/env bash
# Sync application secrets to Google Secret Manager.
#
# Usage:
#   PROJECT_ID=my-project ./scripts/setup-secrets.sh [env-file]
#
# Arguments / environment:
#   env-file        optional, defaults to .env.production (git-ignored)
#   PROJECT_ID      GCP project (default: current gcloud config project)
#   SECRET_PREFIX   secret name prefix (default: katalog-prod)
#   RUNTIME_SA      runtime service account email
#                   (default: katalog-run-sa@<PROJECT_ID>.iam.gserviceaccount.com)
#
# Secrets managed:
#   <prefix>-app-key       APP_KEY
#   <prefix>-db-password   DB_PASSWORD
#   <prefix>-mail-password MAIL_PASSWORD (only when a value is provided)
#
# Behaviour:
#   - A non-empty value (env file or environment) adds a NEW secret version.
#   - An empty value never rotates an existing secret; it is skipped.
#   - When the secret is missing and the value is empty, APP_KEY / DB_PASSWORD
#     are generated automatically.
#   - roles/secretmanager.secretAccessor is granted on each secret to RUNTIME_SA.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

ENV_FILE="${1:-${REPO_ROOT}/.env.production}"
PROJECT_ID="${PROJECT_ID:-$(gcloud config get-value project 2>/dev/null || true)}"
SECRET_PREFIX="${SECRET_PREFIX:-katalog-prod}"
RUNTIME_SA="${RUNTIME_SA:-katalog-run-sa@${PROJECT_ID}.iam.gserviceaccount.com}"

log()  { printf '==> %s\n' "$*"; }
warn() { printf 'WARNING: %s\n' "$*" >&2; }
die()  { printf 'ERROR: %s\n' "$*" >&2; exit 1; }

command -v gcloud >/dev/null 2>&1 || die "gcloud CLI is required"
command -v openssl >/dev/null 2>&1 || die "openssl is required"
[ -n "$PROJECT_ID" ] || die "PROJECT_ID is not set (export PROJECT_ID or run gcloud config set project)"

# Values already exported in the environment take precedence over the file.
ENV_APP_KEY="${APP_KEY:-}"
ENV_DB_PASSWORD="${DB_PASSWORD:-}"
ENV_MAIL_PASSWORD="${MAIL_PASSWORD:-}"

APP_KEY=""
DB_PASSWORD=""
MAIL_PASSWORD=""

if [ -e "$ENV_FILE" ] && [ ! -d "$ENV_FILE" ]; then
  if [ "$ENV_FILE" != "/dev/null" ]; then
    log "Reading secret values from ${ENV_FILE}"
  fi
  while IFS= read -r line || [ -n "$line" ]; do
    line="${line#"${line%%[![:space:]]*}"}"
    case "$line" in ''|'#'*) continue ;; esac
    line="${line#export }"

    key="${line%%=*}"
    value="${line#*=}"
    key="${key//[[:space:]]/}"

    value="${value#"${value%%[![:space:]]*}"}"
    value="${value%"${value##*[![:space:]]}"}"
    if [ "${#value}" -ge 2 ]; then
      first="${value%"${value#?}"}"
      last="${value#"${value%?}"}"
      if { [ "$first" = '"' ] && [ "$last" = '"' ]; } || { [ "$first" = "'" ] && [ "$last" = "'" ]; }; then
        value="${value#?}"
        value="${value%?}"
      fi
    fi

    case "$key" in
      APP_KEY)       APP_KEY="$value" ;;
      DB_PASSWORD)   DB_PASSWORD="$value" ;;
      MAIL_PASSWORD) MAIL_PASSWORD="$value" ;;
    esac
  done < "$ENV_FILE"
else
  warn "Env file ${ENV_FILE} not found - using environment variables only"
fi

APP_KEY="${ENV_APP_KEY:-$APP_KEY}"
DB_PASSWORD="${ENV_DB_PASSWORD:-$DB_PASSWORD}"
MAIL_PASSWORD="${ENV_MAIL_PASSWORD:-$MAIL_PASSWORD}"

gcloud iam service-accounts describe "$RUNTIME_SA" --project="$PROJECT_ID" >/dev/null 2>&1 \
  || die "Runtime service account ${RUNTIME_SA} not found. Run scripts/bootstrap-gcp.sh first."

secret_exists() {
  gcloud secrets describe "$1" --project="$PROJECT_ID" >/dev/null 2>&1
}

grant_access() {
  gcloud secrets add-iam-policy-binding "$1" \
    --project="$PROJECT_ID" \
    --member="serviceAccount:${RUNTIME_SA}" \
    --role="roles/secretmanager.secretAccessor" \
    --quiet >/dev/null
}

create_secret() {
  local name="$1" value="$2"
  printf '%s' "$value" | gcloud secrets create "$name" \
    --project="$PROJECT_ID" \
    --replication-policy=automatic \
    --data-file=- \
    --quiet >/dev/null
  log "Created secret ${name}"
}

add_version() {
  local name="$1" value="$2"
  printf '%s' "$value" | gcloud secrets versions add "$name" \
    --project="$PROJECT_ID" \
    --data-file=- \
    --quiet >/dev/null
  log "Added new version to secret ${name}"
}

gen_password() {
  openssl rand -base64 32 | tr -dc 'A-Za-z0-9' | head -c 24
}

gen_app_key() {
  printf 'base64:%s' "$(openssl rand -base64 32)"
}

# sync_secret <suffix> <value> <generator-function>
sync_secret() {
  local suffix="$1" value="$2" generator="$3"
  local name="${SECRET_PREFIX}-${suffix}"

  if [ -n "$value" ]; then
    if secret_exists "$name"; then
      add_version "$name" "$value"
    else
      create_secret "$name" "$value"
    fi
  elif secret_exists "$name"; then
    log "Secret ${name} exists and no new value was provided - leaving it unchanged"
  else
    value="$($generator)"
    create_secret "$name" "$value"
    if [ "$suffix" = "db-password" ]; then
      warn "Generated DB_PASSWORD for ${name}. It must match the Cloud SQL user password."
      warn "Either run scripts/bootstrap-gcp.sh (keeps both in sync) or set it manually:"
      warn "  gcloud sql users set-password katalog_app --instance=katalog-mysql --password='<value>'"
    else
      log "Generated a new APP_KEY for ${name}"
    fi
  fi

  grant_access "$name"
  log "Granted secretAccessor on ${name} to ${RUNTIME_SA}"
}

sync_secret "app-key" "$APP_KEY" gen_app_key
sync_secret "db-password" "$DB_PASSWORD" gen_password

if [ -n "$MAIL_PASSWORD" ]; then
  sync_secret "mail-password" "$MAIL_PASSWORD" gen_password
fi

log "Secrets with prefix '${SECRET_PREFIX}' in project ${PROJECT_ID}:"
gcloud secrets list \
  --project="$PROJECT_ID" \
  --filter="name~${SECRET_PREFIX}-" \
  --format='table(name.basename(),createTime.date())'
