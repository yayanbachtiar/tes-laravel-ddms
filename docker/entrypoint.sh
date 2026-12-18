#!/bin/sh
# Cloud Run container entrypoint.
# Builds Laravel caches at runtime (with env + secrets injected by Cloud Run)
# and then starts php-fpm + nginx under supervisord.
set -eu

cd /var/www/html

# Fail fast if Cloud Run did not inject the secrets from Secret Manager.
# A failed startup keeps traffic on the previous healthy revision.
: "${APP_KEY:?APP_KEY is not set - expected from Secret Manager}"
: "${DB_PASSWORD:?DB_PASSWORD is not set - expected from Secret Manager}"

mkdir -p \
    storage/app/private \
    storage/app/public \
    storage/framework/cache/data \
    storage/framework/sessions \
    storage/framework/views \
    storage/logs \
    bootstrap/cache

# Never run these at image build time: config:cache freezes env() values, and
# secret values only exist at runtime.
php artisan config:cache
php artisan route:cache
php artisan view:cache

chown -R www-data:www-data storage bootstrap/cache

exec /usr/bin/supervisord -c /etc/supervisord.conf
