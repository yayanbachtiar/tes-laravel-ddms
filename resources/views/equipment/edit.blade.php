@extends('layouts.app', ['title' => 'Ubah Peralatan — Katalog Peralatan Kantor'])

@section('content')
    <div class="mx-auto max-w-2xl rounded-2xl bg-white p-8 shadow">
        <h1 class="text-2xl font-bold">Ubah Peralatan</h1>
        <p class="mt-1 text-sm text-slate-500">
            Mengubah data <span class="font-mono font-medium">{{ $equipment->code }}</span>.
            Kode boleh tetap sama selama tidak dipakai peralatan lain.
        </p>

        <form method="POST" action="{{ route('equipment.update', $equipment) }}" class="mt-6" novalidate>
            @csrf
            @method('PUT')
            @include('equipment._form', ['submitLabel' => 'Simpan Perubahan'])
        </form>
    </div>
@endsection
