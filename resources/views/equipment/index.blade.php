@extends('layouts.app', ['title' => 'Daftar Peralatan — Katalog Peralatan Kantor'])

@section('content')
    <div class="mb-6 flex flex-wrap items-end justify-between gap-4">
        <div>
            <h1 class="text-2xl font-extrabold tracking-tight text-slate-900 sm:text-3xl">Daftar Peralatan</h1>
            <p class="mt-1 text-sm text-slate-500">
                @if (auth()->user()->isAdmin())
                    Anda masuk sebagai <span class="font-semibold text-emerald-700">admin</span> dan dapat mengelola data peralatan.
                @else
                    Anda masuk sebagai <span class="font-semibold text-sky-700">viewer</span> dan hanya dapat melihat data peralatan.
                @endif
            </p>
        </div>

        @can('create', \App\Models\Equipment::class)
            <a href="{{ route('equipment.create') }}"
               class="inline-flex items-center gap-2 rounded-xl bg-emerald-600 px-4 py-2.5 font-semibold text-white shadow-sm transition hover:bg-emerald-700 focus-visible:outline-none focus-visible:ring-4 focus-visible:ring-emerald-500/30 active:bg-emerald-800">
                <svg class="h-5 w-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2.2" aria-hidden="true">
                    <path stroke-linecap="round" d="M12 4v16m8-8H4" />
                </svg>
                Tambah Peralatan
            </a>
        @endcan
    </div>

    {{-- Pencarian & filter (AJAX) --}}
    <div id="toolbar" class="mb-6 scroll-mt-20 rounded-3xl bg-white p-4 shadow-card ring-1 ring-slate-200/70 sm:p-5">
        <div class="grid gap-4 lg:grid-cols-12 lg:items-end">
            <div class="lg:col-span-4">
                <label for="search" class="mb-1.5 block text-xs font-semibold uppercase tracking-wide text-slate-500">Cari</label>
                <div class="relative">
                    <span class="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-slate-400" aria-hidden="true">
                        <svg class="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                            <path stroke-linecap="round" stroke-linejoin="round" d="M21 21l-4.35-4.35M17 10.5a6.5 6.5 0 11-13 0 6.5 6.5 0 0113 0z" />
                        </svg>
                    </span>
                    <input id="search" type="text" inputmode="search" enterkeyhint="search" autocomplete="off"
                           placeholder="Cari kode atau nama peralatan..."
                           aria-label="Cari kode atau nama peralatan"
                           class="w-full rounded-xl border border-slate-300 bg-white py-2.5 pl-9 pr-9 text-sm text-slate-900 placeholder:text-slate-400 outline-none transition focus:border-emerald-500 focus:ring-4 focus:ring-emerald-500/15">
                    <button id="search-clear" type="button" aria-label="Hapus pencarian"
                            class="absolute right-2.5 top-1/2 hidden -translate-y-1/2 rounded-md p-1 text-slate-400 transition hover:bg-slate-100 hover:text-slate-600 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-emerald-500/40">
                        <svg class="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2" aria-hidden="true">
                            <path stroke-linecap="round" d="M6 18L18 6M6 6l12 12" />
                        </svg>
                    </button>
                </div>
            </div>

            <div class="lg:col-span-3">
                <label for="filter-category" class="mb-1.5 block text-xs font-semibold uppercase tracking-wide text-slate-500">Kategori</label>
                <div class="relative">
                    <select id="filter-category"
                            class="w-full appearance-none rounded-xl border border-slate-300 bg-white px-3.5 py-2.5 pr-10 text-sm text-slate-900 outline-none transition focus:border-emerald-500 focus:ring-4 focus:ring-emerald-500/15">
                        <option value="">Semua kategori</option>
                        @foreach ($categories as $category)
                            <option value="{{ $category->id }}">{{ $category->name }}</option>
                        @endforeach
                    </select>
                    <svg class="pointer-events-none absolute right-3 top-1/2 h-5 w-5 -translate-y-1/2 text-slate-400" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2" aria-hidden="true">
                        <path stroke-linecap="round" stroke-linejoin="round" d="M19 9l-7 7-7-7" />
                    </svg>
                </div>
            </div>

            <div class="lg:col-span-3">
                <span class="mb-1.5 block text-xs font-semibold uppercase tracking-wide text-slate-500">Status</span>
                <div class="grid grid-cols-3 gap-1 rounded-xl bg-slate-100 p-1" role="group" aria-label="Filter status">
                    <button type="button" data-status="" aria-pressed="true"
                            class="status-filter rounded-lg px-2 py-2 text-xs font-semibold transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-emerald-500/40">Semua</button>
                    <button type="button" data-status="aktif" aria-pressed="false"
                            class="status-filter rounded-lg px-2 py-2 text-xs font-semibold transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-emerald-500/40">Aktif</button>
                    <button type="button" data-status="nonaktif" aria-pressed="false"
                            class="status-filter rounded-lg px-2 py-2 text-xs font-semibold transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-emerald-500/40">Nonaktif</button>
                </div>
            </div>

            <div class="lg:col-span-2">
                <button id="btn-reset" type="button" disabled
                        class="inline-flex w-full items-center justify-center gap-1.5 rounded-xl bg-slate-100 px-4 py-2.5 text-sm font-semibold text-slate-600 transition hover:bg-slate-200 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-slate-400 disabled:cursor-not-allowed disabled:opacity-40">
                    <svg class="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2" aria-hidden="true">
                        <path stroke-linecap="round" stroke-linejoin="round" d="M4 4v5h5M20 20v-5h-5M5 9a8 8 0 0114-3l1 2M19 15a8 8 0 01-14 3l-1-2" />
                    </svg>
                    Reset
                </button>
            </div>
        </div>
    </div>

    {{-- Ringkasan (dihitung dari hasil filter di API) --}}
    <div id="stats" class="mb-6 hidden grid-cols-3 gap-3 sm:gap-4" aria-live="polite">
        <div class="rounded-2xl bg-white p-4 shadow-card ring-1 ring-slate-200/70 sm:p-5">
            <p class="text-xs font-semibold uppercase tracking-wide text-slate-500">Total Peralatan</p>
            <p id="stat-total" class="mt-1 text-2xl font-extrabold tracking-tight text-slate-900 sm:text-3xl">–</p>
        </div>
        <div class="rounded-2xl bg-white p-4 shadow-card ring-1 ring-slate-200/70 sm:p-5">
            <p class="flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wide text-slate-500">
                <span class="h-2 w-2 rounded-full bg-emerald-500" aria-hidden="true"></span> Aktif
            </p>
            <p id="stat-aktif" class="mt-1 text-2xl font-extrabold tracking-tight text-emerald-700 sm:text-3xl">–</p>
        </div>
        <div class="rounded-2xl bg-white p-4 shadow-card ring-1 ring-slate-200/70 sm:p-5">
            <p class="flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wide text-slate-500">
                <span class="h-2 w-2 rounded-full bg-slate-400" aria-hidden="true"></span> Nonaktif
            </p>
            <p id="stat-nonaktif" class="mt-1 text-2xl font-extrabold tracking-tight text-slate-600 sm:text-3xl">–</p>
        </div>
    </div>

    <div class="overflow-hidden rounded-3xl bg-white shadow-card ring-1 ring-slate-200/70">
        {{-- Info hasil + indikator memuat saat filter berubah --}}
        <div id="list-info" class="hidden items-center justify-between gap-3 border-b border-slate-100 px-4 py-3 sm:px-6">
            <p id="result-info" class="text-xs font-medium text-slate-500 sm:text-sm"></p>
            <span id="list-spinner" class="hidden items-center gap-1.5 text-xs font-medium text-emerald-700">
                <svg class="h-3.5 w-3.5 animate-spin" fill="none" viewBox="0 0 24 24" aria-hidden="true">
                    <circle class="opacity-25" cx="12" cy="12" r="10" stroke="currentColor" stroke-width="4"></circle>
                    <path class="opacity-75" fill="currentColor" d="M4 12a8 8 0 018-8v4a4 4 0 00-4 4H4z"></path>
                </svg>
                Memuat&hellip;
            </span>
        </div>

        {{-- Status memuat: skeleton --}}
        <div id="state-loading" class="px-6 py-8" role="status" aria-label="Memuat data peralatan">
            <div class="animate-pulse space-y-4">
                @for ($i = 0; $i < 5; $i++)
                    <div class="flex items-center gap-4">
                        <div class="h-4 w-20 rounded bg-slate-200"></div>
                        <div class="h-4 flex-1 rounded bg-slate-200"></div>
                        <div class="hidden h-4 w-28 rounded bg-slate-200 sm:block"></div>
                        <div class="h-6 w-16 rounded-full bg-slate-200"></div>
                    </div>
                @endfor
            </div>
            <p class="mt-6 text-center text-sm text-slate-500">Memuat data peralatan&hellip;</p>
        </div>

        {{-- Status gagal memuat --}}
        <div id="state-error" class="hidden px-6 py-14 text-center">
            <span class="mx-auto flex h-14 w-14 items-center justify-center rounded-full bg-red-50 ring-1 ring-red-100" aria-hidden="true">
                <svg class="h-7 w-7 text-red-500" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.8">
                    <path stroke-linecap="round" stroke-linejoin="round" d="M12 9v2m0 4h.01M10.3 3.9L1.8 18a2 2 0 001.7 3h17a2 2 0 001.7-3L13.7 3.9a2 2 0 00-3.4 0z" />
                </svg>
            </span>
            <p class="mt-4 font-semibold text-slate-800">Data peralatan gagal dimuat.</p>
            <p class="mt-1 text-sm text-slate-500">Periksa koneksi Anda, lalu coba lagi.</p>
            <button id="btn-retry" type="button"
                    class="mt-5 inline-flex items-center gap-2 rounded-xl bg-slate-900 px-4 py-2.5 text-sm font-semibold text-white transition hover:bg-slate-700 focus-visible:outline-none focus-visible:ring-4 focus-visible:ring-slate-500/30">
                <svg class="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2" aria-hidden="true">
                    <path stroke-linecap="round" stroke-linejoin="round" d="M4 4v5h5M20 20v-5h-5M5 9a8 8 0 0114-3l1 2M19 15a8 8 0 01-14 3l-1-2" />
                </svg>
                Coba Lagi
            </button>
        </div>

        {{-- Status data kosong (belum ada data / tidak ada hasil filter) --}}
        <div id="state-empty" class="hidden px-6 py-14 text-center">
            <span class="mx-auto flex h-14 w-14 items-center justify-center rounded-full bg-emerald-50 ring-1 ring-emerald-100" aria-hidden="true">
                <svg class="h-7 w-7 text-emerald-600" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.8">
                    <path stroke-linecap="round" stroke-linejoin="round" d="M20 7l-8-4-8 4m16 0v10l-8 4m8-14l-8 4m-8-4v10l8 4m0-10V3m0 14v4" />
                </svg>
            </span>
            <p id="empty-title" class="mt-4 font-semibold text-slate-800">Belum ada data peralatan.</p>
            <p id="empty-desc" class="mx-auto mt-1 max-w-sm text-sm text-slate-500">
                @if (auth()->user()->isAdmin())
                    Tambahkan peralatan pertama untuk mulai mengisi katalog.
                @else
                    Data akan tampil di sini setelah admin menambahkannya.
                @endif
            </p>
            <div class="mt-5 flex flex-wrap items-center justify-center gap-3">
                <button id="empty-reset" type="button"
                        class="hidden items-center gap-2 rounded-xl bg-slate-900 px-4 py-2.5 text-sm font-semibold text-white transition hover:bg-slate-700 focus-visible:outline-none focus-visible:ring-4 focus-visible:ring-slate-500/30">
                    <svg class="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2" aria-hidden="true">
                        <path stroke-linecap="round" stroke-linejoin="round" d="M4 4v5h5M20 20v-5h-5M5 9a8 8 0 0114-3l1 2M19 15a8 8 0 01-14 3l-1-2" />
                    </svg>
                    Hapus Filter
                </button>
                @can('create', \App\Models\Equipment::class)
                    <a id="empty-create" href="{{ route('equipment.create') }}"
                       class="inline-flex items-center gap-2 rounded-xl bg-emerald-600 px-4 py-2.5 text-sm font-semibold text-white shadow-sm transition hover:bg-emerald-700 focus-visible:outline-none focus-visible:ring-4 focus-visible:ring-emerald-500/30">
                        <svg class="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2.2" aria-hidden="true"><path stroke-linecap="round" d="M12 4v16m8-8H4" /></svg>
                        Tambah Peralatan
                    </a>
                @endcan
            </div>
        </div>

        <div id="list-body" class="transition-opacity duration-150">
            {{-- Tabel data (desktop, diisi JavaScript dari endpoint API) --}}
            <div id="table-wrapper" class="hidden overflow-x-auto max-md:hidden">
                <table class="min-w-full divide-y divide-slate-200 text-sm">
                    <thead class="bg-slate-50 text-left text-xs font-semibold uppercase tracking-wide text-slate-500">
                        <tr>
                            <th scope="col" class="px-6 py-3.5">Kode</th>
                            <th scope="col" class="px-6 py-3.5">Nama</th>
                            <th scope="col" class="px-6 py-3.5">Kategori</th>
                            <th scope="col" class="px-6 py-3.5">Status</th>
                            @if (auth()->user()->isAdmin())
                                <th scope="col" class="px-6 py-3.5 text-right">Aksi</th>
                            @endif
                        </tr>
                    </thead>
                    <tbody id="equipment-rows" class="divide-y divide-slate-100"></tbody>
                </table>
            </div>

            {{-- Kartu data (mobile, diisi JavaScript dari endpoint API) --}}
            <div id="card-wrapper" class="hidden divide-y divide-slate-100 md:hidden"></div>
        </div>
    </div>

    {{-- Pagination (diisi JavaScript) --}}
    <div id="pagination-bar" class="mt-4 hidden flex-wrap items-center justify-between gap-3">
        <p id="pagination-info" class="text-xs text-slate-500 sm:text-sm"></p>
        <nav id="pagination" aria-label="Navigasi halaman" class="flex flex-wrap items-center gap-1"></nav>
    </div>

    {{-- Modal konfirmasi hapus --}}
    @if (auth()->user()->isAdmin())
        <div id="delete-modal" class="fixed inset-0 z-50 hidden items-center justify-center p-4" role="dialog" aria-modal="true" aria-labelledby="delete-modal-title">
            <div id="delete-modal-backdrop" class="absolute inset-0 bg-slate-900/60 backdrop-blur-[2px]"></div>
            <div class="modal-in relative w-full max-w-md rounded-3xl bg-white p-6 shadow-2xl">
                <span class="flex h-12 w-12 items-center justify-center rounded-full bg-red-50 ring-1 ring-red-100" aria-hidden="true">
                    <svg class="h-6 w-6 text-red-600" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.8">
                        <path stroke-linecap="round" stroke-linejoin="round" d="M19 7l-.9 12.1A2 2 0 0116.1 21H7.9a2 2 0 01-2-1.9L5 7m5 4v6m4-6v6M9 7V4a1 1 0 011-1h4a1 1 0 011 1v3M4 7h16" />
                    </svg>
                </span>
                <h2 id="delete-modal-title" class="mt-4 text-lg font-bold text-slate-900">Hapus peralatan ini?</h2>
                <p class="mt-1.5 text-sm text-slate-600">
                    <span id="delete-modal-item" class="font-semibold text-slate-800"></span>
                    akan dihapus permanen. Tindakan ini tidak dapat dibatalkan.
                </p>
                <div class="mt-6 flex flex-col-reverse gap-3 sm:flex-row sm:justify-end">
                    <button id="delete-modal-cancel" type="button"
                            class="rounded-xl bg-slate-100 px-4 py-2.5 font-semibold text-slate-700 transition hover:bg-slate-200 focus-visible:outline-none focus-visible:ring-4 focus-visible:ring-slate-500/25">
                        Batal
                    </button>
                    <form id="delete-modal-form" method="POST" action="">
                        @csrf
                        @method('DELETE')
                        <button type="submit"
                                class="w-full rounded-xl bg-red-600 px-4 py-2.5 font-semibold text-white shadow-sm transition hover:bg-red-700 focus-visible:outline-none focus-visible:ring-4 focus-visible:ring-red-500/30 sm:w-auto">
                            Ya, Hapus
                        </button>
                    </form>
                </div>
            </div>
        </div>
    @endif

    <script>
        const config = {
            apiUrl: @json(route('api.equipment.index')),
            isAdmin: @json(auth()->user()->isAdmin()),
            editUrlTemplate: @json(url('/equipment/__ID__/edit')),
            deleteUrlTemplate: @json(url('/equipment/__ID__')),
        };

        const el = (id) => document.getElementById(id);

        const state = {
            search: '',
            categoryId: '',
            status: '',
            page: 1,
            perPage: 8,
            lastPage: 1,
        };

        let controller = null;
        let searchTimer = null;
        let hasLoadedOnce = false;

        function escapeHtml(value) {
            const div = document.createElement('div');
            div.textContent = value ?? '';
            return div.innerHTML;
        }

        function hasActiveFilters() {
            return state.search.trim() !== '' || state.categoryId !== '' || state.status !== '';
        }

        function showState(viewState) {
            ['loading', 'error', 'empty'].forEach((name) => {
                el('state-' + name).classList.toggle('hidden', name !== viewState);
            });

            const showData = viewState === 'table';
            el('table-wrapper').classList.toggle('hidden', !showData);
            el('card-wrapper').classList.toggle('hidden', !showData);
            el('list-info').classList.toggle('hidden', !showData);
            el('list-info').classList.toggle('flex', showData);

            const showStats = showData || viewState === 'empty';
            el('stats').classList.toggle('hidden', !showStats);
            el('stats').classList.toggle('grid', showStats);
        }

        function setLoadingIndicator(loading) {
            const spinner = el('list-spinner');
            spinner.classList.toggle('hidden', !loading);
            spinner.classList.toggle('flex', loading);
            el('list-body').classList.toggle('opacity-50', loading);
            el('list-body').classList.toggle('pointer-events-none', loading);
        }

        function updateFilterControls() {
            el('search-clear').classList.toggle('hidden', state.search === '');
            el('btn-reset').disabled = !hasActiveFilters();

            document.querySelectorAll('.status-filter').forEach((button) => {
                const active = button.dataset.status === state.status;
                button.classList.toggle('bg-white', active);
                button.classList.toggle('text-emerald-700', active);
                button.classList.toggle('shadow-sm', active);
                button.classList.toggle('ring-1', active);
                button.classList.toggle('ring-slate-200', active);
                button.classList.toggle('text-slate-500', !active);
                button.classList.toggle('hover:text-slate-700', !active);
                button.setAttribute('aria-pressed', active ? 'true' : 'false');
            });
        }

        function statusBadge(status) {
            if (status === 'aktif') {
                return '<span class="inline-flex items-center gap-1.5 rounded-full bg-emerald-100 px-2.5 py-1 text-xs font-semibold text-emerald-800 ring-1 ring-emerald-200"><span class="h-1.5 w-1.5 rounded-full bg-emerald-500" aria-hidden="true"></span>Aktif</span>';
            }
            return '<span class="inline-flex items-center gap-1.5 rounded-full bg-slate-100 px-2.5 py-1 text-xs font-semibold text-slate-600 ring-1 ring-slate-200"><span class="h-1.5 w-1.5 rounded-full bg-slate-400" aria-hidden="true"></span>Nonaktif</span>';
        }

        function categoryChip(category) {
            return `<span class="inline-block rounded-lg bg-slate-100 px-2.5 py-1 text-xs font-medium text-slate-700 ring-1 ring-slate-200/80">${escapeHtml(category)}</span>`;
        }

        function actionButtons(item) {
            if (!config.isAdmin) return '';

            const editUrl = config.editUrlTemplate.replace('__ID__', item.id);

            return `
                <a href="${editUrl}" aria-label="Ubah ${escapeHtml(item.name)}"
                   class="inline-flex items-center gap-1.5 rounded-lg bg-sky-50 px-3 py-1.5 font-semibold text-sky-700 ring-1 ring-sky-100 transition hover:bg-sky-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-sky-500">
                    <svg class="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" d="M11 5H6a2 2 0 00-2 2v11a2 2 0 002 2h11a2 2 0 002-2v-5m-1.4-9.4a2 2 0 112.8 2.8L12 15l-4 1 1-4 8.6-8.4z" /></svg>
                    Ubah
                </a>
                <button type="button" data-delete-id="${item.id}" data-delete-label="${escapeHtml(item.code)} — ${escapeHtml(item.name)}"
                        aria-label="Hapus ${escapeHtml(item.name)}"
                        class="inline-flex items-center gap-1.5 rounded-lg bg-red-50 px-3 py-1.5 font-semibold text-red-700 ring-1 ring-red-100 transition hover:bg-red-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-red-500">
                    <svg class="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" d="M19 7l-.9 12.1A2 2 0 0116.1 21H7.9a2 2 0 01-2-1.9L5 7m5 4v6m4-6v6M9 7V4a1 1 0 011-1h4a1 1 0 011 1v3M4 7h16" /></svg>
                    Hapus
                </button>`;
        }

        function renderItems(items) {
            el('equipment-rows').innerHTML = items.map((item, index) => `
                <tr class="transition hover:bg-emerald-50/50 ${index % 2 === 1 ? 'bg-slate-50/60' : ''}">
                    <td class="whitespace-nowrap px-6 py-4"><span class="rounded-md bg-slate-100 px-2 py-1 font-mono text-[13px] font-semibold text-slate-700">${escapeHtml(item.code)}</span></td>
                    <td class="px-6 py-4 font-medium text-slate-800">${escapeHtml(item.name)}</td>
                    <td class="whitespace-nowrap px-6 py-4">${categoryChip(item.category)}</td>
                    <td class="whitespace-nowrap px-6 py-4">${statusBadge(item.status)}</td>
                    ${config.isAdmin ? `<td class="whitespace-nowrap px-6 py-4"><div class="flex justify-end gap-2">${actionButtons(item)}</div></td>` : ''}
                </tr>
            `).join('');

            el('card-wrapper').innerHTML = items.map((item) => `
                <article class="p-4">
                    <div class="flex items-start justify-between gap-3">
                        <div class="min-w-0">
                            <h2 class="truncate font-semibold text-slate-800">${escapeHtml(item.name)}</h2>
                            <p class="mt-1"><span class="rounded-md bg-slate-100 px-2 py-0.5 font-mono text-xs font-semibold text-slate-700">${escapeHtml(item.code)}</span></p>
                        </div>
                        ${statusBadge(item.status)}
                    </div>
                    <div class="mt-3 flex flex-wrap items-center justify-between gap-3">
                        ${categoryChip(item.category)}
                        ${config.isAdmin ? `<div class="flex gap-2">${actionButtons(item)}</div>` : ''}
                    </div>
                </article>
            `).join('');

            document.querySelectorAll('[data-delete-id]').forEach((button) => {
                button.addEventListener('click', () => openDeleteModal(button));
            });
        }

        function pageNumbers(current, last) {
            if (last <= 7) {
                return Array.from({ length: last }, (_, i) => i + 1);
            }

            const pages = [1];
            const start = Math.max(2, current - 1);
            const end = Math.min(last - 1, current + 1);

            if (start > 2) pages.push('…');
            for (let page = start; page <= end; page++) pages.push(page);
            if (end < last - 1) pages.push('…');
            pages.push(last);

            return pages;
        }

        function renderPagination(meta) {
            const bar = el('pagination-bar');
            const nav = el('pagination');

            if (!meta || !meta.last_page || meta.last_page <= 1) {
                bar.classList.add('hidden');
                bar.classList.remove('flex');
                nav.innerHTML = '';
                el('pagination-info').textContent = '';
                return;
            }

            bar.classList.remove('hidden');
            bar.classList.add('flex');
            el('pagination-info').textContent = `Halaman ${meta.current_page} dari ${meta.last_page}`;

            const button = (label, page, { disabled = false, active = false, aria = '' } = {}) => {
                const classes = active
                    ? 'bg-emerald-600 text-white shadow-sm ring-1 ring-emerald-600'
                    : 'bg-white text-slate-600 ring-1 ring-slate-200 hover:bg-slate-50';

                return `<button type="button" data-page="${page}" ${disabled ? 'disabled' : ''} ${aria}
                        class="inline-flex h-9 min-w-9 items-center justify-center rounded-lg px-3 text-sm font-semibold transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-emerald-500/40 ${classes} ${disabled ? 'cursor-not-allowed opacity-40' : ''}">${label}</button>`;
            };

            const prevIcon = '<svg class="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2.2" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" d="M15 19l-7-7 7-7" /></svg>';
            const nextIcon = '<svg class="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2.2" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" d="M9 5l7 7-7 7" /></svg>';

            let html = button(prevIcon, meta.current_page - 1, {
                disabled: meta.current_page <= 1,
                aria: 'aria-label="Halaman sebelumnya"',
            });

            pageNumbers(meta.current_page, meta.last_page).forEach((page) => {
                if (page === '…') {
                    html += '<span class="inline-flex h-9 w-9 items-center justify-center text-sm text-slate-400" aria-hidden="true">…</span>';
                } else {
                    html += button(page, page, {
                        active: page === meta.current_page,
                        aria: page === meta.current_page ? 'aria-current="page"' : `aria-label="Halaman ${page}"`,
                    });
                }
            });

            html += button(nextIcon, meta.current_page + 1, {
                disabled: meta.current_page >= meta.last_page,
                aria: 'aria-label="Halaman berikutnya"',
            });

            nav.innerHTML = html;
        }

        function updateEmptyState() {
            const filtered = hasActiveFilters();
            el('empty-title').textContent = filtered
                ? 'Tidak ada peralatan yang cocok.'
                : 'Belum ada data peralatan.';
            el('empty-desc').textContent = filtered
                ? 'Coba ubah kata kunci pencarian atau hapus filter yang aktif.'
                : (config.isAdmin
                    ? 'Tambahkan peralatan pertama untuk mulai mengisi katalog.'
                    : 'Data akan tampil di sini setelah admin menambahkannya.');

            const resetButton = el('empty-reset');
            resetButton.classList.toggle('hidden', !filtered);
            resetButton.classList.toggle('inline-flex', filtered);

            const createLink = el('empty-create');
            if (createLink) {
                createLink.classList.toggle('hidden', filtered);
            }
        }

        let lastFocused = null;

        function openDeleteModal(button) {
            const modal = el('delete-modal');
            if (!modal) return;
            lastFocused = button;
            el('delete-modal-item').textContent = button.dataset.deleteLabel;
            el('delete-modal-form').action = config.deleteUrlTemplate.replace('__ID__', button.dataset.deleteId);
            modal.classList.remove('hidden');
            modal.classList.add('flex');
            el('delete-modal-cancel').focus();
        }

        function closeDeleteModal() {
            const modal = el('delete-modal');
            if (!modal) return;
            modal.classList.add('hidden');
            modal.classList.remove('flex');
            lastFocused?.focus();
        }

        if (config.isAdmin) {
            el('delete-modal-cancel').addEventListener('click', closeDeleteModal);
            el('delete-modal-backdrop').addEventListener('click', closeDeleteModal);
            document.addEventListener('keydown', (event) => {
                if (event.key === 'Escape') closeDeleteModal();
            });
        }

        function buildQueryString() {
            const params = new URLSearchParams();

            if (state.search.trim() !== '') params.set('search', state.search.trim());
            if (state.categoryId !== '') params.set('category_id', state.categoryId);
            if (state.status !== '') params.set('status', state.status);
            if (state.page > 1) params.set('page', state.page);
            params.set('per_page', state.perPage);

            return params.toString();
        }

        async function loadEquipment({ resetPage = false, scrollToList = false } = {}) {
            if (resetPage) state.page = 1;
            updateFilterControls();

            if (controller) controller.abort();
            controller = new AbortController();

            const hasVisibleList = !el('table-wrapper').classList.contains('hidden')
                || !el('card-wrapper').classList.contains('hidden');

            if (hasVisibleList) {
                setLoadingIndicator(true);
            } else {
                showState('loading');
            }

            try {
                // Data daftar diambil melalui request HTTP (AJAX) ke endpoint REST API.
                const response = await fetch(`${config.apiUrl}?${buildQueryString()}`, {
                    headers: { 'Accept': 'application/json', 'X-Requested-With': 'XMLHttpRequest' },
                    credentials: 'same-origin',
                    signal: controller.signal,
                });

                if (!response.ok) {
                    throw new Error('HTTP ' + response.status);
                }

                const payload = await response.json();
                const items = payload.data ?? [];
                const meta = payload.meta ?? {};
                const summary = payload.summary ?? { total: 0, aktif: 0, nonaktif: 0 };

                hasLoadedOnce = true;
                state.lastPage = meta.last_page ?? 1;

                // Halaman di luar jangkauan (mis. setelah filter berubah): pindah ke halaman terakhir.
                if (items.length === 0 && state.page > 1 && state.page > state.lastPage) {
                    state.page = Math.max(1, state.lastPage);
                    return loadEquipment();
                }

                el('stat-total').textContent = summary.total ?? 0;
                el('stat-aktif').textContent = summary.aktif ?? 0;
                el('stat-nonaktif').textContent = summary.nonaktif ?? 0;

                setLoadingIndicator(false);

                if (items.length === 0) {
                    renderPagination(meta);
                    updateEmptyState();
                    showState('empty');
                    return;
                }

                renderItems(items);
                renderPagination(meta);
                el('result-info').textContent = meta.from && meta.to
                    ? `Menampilkan ${meta.from}–${meta.to} dari ${meta.total} peralatan`
                    : `${items.length} peralatan`;
                showState('table');

                if (scrollToList) {
                    el('toolbar').scrollIntoView({ behavior: 'smooth', block: 'start' });
                }
            } catch (error) {
                if (error.name === 'AbortError') return;
                setLoadingIndicator(false);
                renderPagination(null);
                showState('error');
            }
        }

        function resetFilters() {
            state.search = '';
            state.categoryId = '';
            state.status = '';
            el('search').value = '';
            el('filter-category').value = '';
            loadEquipment({ resetPage: true });
        }

        // Pencarian dengan debounce agar tidak spam request.
        el('search').addEventListener('input', (event) => {
            state.search = event.target.value;
            updateFilterControls();
            clearTimeout(searchTimer);
            searchTimer = setTimeout(() => loadEquipment({ resetPage: true }), 350);
        });

        el('search').addEventListener('keydown', (event) => {
            if (event.key === 'Enter') {
                event.preventDefault();
                clearTimeout(searchTimer);
                loadEquipment({ resetPage: true });
            }
        });

        el('search-clear').addEventListener('click', () => {
            state.search = '';
            el('search').value = '';
            clearTimeout(searchTimer);
            loadEquipment({ resetPage: true });
            el('search').focus();
        });

        el('filter-category').addEventListener('change', (event) => {
            state.categoryId = event.target.value;
            loadEquipment({ resetPage: true });
        });

        document.querySelectorAll('.status-filter').forEach((button) => {
            button.addEventListener('click', () => {
                if (state.status === button.dataset.status) return;
                state.status = button.dataset.status;
                loadEquipment({ resetPage: true });
            });
        });

        el('btn-reset').addEventListener('click', resetFilters);
        el('empty-reset').addEventListener('click', resetFilters);
        el('btn-retry').addEventListener('click', () => loadEquipment());

        el('pagination').addEventListener('click', (event) => {
            const button = event.target.closest('button[data-page]');
            if (!button || button.disabled) return;

            const page = Number(button.dataset.page);
            if (!Number.isInteger(page) || page < 1 || page === state.page) return;

            state.page = page;
            loadEquipment({ scrollToList: true });
        });

        loadEquipment();
    </script>
@endsection
