@extends('layouts.app', ['title' => 'Daftar Peralatan — Katalog Peralatan Kantor'])

@section('content')
    <div class="mb-6 flex flex-wrap items-center justify-between gap-3">
        <div>
            <h1 class="text-2xl font-bold">Daftar Peralatan</h1>
            <p class="text-sm text-slate-500">
                @if (auth()->user()->isAdmin())
                    Anda masuk sebagai admin dan dapat mengelola data peralatan.
                @else
                    Anda masuk sebagai viewer dan hanya dapat melihat data peralatan.
                @endif
            </p>
        </div>

        @can('create', \App\Models\Equipment::class)
            <a href="{{ route('equipment.create') }}"
               class="rounded-lg bg-emerald-600 px-4 py-2.5 font-semibold text-white shadow-sm transition hover:bg-emerald-700">
                + Tambah Peralatan
            </a>
        @endcan
    </div>

    <div class="overflow-hidden rounded-2xl bg-white shadow">
        {{-- Status memuat --}}
        <div id="state-loading" class="px-6 py-12 text-center text-slate-500">
            Memuat data peralatan&hellip;
        </div>

        {{-- Status gagal memuat --}}
        <div id="state-error" class="hidden px-6 py-12 text-center">
            <p class="font-medium text-red-600">Data peralatan gagal dimuat.</p>
            <p class="mt-1 text-sm text-slate-500">Periksa koneksi Anda, lalu coba lagi.</p>
            <button id="btn-retry" type="button"
                    class="mt-4 rounded-lg bg-slate-900 px-4 py-2 text-sm font-semibold text-white transition hover:bg-slate-700">
                Coba Lagi
            </button>
        </div>

        {{-- Status data kosong --}}
        <div id="state-empty" class="hidden px-6 py-12 text-center">
            <p class="font-medium text-slate-700">Belum ada data peralatan.</p>
            <p class="mt-1 text-sm text-slate-500">
                @if (auth()->user()->isAdmin())
                    Klik tombol &ldquo;Tambah Peralatan&rdquo; untuk menambahkan data pertama.
                @else
                    Data akan tampil di sini setelah admin menambahkannya.
                @endif
            </p>
        </div>

        {{-- Tabel data (diisi JavaScript dari endpoint API) --}}
        <div id="table-wrapper" class="hidden overflow-x-auto">
            <table class="min-w-full divide-y divide-slate-200 text-sm">
                <thead class="bg-slate-50 text-left text-xs font-semibold uppercase tracking-wide text-slate-500">
                    <tr>
                        <th class="px-6 py-3">Kode</th>
                        <th class="px-6 py-3">Nama</th>
                        <th class="px-6 py-3">Kategori</th>
                        <th class="px-6 py-3">Status</th>
                        @if (auth()->user()->isAdmin())
                            <th class="px-6 py-3 text-right">Aksi</th>
                        @endif
                    </tr>
                </thead>
                <tbody id="equipment-rows" class="divide-y divide-slate-100"></tbody>
            </table>
        </div>
    </div>

    <script>
        const config = {
            apiUrl: @json(route('api.equipment.index')),
            isAdmin: @json(auth()->user()->isAdmin()),
            csrfToken: document.querySelector('meta[name="csrf-token"]').content,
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
            el('table-wrapper').classList.toggle('hidden', state !== 'table');
        }

        function statusBadge(status) {
            if (status === 'aktif') {
                return '<span class="inline-block rounded-full bg-emerald-100 px-2.5 py-0.5 text-xs font-semibold text-emerald-700">Aktif</span>';
            }
            return '<span class="inline-block rounded-full bg-slate-200 px-2.5 py-0.5 text-xs font-semibold text-slate-600">Nonaktif</span>';
        }

        function actionCell(item) {
            if (!config.isAdmin) return '';

            const editUrl = config.editUrlTemplate.replace('__ID__', item.id);
            const deleteUrl = config.deleteUrlTemplate.replace('__ID__', item.id);

            return `
                <td class="whitespace-nowrap px-6 py-4 text-right">
                    <a href="${editUrl}" class="mr-2 rounded-lg bg-sky-50 px-3 py-1.5 font-medium text-sky-700 transition hover:bg-sky-100">Ubah</a>
                    <form method="POST" action="${deleteUrl}" class="inline"
                          onsubmit="return confirm('Hapus peralatan ${escapeHtml(item.code)} — ${escapeHtml(item.name)}? Tindakan ini tidak dapat dibatalkan.')">
                        <input type="hidden" name="_token" value="${config.csrfToken}">
                        <input type="hidden" name="_method" value="DELETE">
                        <button type="submit" class="rounded-lg bg-red-50 px-3 py-1.5 font-medium text-red-700 transition hover:bg-red-100">Hapus</button>
                    </form>
                </td>`;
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

                el('equipment-rows').innerHTML = items.map((item) => `
                    <tr class="transition hover:bg-slate-50">
                        <td class="whitespace-nowrap px-6 py-4 font-mono font-medium">${escapeHtml(item.code)}</td>
                        <td class="px-6 py-4">${escapeHtml(item.name)}</td>
                        <td class="whitespace-nowrap px-6 py-4 text-slate-600">${escapeHtml(item.category)}</td>
                        <td class="whitespace-nowrap px-6 py-4">${statusBadge(item.status)}</td>
                        ${actionCell(item)}
                    </tr>
                `).join('');

                showState('table');
            } catch (error) {
                showState('error');
            }
        }

        el('btn-retry').addEventListener('click', loadEquipment);
        loadEquipment();
    </script>
@endsection
