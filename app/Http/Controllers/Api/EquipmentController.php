<?php

namespace App\Http\Controllers\Api;

use App\Http\Controllers\Controller;
use App\Models\Equipment;
use Illuminate\Http\JsonResponse;
use Illuminate\Support\Facades\Gate;

class EquipmentController extends Controller
{
    /**
     * Daftar peralatan dalam format JSON.
     * Hanya untuk pengguna terautentikasi (middleware EnsureApiAuthenticated).
     */
    public function index(): JsonResponse
    {
        Gate::authorize('viewAny', Equipment::class);

        $equipment = Equipment::with('category')
            ->orderBy('code')
            ->get()
            ->map(fn (Equipment $item) => [
                'id' => $item->id,
                'code' => $item->code,
                'name' => $item->name,
                'category' => $item->category?->name,
                'category_id' => $item->category_id,
                'status' => $item->status,
            ]);

        return response()->json(['data' => $equipment]);
    }
}
