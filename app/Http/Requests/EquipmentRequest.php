<?php

namespace App\Http\Requests;

use App\Models\Equipment;
use Illuminate\Foundation\Http\FormRequest;
use Illuminate\Validation\Rule;

class EquipmentRequest extends FormRequest
{
    /**
     * Otorisasi ditangani policy di controller; request ini fokus validasi.
     */
    public function authorize(): bool
    {
        return true;
    }

    /**
     * @return array<string, mixed>
     */
    public function rules(): array
    {
        // Saat update, kode milik data itu sendiri tidak boleh dianggap duplikat.
        $equipment = $this->route('equipment');

        return [
            'code' => [
                'required',
                'string',
                'max:50',
                Rule::unique('equipment', 'code')->ignore($equipment?->id),
            ],
            'name' => ['required', 'string', 'max:255'],
            'category_id' => ['required', 'integer', 'exists:categories,id'],
            'status' => ['required', Rule::in([Equipment::STATUS_AKTIF, Equipment::STATUS_NONAKTIF])],
        ];
    }

    /**
     * @return array<string, string>
     */
    public function messages(): array
    {
        return [
            'code.required' => 'Kode peralatan wajib diisi.',
            'code.unique' => 'Kode peralatan sudah digunakan, gunakan kode lain.',
            'name.required' => 'Nama peralatan wajib diisi.',
            'category_id.required' => 'Kategori wajib dipilih.',
            'category_id.exists' => 'Kategori yang dipilih tidak valid.',
            'status.required' => 'Status wajib dipilih.',
            'status.in' => 'Status harus aktif atau nonaktif.',
        ];
    }
}
