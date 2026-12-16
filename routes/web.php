<?php

use App\Http\Controllers\Api\EquipmentController as ApiEquipmentController;
use App\Http\Controllers\Auth\LoginController;
use App\Http\Controllers\EquipmentController;
use App\Http\Middleware\EnsureApiAuthenticated;
use Illuminate\Support\Facades\Route;

Route::redirect('/', '/equipment');

Route::middleware('guest')->group(function () {
    Route::get('/login', [LoginController::class, 'create'])->name('login');
    Route::post('/login', [LoginController::class, 'store']);
});

Route::middleware('auth')->group(function () {
    Route::post('/logout', [LoginController::class, 'destroy'])->name('logout');

    Route::resource('equipment', EquipmentController::class)->except(['show']);
});

// Endpoint REST API (JSON). Autentikasi session yang sama dengan web;
// request tanpa login ditolak HTTP 401 oleh EnsureApiAuthenticated.
Route::middleware(EnsureApiAuthenticated::class)
    ->get('/api/equipment', [ApiEquipmentController::class, 'index'])
    ->name('api.equipment.index');
