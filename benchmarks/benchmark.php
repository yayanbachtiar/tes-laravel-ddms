<?php

/**
 * Benchmark HTTP end-to-end versi Laravel (kernel → middleware → handler → SQLite in-memory).
 *
 * Skenario sama dengan versi Go (internal/delivery/http/bench_test.go) dan Rust
 * (benches/benchmark.rs) agar hasil ketiganya bisa dibandingkan:
 *   GET /login, GET /equipment, GET /api/equipment,
 *   GET /api/equipment?search=laptop&status=aktif, POST /equipment.
 *
 * Jalankan: php benchmarks/benchmark.php
 */

use Illuminate\Contracts\Http\Kernel;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Artisan;
use Illuminate\Support\Facades\Auth;
use Illuminate\Support\Facades\DB;
use Symfony\Component\HttpFoundation\Response;

// Override konfigurasi sebelum aplikasi di-boot. Dotenv tidak menimpa
// environment variable yang sudah ada, jadi .env lokal tidak tersentuh.
$overrides = [
    'APP_ENV' => 'bench',
    'APP_DEBUG' => 'false',
    'DB_CONNECTION' => 'sqlite',
    'DB_DATABASE' => ':memory:',
    'DB_URL' => '',
    'SESSION_DRIVER' => 'database',
    'CACHE_STORE' => 'array',
    'MAIL_MAILER' => 'array',
    'QUEUE_CONNECTION' => 'sync',
    'LOG_LEVEL' => 'error',
    'BCRYPT_ROUNDS' => '4',
];

foreach ($overrides as $key => $value) {
    putenv("{$key}={$value}");
    $_ENV[$key] = $value;
    $_SERVER[$key] = $value;
}

require __DIR__.'/../vendor/autoload.php';

/** @var \Illuminate\Foundation\Application $app */
$app = require __DIR__.'/../bootstrap/app.php';

/** @var Kernel $kernel */
$kernel = $app->make(Kernel::class);
$kernel->bootstrap();

if (empty($app['config']->get('app.key'))) {
    $app['config']->set('app.key', 'base64:'.base64_encode(random_bytes(32)));
}

Artisan::call('migrate', ['--force' => true]);
Artisan::call('db:seed', ['--force' => true]);

$categoryId = (int) DB::table('categories')->orderBy('id')->value('id');

/**
 * Kirim satu request lewat HTTP kernel seperti public/index.php.
 *
 * @param  array<string, mixed>  $params
 * @param  array<string, string>  $cookies
 * @param  array<string, string>  $headers
 */
function send(Kernel $kernel, string $method, string $uri, array $params = [], array $cookies = [], array $headers = []): Response
{
    $server = [];
    foreach ($headers as $name => $value) {
        $server['HTTP_'.strtoupper(str_replace('-', '_', $name))] = $value;
    }

    $request = Request::create($uri, $method, $params, $cookies, [], $server);
    $response = $kernel->handle($request);
    $kernel->terminate($request, $response);

    // Samakan dengan request baru di PHP-FPM: guard auth dan atribut sesi
    // di memori tidak boleh terbawa ke request berikutnya.
    Auth::forgetGuards();
    app('session')->driver()->flush();

    return $response;
}

/**
 * @param  array<string, string>  $jar
 */
function storeCookies(Response $response, array &$jar): void
{
    foreach ($response->headers->getCookies() as $cookie) {
        $jar[$cookie->getName()] = $cookie->getValue();
    }
}

function extractToken(string $html): string
{
    if (preg_match('/name="csrf-token"\s+content="([^"]+)"/', $html, $matches) === 1) {
        return $matches[1];
    }
    if (preg_match('/name="_token"\s+value="([^"]+)"/', $html, $matches) === 1) {
        return $matches[1];
    }

    throw new RuntimeException('Token CSRF tidak ditemukan di halaman.');
}

function assertStatus(Response $response, int $expected, string $scenario): void
{
    if ($response->getStatusCode() !== $expected) {
        throw new RuntimeException(sprintf(
            '%s: status %d, diharapkan %d. Body: %s',
            $scenario,
            $response->getStatusCode(),
            $expected,
            substr($response->getContent(), 0, 300),
        ));
    }
}

/**
 * @param  array<int, int>  $sorted
 */
function percentile(array $sorted, int $percent): float
{
    $index = (int) ceil($percent / 100 * count($sorted)) - 1;

    return (float) $sorted[max(0, $index)];
}

/**
 * @return array{name: string, iterations: int, mean_us: float, p50_us: float, p95_us: float, rps: float}
 */
function measure(string $name, int $iterations, callable $callback, ?callable $after = null): array
{
    $warmup = max(1, intdiv($iterations, 10));
    for ($i = 0; $i < $warmup; $i++) {
        $callback($i);
        if ($after !== null) {
            $after($i);
        }
    }

    $durations = [];
    for ($i = 0; $i < $iterations; $i++) {
        $start = hrtime(true);
        $callback($i);
        $durations[] = hrtime(true) - $start;

        if ($after !== null) {
            $after($i);
        }
    }

    sort($durations);
    $meanNs = array_sum($durations) / count($durations);

    return [
        'name' => $name,
        'iterations' => $iterations,
        'mean_us' => $meanNs / 1000,
        'p50_us' => percentile($durations, 50) / 1000,
        'p95_us' => percentile($durations, 95) / 1000,
        'rps' => 1e9 / $meanNs,
    ];
}

// Login admin sekali, lalu pakai cookie sesi yang sama untuk skenario lain.
$jar = [];

$loginPage = send($kernel, 'GET', '/login');
assertStatus($loginPage, 200, 'GET /login');
storeCookies($loginPage, $jar);

$loginResponse = send($kernel, 'POST', '/login', [
    '_token' => extractToken($loginPage->getContent()),
    'email' => 'admin@example.com',
    'password' => 'password',
], $jar);
assertStatus($loginResponse, 302, 'POST /login');
storeCookies($loginResponse, $jar);

$indexPage = send($kernel, 'GET', '/equipment', [], $jar);
assertStatus($indexPage, 200, 'GET /equipment');
storeCookies($indexPage, $jar);
$csrf = extractToken($indexPage->getContent());

$results = [];

$results[] = measure('GET /login', 2000, function () use ($kernel) {
    assertStatus(send($kernel, 'GET', '/login'), 200, 'GET /login');
});

$results[] = measure('GET /equipment', 2000, function () use ($kernel, &$jar) {
    $response = send($kernel, 'GET', '/equipment', [], $jar);
    storeCookies($response, $jar);
    assertStatus($response, 200, 'GET /equipment');
});

$results[] = measure('GET /api/equipment', 2000, function () use ($kernel, &$jar) {
    $response = send($kernel, 'GET', '/api/equipment', [], $jar, ['Accept' => 'application/json']);
    storeCookies($response, $jar);
    assertStatus($response, 200, 'GET /api/equipment');
});

$results[] = measure('GET /api/equipment?filter', 2000, function () use ($kernel, &$jar) {
    $response = send($kernel, 'GET', '/api/equipment?search=laptop&status=aktif', [], $jar, ['Accept' => 'application/json']);
    storeCookies($response, $jar);
    assertStatus($response, 200, 'GET /api/equipment?filter');
});

$results[] = measure('POST /equipment', 500, function (int $i) use ($kernel, &$jar, $csrf, $categoryId) {
    $response = send($kernel, 'POST', '/equipment', [
        '_token' => $csrf,
        'code' => sprintf('BENCH-%06d', $i),
        'name' => 'Peralatan Benchmark',
        'category_id' => $categoryId,
        'status' => 'aktif',
    ], $jar);
    storeCookies($response, $jar);
    assertStatus($response, 302, 'POST /equipment');
}, function (int $i) {
    $deleted = DB::table('equipment')->where('code', sprintf('BENCH-%06d', $i))->delete();
    if ($deleted !== 1) {
        throw new RuntimeException(sprintf('POST /equipment tidak menyimpan data (iterasi %d).', $i));
    }
});

$appVersion = $app->version();
$phpVersion = PHP_VERSION;

echo "PHP benchmark (Laravel {$appVersion}, PHP {$phpVersion}, SQLite in-memory, request berurutan)\n";
printf("%-24s %7s %10s %10s %10s %11s\n", 'skenario', 'iterasi', 'mean_us', 'p50_us', 'p95_us', 'req/s');
echo str_repeat('-', 78)."\n";

foreach ($results as $row) {
    printf(
        "%-24s %7d %10.1f %10.1f %10.1f %11.0f\n",
        $row['name'],
        $row['iterations'],
        $row['mean_us'],
        $row['p50_us'],
        $row['p95_us'],
        $row['rps'],
    );
}
