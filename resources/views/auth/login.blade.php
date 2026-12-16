@extends('layouts.app', ['title' => 'Masuk — Katalog Peralatan Kantor'])

@section('content')
    <div class="mx-auto mt-4 max-w-md sm:mt-10">
        <div class="overflow-hidden rounded-3xl bg-white shadow-card ring-1 ring-slate-200/70">
            <div class="bg-gradient-to-br from-emerald-600 to-teal-700 px-8 pb-7 pt-8 text-white">
                <span class="flex h-12 w-12 items-center justify-center rounded-2xl bg-white/15 ring-1 ring-white/25" aria-hidden="true">
                    <svg class="h-7 w-7" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.8">
                        <path stroke-linecap="round" stroke-linejoin="round" d="M20 7l-8-4-8 4m16 0v10l-8 4m8-14l-8 4m-8-4v10l8 4m0-10V3m0 14v4" />
                    </svg>
                </span>
                <h1 class="mt-4 text-2xl font-extrabold tracking-tight">Selamat datang</h1>
                <p class="mt-1 text-sm text-emerald-50/90">Masuk untuk mengakses katalog peralatan kantor.</p>
            </div>

            <form method="POST" action="{{ route('login') }}" class="space-y-5 px-8 py-7" novalidate>
                @csrf

                <div>
                    <label for="email" class="mb-1.5 block text-sm font-semibold text-slate-700">Email</label>
                    <input id="email" name="email" type="email" value="{{ old('email') }}" required autofocus
                           autocomplete="email" aria-describedby="{{ $errors->has('email') ? 'email-error' : '' }}"
                           class="w-full rounded-xl border bg-white px-3.5 py-2.5 text-slate-900 placeholder:text-slate-400 outline-none transition focus:border-emerald-500 focus:ring-4 focus:ring-emerald-500/15 {{ $errors->has('email') ? 'border-red-400 bg-red-50/40' : 'border-slate-300' }}"
                           placeholder="admin@example.com">
                    @error('email')
                        <p id="email-error" class="mt-1.5 flex items-center gap-1 text-sm font-medium text-red-600">
                            <svg class="h-4 w-4 shrink-0" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" d="M12 9v2m0 4h.01M10.3 3.9L1.8 18a2 2 0 001.7 3h17a2 2 0 001.7-3L13.7 3.9a2 2 0 00-3.4 0z" /></svg>
                            {{ $message }}
                        </p>
                    @enderror
                </div>

                <div>
                    <label for="password" class="mb-1.5 block text-sm font-semibold text-slate-700">Password</label>
                    <input id="password" name="password" type="password" required autocomplete="current-password"
                           aria-describedby="{{ $errors->has('password') ? 'password-error' : '' }}"
                           class="w-full rounded-xl border bg-white px-3.5 py-2.5 text-slate-900 placeholder:text-slate-400 outline-none transition focus:border-emerald-500 focus:ring-4 focus:ring-emerald-500/15 {{ $errors->has('password') ? 'border-red-400 bg-red-50/40' : 'border-slate-300' }}"
                           placeholder="••••••••">
                    @error('password')
                        <p id="password-error" class="mt-1.5 flex items-center gap-1 text-sm font-medium text-red-600">
                            <svg class="h-4 w-4 shrink-0" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" d="M12 9v2m0 4h.01M10.3 3.9L1.8 18a2 2 0 001.7 3h17a2 2 0 001.7-3L13.7 3.9a2 2 0 00-3.4 0z" /></svg>
                            {{ $message }}
                        </p>
                    @enderror
                </div>

                <label class="flex cursor-pointer items-center gap-2.5 text-sm text-slate-600">
                    <input type="checkbox" name="remember" value="1"
                           class="h-4 w-4 rounded border-slate-300 text-emerald-600 focus:ring-emerald-500">
                    Ingat saya
                </label>

                <button type="submit"
                        class="w-full rounded-xl bg-emerald-600 py-3 font-semibold text-white shadow-sm transition hover:bg-emerald-700 focus-visible:outline-none focus-visible:ring-4 focus-visible:ring-emerald-500/30 active:bg-emerald-800">
                    Masuk
                </button>
            </form>

            <div class="border-t border-slate-100 bg-slate-50 px-8 py-5">
                <p class="text-xs font-semibold uppercase tracking-wide text-slate-500">Akun uji — klik untuk mengisi</p>
                <div class="mt-3 grid grid-cols-2 gap-3">
                    <button type="button" data-fill-email="admin@example.com"
                            class="rounded-xl border border-slate-200 bg-white px-3 py-2.5 text-left transition hover:border-emerald-300 hover:bg-emerald-50 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-emerald-500">
                        <span class="block text-sm font-semibold text-slate-800">Admin</span>
                        <span class="block truncate text-xs text-slate-500">admin@example.com</span>
                    </button>
                    <button type="button" data-fill-email="viewer@example.com"
                            class="rounded-xl border border-slate-200 bg-white px-3 py-2.5 text-left transition hover:border-sky-300 hover:bg-sky-50 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-sky-500">
                        <span class="block text-sm font-semibold text-slate-800">Viewer</span>
                        <span class="block truncate text-xs text-slate-500">viewer@example.com</span>
                    </button>
                </div>
                <p class="mt-3 text-xs text-slate-500">Password kedua akun: <span class="font-mono font-medium text-slate-700">password</span></p>
            </div>
        </div>
    </div>

    <script>
        document.querySelectorAll('[data-fill-email]').forEach((button) => {
            button.addEventListener('click', () => {
                document.getElementById('email').value = button.dataset.fillEmail;
                document.getElementById('password').value = 'password';
                document.getElementById('password').focus();
            });
        });
    </script>
@endsection
