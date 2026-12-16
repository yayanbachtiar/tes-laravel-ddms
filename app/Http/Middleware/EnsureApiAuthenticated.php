<?php

namespace App\Http\Middleware;

use Closure;
use Illuminate\Http\Request;
use Symfony\Component\HttpFoundation\Response;

/**
 * Endpoint API memakai autentikasi session yang sama dengan web.
 * Request tanpa session login ditolak dengan HTTP 401 (JSON),
 * bukan redirect ke halaman login seperti route web biasa.
 */
class EnsureApiAuthenticated
{
    public function handle(Request $request, Closure $next): Response
    {
        if (! $request->user()) {
            return response()->json(['message' => 'Unauthenticated.'], 401);
        }

        return $next($request);
    }
}
