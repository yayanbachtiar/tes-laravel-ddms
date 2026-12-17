<?php

namespace App\Http\Controllers\Api;

use App\Http\Controllers\Controller;
use App\Models\Equipment;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Gate;
use Illuminate\Validation\Rule;

class EquipmentController extends Controller
{
    /**
     * Daftar peralatan dalam format JSON.
     * Hanya untuk pengguna terautentikasi (middleware EnsureApiAuthenticated).
     *
     * Mendukung query string:
     * - search      : cari pada kode atau nama
     * - category_id : filter kategori
     * - status      : filter status (aktif|nonaktif)
     * - page        : halaman (default 1)
     * - per_page    : jumlah per halaman (default 8, maks 50)
     */
    public function index(Request $request): JsonResponse
    {
        Gate::authorize('viewAny', Equipment::class);

        $validated = $request->validate([
            'search' => ['nullable', 'string', 'max:100'],
            'category_id' => ['nullable', 'integer', 'exists:categories,id'],
            'status' => ['nullable', Rule::in([Equipment::STATUS_AKTIF, Equipment::STATUS_NONAKTIF])],
            'page' => ['nullable', 'integer', 'min:1'],
            'per_page' => ['nullable', 'integer', 'min:1', 'max:50'],
        ]);

        $query = Equipment::query()->with('category');

        $search = trim((string) ($validated['search'] ?? ''));
        if ($search !== '') {
            $query->where(function ($q) use ($search) {
                $q->where('code', 'like', "%{$search}%")
                    ->orWhere('name', 'like', "%{$search}%");
            });
        }

        if (! empty($validated['category_id'])) {
            $query->where('category_id', $validated['category_id']);
        }

        if (! empty($validated['status'])) {
            $query->where('status', $validated['status']);
        }

        // Ringkasan dihitung dari hasil filter (sebelum pagination).
        $summary = (clone $query)
            ->selectRaw(
                'COUNT(*) as total, COALESCE(SUM(CASE WHEN status = ? THEN 1 ELSE 0 END), 0) as aktif, COALESCE(SUM(CASE WHEN status = ? THEN 1 ELSE 0 END), 0) as nonaktif',
                [Equipment::STATUS_AKTIF, Equipment::STATUS_NONAKTIF]
            )
            ->first();

        $perPage = (int) ($validated['per_page'] ?? 8);
        $paginator = $query->orderBy('code')->paginate($perPage)->withQueryString();

        return response()->json([
            'data' => $paginator->getCollection()->map(fn (Equipment $item) => [
                'id' => $item->id,
                'code' => $item->code,
                'name' => $item->name,
                'category' => $item->category?->name,
                'category_id' => $item->category_id,
                'status' => $item->status,
            ])->values(),
            'meta' => [
                'current_page' => $paginator->currentPage(),
                'last_page' => $paginator->lastPage(),
                'per_page' => $paginator->perPage(),
                'total' => $paginator->total(),
                'from' => $paginator->firstItem(),
                'to' => $paginator->lastItem(),
            ],
            'summary' => [
                'total' => (int) $summary->total,
                'aktif' => (int) $summary->aktif,
                'nonaktif' => (int) $summary->nonaktif,
            ],
        ]);
    }
}
