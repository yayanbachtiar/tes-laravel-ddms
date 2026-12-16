@extends('layouts.app', ['title' => 'Tambah Peralatan — Katalog Peralatan Kantor'])

@section('content')
    <div class="mx-auto max-w-2xl">
        <a href="{{ route('equipment.index') }}"
           class="inline-flex items-center gap-1.5 rounded-lg text-sm font-semibold text-slate-500 transition hover:text-emerald-700 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-emerald-500">
            <svg class="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2.2" aria-hidden="true">
                <path stroke-linecap="round" stroke-linejoin="round" d="M15 19l-7-7 7-7" />
            </svg>
            Kembali ke daftar
        </a>

        <div class="mt-4 rounded-3xl bg-white p-6 shadow-card ring-1 ring-slate-200/70 sm:p-8">
            <h1 class="text-2xl font-extrabold tracking-tight text-slate-900">Tambah Peralatan</h1>
            <p class="mt-1 text-sm text-slate-500">Isi data peralatan baru. Kode harus unik dan belum pernah digunakan.</p>

            <form method="POST" action="{{ route('equipment.store') }}" class="mt-6" novalidate>
                @csrf
                @include('equipment._form', ['submitLabel' => 'Simpan Peralatan'])
            </form>
        </div>
    </div>
@endsection
