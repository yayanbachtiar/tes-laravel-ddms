@extends('layouts.app', ['title' => 'Masuk — Katalog Peralatan Kantor'])

@section('content')
    <div class="mx-auto max-w-md rounded-2xl bg-white p-8 shadow">
        <h1 class="text-2xl font-bold">Masuk</h1>
        <p class="mt-1 text-sm text-slate-500">Gunakan akun admin atau viewer untuk mengakses katalog.</p>

        <form method="POST" action="{{ route('login') }}" class="mt-6 space-y-4" novalidate>
            @csrf

            <div>
                <label for="email" class="mb-1 block text-sm font-medium">Email</label>
                <input id="email" name="email" type="email" value="{{ old('email') }}" required autofocus
                       class="w-full rounded-lg border px-3 py-2 outline-none focus:border-emerald-500 focus:ring-2 focus:ring-emerald-200 {{ $errors->has('email') ? 'border-red-400' : 'border-slate-300' }}"
                       placeholder="admin@example.com">
                @error('email')
                    <p class="mt-1 text-sm text-red-600">{{ $message }}</p>
                @enderror
            </div>

            <div>
                <label for="password" class="mb-1 block text-sm font-medium">Password</label>
                <input id="password" name="password" type="password" required
                       class="w-full rounded-lg border px-3 py-2 outline-none focus:border-emerald-500 focus:ring-2 focus:ring-emerald-200 {{ $errors->has('password') ? 'border-red-400' : 'border-slate-300' }}"
                       placeholder="••••••••">
                @error('password')
                    <p class="mt-1 text-sm text-red-600">{{ $message }}</p>
                @enderror
            </div>

            <label class="flex items-center gap-2 text-sm text-slate-600">
                <input type="checkbox" name="remember" value="1" class="rounded border-slate-300 text-emerald-600 focus:ring-emerald-500">
                Ingat saya
            </label>

            <button type="submit" class="w-full rounded-lg bg-emerald-600 py-2.5 font-semibold text-white transition hover:bg-emerald-700">
                Masuk
            </button>
        </form>

        <div class="mt-6 rounded-lg bg-slate-50 px-4 py-3 text-sm text-slate-600">
            <p class="font-medium text-slate-700">Akun uji:</p>
            <p>Admin: admin@example.com / password</p>
            <p>Viewer: viewer@example.com / password</p>
        </div>
    </div>
@endsection
