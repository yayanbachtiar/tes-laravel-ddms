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

    {{-- Ringkasan (dihitung dari data API) --}}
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

        {{-- Status data kosong --}}
        <div id="state-empty" class="hidden px-6 py-14 text-center">
            <span class="mx-auto flex h-14 w-14 items-center justify-center rounded-full bg-emerald-50 ring-1 ring-emerald-100" aria-hidden="true">
                <svg class="h-7 w-7 text-emerald-600" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.8">
                    <path stroke-linecap="round" stroke-linejoin="round" d="M20 7l-8-4-8 4m16 0v10l-8 4m8-14l-8 4m-8-4v10l8 4m0-10V3m0 14v4" />
                </svg>
            </span>
            <p class="mt-4 font-semibold text-slate-800">Belum ada data peralatan.</p>
            <p class="mx-auto mt-1 max-w-sm text-sm text-slate-500">
                @if (auth()->user()->isAdmin())
                    Tambahkan peralatan pertama untuk mulai mengisi katalog.
                @else
                    Data akan tampil di sini setelah admin menambahkannya.
                @endif
            </p>
            @can('create', \App\Models\Equipment::class)
                <a href="{{ route('equipment.create') }}"
                   class="mt-5 inline-flex items-center gap-2 rounded-xl bg-emerald-600 px-4 py-2.5 text-sm font-semibold text-white shadow-sm transition hover:bg-emerald-700 focus-visible:outline-none focus-visible:ring-4 focus-visible:ring-emerald-500/30">
                    <svg class="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2.2" aria-hidden="true"><path stroke-linecap="round" d="M12 4v16m8-8H4" /></svg>
                    Tambah Peralatan
                </a>
            @endcan
        </div>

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

        function escapeHtml(value) {
            const div = document.createElement('div');
            div.textContent = value ?? '';
            return div.innerHTML;
        }

        function showState(state) {
            ['loading', 'error', 'empty'].forEach((name) => {
                el('state-' + name).classList.toggle('hidden', name !== state);
            });
            const showData = state === 'table';
            el('table-wrapper').classList.toggle('hidden', !showData);
            el('card-wrapper').classList.toggle('hidden', !showData);
            el('stats').classList.toggle('hidden', !showData);
            el('stats').classList.toggle('grid', showData);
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
            el('stat-total').textContent = items.length;
            el('stat-aktif').textContent = items.filter((i) => i.status === 'aktif').length;
            el('stat-nonaktif').textContent = items.filter((i) => i.status !== 'aktif').length;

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

        async function loadEquipment() {
            showState('loading');

            try {
                // Data daftar diambil melalui request HTTP ke endpoint REST API.
                const response = await fetch(config.apiUrl, {
                    headers: { 'Accept': 'application/json', 'X-Requested-With': 'XMLHttpRequest' },
                    credentials: 'same-origin',
                });

                if (!response.ok) {
                    throw new Error('HTTP ' + response.status);
                }

                const payload = await response.json();
                const items = payload.data ?? [];

                if (items.length === 0) {
                    showState('empty');
                    return;
                }

                renderItems(items);
                showState('table');
            } catch (error) {
                showState('error');
            }
        }

        el('btn-retry').addEventListener('click', loadEquipment);
        loadEquipment();
    </script>
@endsection
