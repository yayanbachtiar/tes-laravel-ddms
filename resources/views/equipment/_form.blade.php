<div class="space-y-5">
    <div>
        <label for="code" class="mb-1 block text-sm font-medium">Kode Peralatan <span class="text-red-500">*</span></label>
        <input id="code" name="code" type="text" value="{{ old('code', $equipment->code) }}" required
               class="w-full rounded-lg border px-3 py-2 font-mono outline-none focus:border-emerald-500 focus:ring-2 focus:ring-emerald-200 {{ $errors->has('code') ? 'border-red-400' : 'border-slate-300' }}"
               placeholder="Contoh: ELK-001">
        @error('code')
            <p class="mt-1 text-sm text-red-600">{{ $message }}</p>
        @enderror
    </div>

    <div>
        <label for="name" class="mb-1 block text-sm font-medium">Nama Peralatan <span class="text-red-500">*</span></label>
        <input id="name" name="name" type="text" value="{{ old('name', $equipment->name) }}" required
               class="w-full rounded-lg border px-3 py-2 outline-none focus:border-emerald-500 focus:ring-2 focus:ring-emerald-200 {{ $errors->has('name') ? 'border-red-400' : 'border-slate-300' }}"
               placeholder="Contoh: Laptop Lenovo ThinkPad">
        @error('name')
            <p class="mt-1 text-sm text-red-600">{{ $message }}</p>
        @enderror
    </div>

    <div>
        <label for="category_id" class="mb-1 block text-sm font-medium">Kategori <span class="text-red-500">*</span></label>
        <select id="category_id" name="category_id" required
                class="w-full rounded-lg border bg-white px-3 py-2 outline-none focus:border-emerald-500 focus:ring-2 focus:ring-emerald-200 {{ $errors->has('category_id') ? 'border-red-400' : 'border-slate-300' }}">
            <option value="">— Pilih kategori —</option>
            @foreach ($categories as $category)
                <option value="{{ $category->id }}"
                    @selected((string) old('category_id', $equipment->category_id) === (string) $category->id)>
                    {{ $category->name }}
                </option>
            @endforeach
        </select>
        @error('category_id')
            <p class="mt-1 text-sm text-red-600">{{ $message }}</p>
        @enderror
    </div>

    <div>
        <span class="mb-2 block text-sm font-medium">Status <span class="text-red-500">*</span></span>
        <div class="flex gap-3">
            @foreach (['aktif' => 'Aktif', 'nonaktif' => 'Nonaktif'] as $value => $label)
                <label class="flex cursor-pointer items-center gap-2 rounded-lg border border-slate-300 px-4 py-2 has-checked:border-emerald-500 has-checked:bg-emerald-50">
                    <input type="radio" name="status" value="{{ $value }}"
                           @checked(old('status', $equipment->status) === $value)
                           class="text-emerald-600 focus:ring-emerald-500">
                    {{ $label }}
                </label>
            @endforeach
        </div>
        @error('status')
            <p class="mt-1 text-sm text-red-600">{{ $message }}</p>
        @enderror
    </div>

    <div class="flex flex-wrap gap-3 pt-2">
        <button type="submit" class="rounded-lg bg-emerald-600 px-5 py-2.5 font-semibold text-white transition hover:bg-emerald-700">
            {{ $submitLabel }}
        </button>
        <a href="{{ route('equipment.index') }}"
           class="rounded-lg bg-slate-100 px-5 py-2.5 font-medium text-slate-700 transition hover:bg-slate-200">
            Batal
        </a>
    </div>
</div>
