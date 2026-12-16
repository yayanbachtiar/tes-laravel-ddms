@extends('layouts.app', ['title' => 'Tambah Peralatan — Katalog Peralatan Kantor'])

@section('content')
    <div class="mx-auto max-w-2xl rounded-2xl bg-white p-8 shadow">
        <h1 class="text-2xl font-bold">Tambah Peralatan</h1>
        <p class="mt-1 text-sm text-slate-500">Isi data peralatan baru. Kode harus unik dan belum pernah digunakan.</p>

        <form method="POST" action="{{ route('equipment.store') }}" class="mt-6" novalidate>
            @csrf
            @include('equipment._form', ['submitLabel' => 'Simpan Peralatan'])
        </form>
    </div>
@endsection
