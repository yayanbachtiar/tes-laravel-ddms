<?php

/**
 * Fallback pembuatan database lewat PHP PDO.
 *
 * Dipakai oleh `make db-create` ketika client `mysql` lokal tidak bisa
 * handshake ke server (mis. MySQL client 9+ sudah menghapus plugin
 * mysql_native_password yang masih dipakai TiDB Cloud).
 *
 * Membaca konfigurasi dari environment: DB_HOST, DB_PORT, DB_DATABASE,
 * DB_USERNAME, DB_PASSWORD, dan opsional MYSQL_ATTR_SSL_CA.
 */

$host = getenv('DB_HOST') ?: '127.0.0.1';
$port = getenv('DB_PORT') ?: '3306';
$database = getenv('DB_DATABASE') ?: 'katalog_peralatan';
$username = getenv('DB_USERNAME') ?: 'root';
$password = getenv('DB_PASSWORD') ?: '';

$ca = getenv('MYSQL_ATTR_SSL_CA') ?: '';
if ($ca === '' && is_file('/etc/ssl/cert.pem')) {
    $ca = '/etc/ssl/cert.pem';
}

$options = [
    PDO::ATTR_ERRMODE => PDO::ERRMODE_EXCEPTION,
    PDO::ATTR_TIMEOUT => 15,
];
$sslCaAttr = class_exists(\Pdo\Mysql::class) ? \Pdo\Mysql::ATTR_SSL_CA : PDO::MYSQL_ATTR_SSL_CA;
if ($ca !== '') {
    $options[$sslCaAttr] = $ca;
}

try {
    $pdo = new PDO("mysql:host={$host};port={$port};charset=utf8mb4", $username, $password, $options);
    $quoted = '`' . str_replace('`', '``', $database) . '`';
    $pdo->exec("CREATE DATABASE IF NOT EXISTS {$quoted} CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci");
    echo "Database '{$database}' siap\n";
} catch (Throwable $e) {
    fwrite(STDERR, $e->getMessage() . "\n");
    exit(1);
}
