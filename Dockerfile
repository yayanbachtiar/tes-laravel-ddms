# syntax=docker/dockerfile:1.7

# ---------------------------------------------------------------------------
# Katalog Peralatan Kantor - production container image
#
# Stages:
#   base          PHP 8.4 FPM (Alpine) + required extensions + Composer
#   composer-deps production vendor/ (no dev packages)
#   test          dev dependencies + PHPUnit suite (used by Cloud Build)
#   runtime       nginx + php-fpm + supervisord, serves on port 8080
#
# Runtime configuration (env vars + secrets) is injected by Cloud Run and is
# never baked into the image. Laravel caches are built at container start by
# docker/entrypoint.sh so values from Secret Manager are picked up.
# ---------------------------------------------------------------------------

ARG PHP_VERSION=8.4

FROM php:${PHP_VERSION}-fpm-alpine AS base

ENV COMPOSER_ALLOW_SUPERUSER=1 \
    COMPOSER_MEMORY_LIMIT=-1

RUN apk add --no-cache \
        icu-dev \
        libzip-dev \
    && docker-php-ext-install -j"$(nproc)" \
        bcmath \
        intl \
        opcache \
        pcntl \
        pdo_mysql \
        zip \
    && rm -rf /var/cache/apk/* /tmp/pear

COPY --from=composer:2 /usr/bin/composer /usr/bin/composer

WORKDIR /var/www/html

# ---------------------------------------------------------------------------
# Production dependencies only
# ---------------------------------------------------------------------------
FROM base AS composer-deps

COPY composer.json composer.lock ./

RUN composer install \
        --no-dev \
        --no-interaction \
        --no-progress \
        --prefer-dist \
        --no-scripts \
        --no-autoloader

# ---------------------------------------------------------------------------
# Test stage - run with: docker build --target test .
# Fails the build (and therefore the CI pipeline) if any test fails.
# ---------------------------------------------------------------------------
FROM base AS test

ENV APP_ENV=testing \
    APP_KEY=base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=

COPY composer.json composer.lock ./

RUN composer install \
        --no-interaction \
        --no-progress \
        --prefer-dist \
        --no-scripts \
        --no-autoloader

COPY . .

RUN composer dump-autoload --no-interaction \
    && mkdir -p \
        storage/framework/cache/data \
        storage/framework/sessions \
        storage/framework/views \
        storage/logs \
        bootstrap/cache \
    && php artisan test

# ---------------------------------------------------------------------------
# Final runtime image
# ---------------------------------------------------------------------------
FROM base AS runtime

RUN apk add --no-cache \
        nginx \
        supervisor \
    && rm -rf /var/cache/apk/* \
    && mkdir -p /var/log/supervisor

COPY docker/nginx/default.conf /etc/nginx/http.d/default.conf
COPY docker/php/production.ini /usr/local/etc/php/conf.d/99-production.ini
COPY docker/php/www.conf /usr/local/etc/php-fpm.d/zz-www.conf
COPY docker/supervisord.conf /etc/supervisord.conf
COPY docker/entrypoint.sh /usr/local/bin/entrypoint.sh

RUN chmod +x /usr/local/bin/entrypoint.sh

COPY --from=composer-deps /var/www/html/vendor ./vendor
COPY . .

RUN mkdir -p \
        storage/app/private \
        storage/app/public \
        storage/framework/cache/data \
        storage/framework/sessions \
        storage/framework/views \
        storage/logs \
        bootstrap/cache \
    && composer dump-autoload \
        --no-dev \
        --optimize \
        --classmap-authoritative \
        --no-interaction \
    && rm -f /usr/bin/composer \
    && chown -R www-data:www-data storage bootstrap/cache \
    && chmod -R ug+rwX storage bootstrap/cache

# Safe defaults; production values come from deploy/env.production.yaml and
# Secret Manager (Cloud Run injects them at runtime).
ENV APP_ENV=production \
    APP_DEBUG=false \
    LOG_CHANNEL=stderr

EXPOSE 8080

ENTRYPOINT ["/usr/local/bin/entrypoint.sh"]

# ---------------------------------------------------------------------------
# Development stage - used by compose.dev.yaml for local development.
# The repository is bind-mounted at runtime, so code changes are picked up
# immediately by `php artisan serve` (hot reload).
# ---------------------------------------------------------------------------
FROM base AS dev

RUN apk add --no-cache git unzip

WORKDIR /var/www/html

EXPOSE 8000

CMD ["php", "artisan", "serve", "--host=0.0.0.0", "--port=8000"]
