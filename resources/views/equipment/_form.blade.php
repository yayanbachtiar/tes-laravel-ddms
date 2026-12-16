<div class="grid gap-5 sm:grid-cols-2">
    <div>
        <label for="code" class="mb-1.5 block text-sm font-semibold text-slate-700">
            Kode Peralatan <span class="text-red-500" aria-hidden="true">*</span>
        </label>
        <input id="code" name="code" type="text" value="{{ old('code', $equipment->code) }}" required autofocus
               aria-describedby="code-help{{ $errors->has('code') ? ' code-error' : '' }}"
               class="w-full rounded-xl border bg-white px-3.5 py-2.5 font-mono text-slate-900 placeholder:font-sans placeholder:text-slate-400 outline-none transition focus:border-emerald-500 focus:ring-4 focus:ring-emerald-500/15 {{ $errors->has('code') ? 'border-red-400 bg-red-50/40' : 'border-slate-300' }}"
               placeholder="Contoh: ELK-001">
        <p id="code-help" class="mt-1.5 text-xs text-slate-500">Kode harus unik, tidak boleh sama dengan peralatan lain.</p>
        @error('code')
            <p id="code-error" class="mt-1.5 flex items-center gap-1 text-sm font-medium text-red-600">
                <svg class="h-4 w-4 shrink-0" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" d="M12 9v2m0 4h.01M10.3 3.9L1.8 18a2 2 0 001.7 3h17a2 2 0 001.7-3L13.7 3.9a2 2 0 00-3.4 0z" /></svg>
                {{ $message }}
            </p>
        @enderror
    </div>

    <div>
        <label for="category_id" class="mb-1.5 block text-sm font-semibold text-slate-700">
            Kategori <span class="text-red-500" aria-hidden="true">*</span>
        </label>
        <div class="relative">
            <select id="category_id" name="category_id" required
                    aria-describedby="{{ $errors->has('category_id') ? 'category_id-error' : '' }}"
                    class="w-full appearance-none rounded-xl border bg-white px-3.5 py-2.5 pr-10 text-slate-900 outline-none transition focus:border-emerald-500 focus:ring-4 focus:ring-emerald-500/15 {{ $errors->has('category_id') ? 'border-red-400 bg-red-50/40' : 'border-slate-300' }}">
                <option value="">— Pilih kategori —</option>
                @foreach ($categories as $category)
                    <option value="{{ $category->id }}"
                        @selected((string) old('category_id', $equipment->category_id) === (string) $category->id)>
                        {{ $category->name }}
                    </option>
                @endforeach
            </select>
            <svg class="pointer-events-none absolute right-3 top-1/2 h-5 w-5 -translate-y-1/2 text-slate-400" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2" aria-hidden="true">
                <path stroke-linecap="round" stroke-linejoin="round" d="M19 9l-7 7-7-7" />
            </svg>
        </div>
        @error('category_id')
            <p id="category_id-error" class="mt-1.5 flex items-center gap-1 text-sm font-medium text-red-600">
                <svg class="h-4 w-4 shrink-0" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" d="M12 9v2m0 4h.01M10.3 3.9L1.8 18a2 2 0 001.7 3h17a2 2 0 001.7-3L13.7 3.9a2 2 0 00-3.4 0z" /></svg>
                {{ $message }}
            </p>
        @enderror
    </div>

    <div class="sm:col-span-2">
        <label for="name" class="mb-1.5 block text-sm font-semibold text-slate-700">
            Nama Peralatan <span class="text-red-500" aria-hidden="true">*</span>
        </label>
        <input id="name" name="name" type="text" value="{{ old('name', $equipment->name) }}" required
               aria-describedby="{{ $errors->has('name') ? 'name-error' : '' }}"
               class="w-full rounded-xl border bg-white px-3.5 py-2.5 text-slate-900 placeholder:text-slate-400 outline-none transition focus:border-emerald-500 focus:ring-4 focus:ring-emerald-500/15 {{ $errors->has('name') ? 'border-red-400 bg-red-50/40' : 'border-slate-300' }}"
               placeholder="Contoh: Laptop Lenovo ThinkPad">
        @error('name')
            <p id="name-error" class="mt-1.5 flex items-center gap-1 text-sm font-medium text-red-600">
                <svg class="h-4 w-4 shrink-0" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" d="M12 9v2m0 4h.01M10.3 3.9L1.8 18a2 2 0 001.7 3h17a2 2 0 001.7-3L13.7 3.9a2 2 0 00-3.4 0z" /></svg>
                {{ $message }}
            </p>
        @enderror
    </div>

    <fieldset class="sm:col-span-2">
        <legend class="mb-2 text-sm font-semibold text-slate-700">
            Status <span class="text-red-500" aria-hidden="true">*</span>
        </legend>
        <div class="grid grid-cols-2 gap-3">
            @foreach (['aktif' => ['Aktif', 'Peralatan siap digunakan'], 'nonaktif' => ['Nonaktif', 'Peralatan tidak digunakan']] as $value => [$label, $hint])
                <label class="flex cursor-pointer items-start gap-3 rounded-2xl border border-slate-300 bg-white px-4 py-3 transition hover:border-slate-400 has-checked:border-emerald-500 has-checked:bg-emerald-50 has-checked:ring-4 has-checked:ring-emerald-500/10 has-focus-visible:ring-4 has-focus-visible:ring-emerald-500/25">
                    <input type="radio" name="status" value="{{ $value }}"
                           @checked(old('status', $equipment->status) === $value)
                           class="mt-0.5 h-4 w-4 shrink-0 text-emerald-600 focus:ring-emerald-500">
                    <span>
                        <span class="flex items-center gap-1.5 font-semibold text-slate-800">
                            <span class="h-2 w-2 rounded-full {{ $value === 'aktif' ? 'bg-emerald-500' : 'bg-slate-400' }}" aria-hidden="true"></span>
                            {{ $label }}
                        </span>
                        <span class="mt-0.5 block text-xs text-slate-500">{{ $hint }}</span>
                    </span>
                </label>
            @endforeach
        </div>
        @error('status')
            <p class="mt-1.5 flex items-center gap-1 text-sm font-medium text-red-600">
                <svg class="h-4 w-4 shrink-0" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" d="M12 9v2m0 4h.01M10.3 3.9L1.8 18a2 2 0 001.7 3h17a2 2 0 001.7-3L13.7 3.9a2 2 0 00-3.4 0z" /></svg>
                {{ $message }}
            </p>
        @enderror
    </fieldset>
</div>

<div class="mt-7 flex flex-col-reverse gap-3 border-t border-slate-100 pt-5 sm:flex-row sm:justify-end">
    <a href="{{ route('equipment.index') }}"
       class="inline-flex items-center justify-center rounded-xl bg-slate-100 px-5 py-2.5 font-semibold text-slate-700 transition hover:bg-slate-200 focus-visible:outline-none focus-visible:ring-4 focus-visible:ring-slate-500/25">
        Batal
    </a>
    <button type="submit"
            class="inline-flex items-center justify-center gap-2 rounded-xl bg-emerald-600 px-5 py-2.5 font-semibold text-white shadow-sm transition hover:bg-emerald-700 focus-visible:outline-none focus-visible:ring-4 focus-visible:ring-emerald-500/30 active:bg-emerald-800">
        <svg class="h-5 w-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2.2" aria-hidden="true">
            <path stroke-linecap="round" stroke-linejoin="round" d="M5 13l4 4L19 7" />
        </svg>
        {{ $submitLabel }}
    </button>
</div>
