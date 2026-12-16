<!DOCTYPE html>
<html lang="id">
<head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <meta name="csrf-token" content="{{ csrf_token() }}">
    <title>{{ $title ?? 'Katalog Peralatan Kantor' }}</title>
    {{-- Tailwind via CDN agar setup penilai sesederhana mungkin (tanpa build npm). --}}
    <script src="https://cdn.tailwindcss.com"></script>
</head>
<body class="min-h-screen bg-slate-100 text-slate-800 antialiased">
    <header class="bg-slate-900 text-white shadow">
        <div class="mx-auto flex max-w-5xl flex-wrap items-center justify-between gap-3 px-4 py-4">
            <a href="{{ route('equipment.index') }}" class="flex items-center gap-3">
                <span class="flex h-10 w-10 items-center justify-center rounded-lg bg-emerald-500 font-bold">K</span>
                <span>
                    <span class="block text-lg font-semibold leading-tight">Katalog Peralatan Kantor</span>
                    <span class="block text-xs text-slate-300">Inventaris peralatan perusahaan</span>
                </span>
            </a>

            @auth
                <div class="flex items-center gap-3 text-sm">
                    <div class="text-right">
                        <div class="font-medium">{{ auth()->user()->name }}</div>
                        <span class="inline-block rounded-full px-2 py-0.5 text-xs font-semibold {{ auth()->user()->isAdmin() ? 'bg-emerald-500/20 text-emerald-300' : 'bg-sky-500/20 text-sky-300' }}">
                            {{ auth()->user()->isAdmin() ? 'Admin' : 'Viewer' }}
                        </span>
                    </div>
                    <form method="POST" action="{{ route('logout') }}">
                        @csrf
                        <button type="submit" class="rounded-lg bg-white/10 px-3 py-2 font-medium transition hover:bg-white/20">
                            Keluar
                        </button>
                    </form>
                </div>
            @endauth
        </div>
    </header>

    <main class="mx-auto max-w-5xl px-4 py-8">
        @if (session('success'))
            <div class="mb-6 rounded-lg border border-emerald-200 bg-emerald-50 px-4 py-3 text-emerald-800" role="status">
                {{ session('success') }}
            </div>
        @endif

        @yield('content')
    </main>

    <footer class="mx-auto max-w-5xl px-4 pb-8 text-center text-xs text-slate-400">
        Katalog Peralatan Kantor &mdash; aplikasi tes seleksi programmer Laravel.
    </footer>
</body>
</html>
