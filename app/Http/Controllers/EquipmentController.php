<?php

namespace App\Http\Controllers;

use App\Http\Requests\EquipmentRequest;
use App\Models\Category;
use App\Models\Equipment;
use Illuminate\Http\RedirectResponse;
use Illuminate\Support\Facades\Gate;
use Illuminate\View\View;

class EquipmentController extends Controller
{
    /**
     * Halaman daftar. Data dimuat di sisi klien melalui endpoint API
     * (GET /api/equipment) sesuai ketentuan tes.
     */
    public function index(): View
    {
        Gate::authorize('viewAny', Equipment::class);

        return view('equipment.index', [
            'categories' => Category::orderBy('name')->get(),
        ]);
    }

    public function create(): View
    {
        Gate::authorize('create', Equipment::class);

        return view('equipment.create', [
            'categories' => Category::orderBy('name')->get(),
            'equipment' => new Equipment(['status' => Equipment::STATUS_AKTIF]),
        ]);
    }

    public function store(EquipmentRequest $request): RedirectResponse
    {
        Gate::authorize('create', Equipment::class);

        Equipment::create($request->validated());

        return redirect()
            ->route('equipment.index')
            ->with('success', 'Peralatan berhasil ditambahkan.');
    }

    public function edit(Equipment $equipment): View
    {
        Gate::authorize('update', $equipment);

        return view('equipment.edit', [
            'categories' => Category::orderBy('name')->get(),
            'equipment' => $equipment,
        ]);
    }

    public function update(EquipmentRequest $request, Equipment $equipment): RedirectResponse
    {
        Gate::authorize('update', $equipment);

        $equipment->update($request->validated());

        return redirect()
            ->route('equipment.index')
            ->with('success', 'Peralatan berhasil diperbarui.');
    }

    public function destroy(Equipment $equipment): RedirectResponse
    {
        Gate::authorize('delete', $equipment);

        $equipment->delete();

        return redirect()
            ->route('equipment.index')
            ->with('success', 'Peralatan berhasil dihapus.');
    }
}
