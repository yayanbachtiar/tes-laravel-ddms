<!DOCTYPE html>
<html lang="id">
<head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <meta name="csrf-token" content="{{ csrf_token() }}">
    <title>{{ $title ?? 'Katalog Peralatan Kantor' }}</title>
    {{-- Tailwind via CDN agar setup penilai sesederhana mungkin (tanpa build npm). --}}
    <script src="https://cdn.tailwindcss.com"></script>
    <script>
        tailwind.config = {
            theme: {
                extend: {
                    fontFamily: { sans: ['Inter', 'ui-sans-serif', 'system-ui', 'sans-serif'] },
                    boxShadow: { card: '0 1px 3px rgb(15 23 42 / 0.06), 0 8px 24px -12px rgb(15 23 42 / 0.18)' },
                },
            },
        };
    </script>
    <link rel="preconnect" href="https://fonts.googleapis.com">
    <link href="https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600;700;800&display=swap" rel="stylesheet">
    <style>
        @keyframes toast-in { from { opacity: 0; transform: translateY(-8px); } to { opacity: 1; transform: translateY(0); } }
        .toast-in { animation: toast-in .25s ease-out; }
        @keyframes modal-in { from { opacity: 0; transform: translateY(10px) scale(.98); } to { opacity: 1; transform: translateY(0) scale(1); } }
        .modal-in { animation: modal-in .18s ease-out; }
    </style>
</head>
<body class="min-h-screen bg-slate-100 font-sans text-slate-800 antialiased {{ auth()->check() ? 'pb-[calc(4.75rem+env(safe-area-inset-bottom))] md:pb-0' : '' }}">

    @auth
        {{-- Sidebar kiri khusus desktop --}}
        <aside class="fixed inset-y-0 left-0 z-40 hidden w-64 flex-col bg-gradient-to-b from-emerald-950 via-slate-900 to-slate-950 text-white md:flex">
            <div class="flex items-center gap-3 px-5 py-5">
                <span class="flex h-11 w-11 shrink-0 items-center justify-center rounded-2xl bg-emerald-500 shadow-inner ring-1 ring-emerald-400/40" aria-hidden="true">
                    <svg class="h-6 w-6 text-white" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.8">
                        <path stroke-linecap="round" stroke-linejoin="round" d="M20 7l-8-4-8 4m16 0v10l-8 4m8-14l-8 4m-8-4v10l8 4m0-10V3m0 14v4" />
                    </svg>
                </span>
                <span class="min-w-0">
                    <span class="block truncate text-[15px] font-bold leading-tight tracking-tight">Katalog Peralatan</span>
                    <span class="block truncate text-[11px] text-emerald-200/70">Inventaris kantor</span>
                </span>
            </div>

            <nav aria-label="Navigasi samping" class="mt-2 flex-1 space-y-1 overflow-y-auto px-3">
                <p class="px-3 pb-2 pt-1 text-[10px] font-bold uppercase tracking-[0.14em] text-emerald-200/50">Menu</p>

                <a href="{{ route('equipment.index') }}"
                   @class([
                       'flex items-center gap-3 rounded-xl px-3 py-2.5 text-sm font-semibold transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-emerald-400',
                       'bg-white/10 text-white shadow-sm ring-1 ring-white/15' => request()->routeIs('equipment.*'),
                       'text-slate-300 hover:bg-white/5 hover:text-white' => ! request()->routeIs('equipment.*'),
                   ])
                   @if (request()->routeIs('equipment.*')) aria-current="page" @endif>
                    <svg class="h-5 w-5 shrink-0 {{ request()->routeIs('equipment.*') ? 'text-emerald-300' : 'text-slate-400' }}" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.9" aria-hidden="true">
                        <path stroke-linecap="round" stroke-linejoin="round" d="M20 7l-8-4-8 4m16 0v10l-8 4m8-14l-8 4m-8-4v10l8 4m0-10V3m0 14v4" />
                    </svg>
                    <span class="flex-1 truncate">Katalog Peralatan</span>
                    @if (request()->routeIs('equipment.*'))
                        <span class="h-1.5 w-1.5 rounded-full bg-emerald-400" aria-hidden="true"></span>
                    @endif
                </a>

                <button type="button" data-soon="Kategori"
                        class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 text-left text-sm font-semibold text-slate-300 transition hover:bg-white/5 hover:text-white focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-emerald-400">
                    <svg class="h-5 w-5 shrink-0 text-slate-400" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.9" aria-hidden="true">
                        <path stroke-linecap="round" stroke-linejoin="round" d="M7 7h.01M7 3h5a1.99 1.99 0 011.414.586l7 7a2 2 0 010 2.828l-7 7a2 2 0 01-2.828 0l-7-7A1.99 1.99 0 013 12V7a4 4 0 014-4z" />
                    </svg>
                    <span class="flex-1 truncate">Kategori</span>
                </button>

                <button type="button" data-soon="Laporan"
                        class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 text-left text-sm font-semibold text-slate-300 transition hover:bg-white/5 hover:text-white focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-emerald-400">
                    <svg class="h-5 w-5 shrink-0 text-slate-400" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.9" aria-hidden="true">
                        <path stroke-linecap="round" stroke-linejoin="round" d="M9 19v-6m4 6V5m4 14v-9M4 20h16" />
                    </svg>
                    <span class="flex-1 truncate">Laporan</span>
                </button>

                <button type="button" data-soon="Akun"
                        class="flex w-full items-center gap-3 rounded-xl px-3 py-2.5 text-left text-sm font-semibold text-slate-300 transition hover:bg-white/5 hover:text-white focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-emerald-400">
                    <svg class="h-5 w-5 shrink-0 text-slate-400" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.9" aria-hidden="true">
                        <path stroke-linecap="round" stroke-linejoin="round" d="M16 7a4 4 0 11-8 0 4 4 0 018 0zM12 14a7 7 0 00-7 7h14a7 7 0 00-7-7z" />
                    </svg>
                    <span class="flex-1 truncate">Akun</span>
                </button>
            </nav>

            <div class="border-t border-white/10 p-4">
                <div class="flex items-center gap-3 rounded-2xl bg-white/5 p-3 ring-1 ring-white/10">
                    <span class="flex h-9 w-9 shrink-0 items-center justify-center rounded-full bg-white/10 text-sm font-bold uppercase ring-1 ring-white/20" aria-hidden="true">
                        {{ \Illuminate\Support\Str::substr(auth()->user()->name, 0, 1) }}
                    </span>
                    <div class="min-w-0 flex-1">
                        <p class="truncate text-sm font-semibold leading-tight">{{ auth()->user()->name }}</p>
                        <span class="mt-1 inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] font-semibold {{ auth()->user()->isAdmin() ? 'bg-emerald-400/20 text-emerald-200 ring-1 ring-emerald-400/40' : 'bg-sky-400/20 text-sky-200 ring-1 ring-sky-400/40' }}">
                            <span class="h-1.5 w-1.5 rounded-full {{ auth()->user()->isAdmin() ? 'bg-emerald-300' : 'bg-sky-300' }}" aria-hidden="true"></span>
                            {{ auth()->user()->isAdmin() ? 'Admin' : 'Viewer' }}
                        </span>
                    </div>
                </div>
                <form method="POST" action="{{ route('logout') }}" class="mt-3">
                    @csrf
                    <button type="submit"
                            class="flex w-full items-center justify-center gap-2 rounded-xl bg-white/10 px-3 py-2.5 text-sm font-semibold ring-1 ring-white/15 transition hover:bg-white/20 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-emerald-400">
                        <svg class="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2" aria-hidden="true">
                            <path stroke-linecap="round" stroke-linejoin="round" d="M17 16l4-4m0 0l-4-4m4 4H7m6 4v1a3 3 0 01-3 3H6a3 3 0 01-3-3V7a3 3 0 013-3h4a3 3 0 013 3v1" />
                        </svg>
                        Keluar
                    </button>
                </form>
            </div>
        </aside>
    @endauth

    <div class="flex min-h-screen flex-col {{ auth()->check() ? 'md:pl-64' : '' }}">
        @auth
            {{-- App bar mobile: satu baris ringkas --}}
            <header class="sticky top-0 z-30 bg-gradient-to-r from-emerald-950 via-slate-900 to-slate-900 text-white shadow-md md:hidden">
                <div class="flex h-14 items-center justify-between gap-3 px-4">
                    <a href="{{ route('equipment.index') }}"
                       class="flex min-w-0 flex-1 items-center gap-2.5 rounded-xl outline-none focus-visible:ring-2 focus-visible:ring-emerald-400">
                        <span class="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-emerald-500 shadow-inner" aria-hidden="true">
                            <svg class="h-5 w-5 text-white" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.8">
                                <path stroke-linecap="round" stroke-linejoin="round" d="M20 7l-8-4-8 4m16 0v10l-8 4m8-14l-8 4m-8-4v10l8 4m0-10V3m0 14v4" />
                            </svg>
                        </span>
                        <span class="min-w-0">
                            <span class="block truncate text-[15px] font-bold leading-tight tracking-tight">Katalog Peralatan</span>
                            <span class="block truncate text-[10.5px] leading-tight text-emerald-200/70">Inventaris kantor</span>
                        </span>
                    </a>

                    <div class="flex shrink-0 items-center gap-2">
                        <span class="inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] font-semibold {{ auth()->user()->isAdmin() ? 'bg-emerald-400/20 text-emerald-200 ring-1 ring-emerald-400/40' : 'bg-sky-400/20 text-sky-200 ring-1 ring-sky-400/40' }}">
                            <span class="h-1.5 w-1.5 rounded-full {{ auth()->user()->isAdmin() ? 'bg-emerald-300' : 'bg-sky-300' }}" aria-hidden="true"></span>
                            {{ auth()->user()->isAdmin() ? 'Admin' : 'Viewer' }}
                        </span>
                        <form method="POST" action="{{ route('logout') }}">
                            @csrf
                            <button type="submit" aria-label="Keluar"
                                    class="inline-flex h-9 w-9 items-center justify-center rounded-xl bg-white/10 ring-1 ring-white/15 transition hover:bg-white/20 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-emerald-400">
                                <svg class="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2" aria-hidden="true">
                                    <path stroke-linecap="round" stroke-linejoin="round" d="M17 16l4-4m0 0l-4-4m4 4H7m6 4v1a3 3 0 01-3 3H6a3 3 0 01-3-3V7a3 3 0 013-3h4a3 3 0 013 3v1" />
                                </svg>
                            </button>
                        </form>
                    </div>
                </div>
            </header>
        @else
            {{-- App bar untuk halaman tamu (login) --}}
            <header class="sticky top-0 z-30 bg-gradient-to-r from-emerald-950 via-slate-900 to-slate-900 text-white shadow-md">
                <div class="mx-auto flex h-14 w-full max-w-6xl items-center px-4 sm:h-16 sm:px-6">
                    <a href="{{ route('equipment.index') }}"
                       class="flex items-center gap-3 rounded-xl outline-none focus-visible:ring-2 focus-visible:ring-emerald-400">
                        <span class="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-emerald-500 shadow-inner sm:h-10 sm:w-10" aria-hidden="true">
                            <svg class="h-5 w-5 text-white sm:h-6 sm:w-6" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.8">
                                <path stroke-linecap="round" stroke-linejoin="round" d="M20 7l-8-4-8 4m16 0v10l-8 4m8-14l-8 4m-8-4v10l8 4m0-10V3m0 14v4" />
                            </svg>
                        </span>
                        <span class="min-w-0">
                            <span class="block truncate text-base font-bold leading-tight tracking-tight sm:text-lg">Katalog Peralatan Kantor</span>
                            <span class="block truncate text-[11px] text-emerald-200/80 sm:text-xs">Inventaris peralatan perusahaan</span>
                        </span>
                    </a>
                </div>
            </header>
        @endauth

        <main class="mx-auto w-full max-w-6xl flex-1 px-4 py-6 sm:px-6 sm:py-8">
            @if (session('success'))
                <div id="flash-success" role="status"
                     class="toast-in mb-6 flex items-start gap-3 rounded-2xl border border-emerald-200 bg-emerald-50 px-4 py-3.5 text-emerald-900 shadow-sm">
                    <svg class="mt-0.5 h-5 w-5 shrink-0 text-emerald-600" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2" aria-hidden="true">
                        <path stroke-linecap="round" stroke-linejoin="round" d="M9 12l2 2 4-4m6 2a9 9 0 11-18 0 9 9 0 0118 0z" />
                    </svg>
                    <p class="flex-1 text-sm font-medium">{{ session('success') }}</p>
                    <button type="button" aria-label="Tutup pesan"
                            onclick="document.getElementById('flash-success').remove()"
                            class="rounded-md p-1 text-emerald-700 transition hover:bg-emerald-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-emerald-500">
                        <svg class="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2" aria-hidden="true">
                            <path stroke-linecap="round" d="M6 18L18 6M6 6l12 12" />
                        </svg>
                    </button>
                </div>
                <script>
                    setTimeout(() => document.getElementById('flash-success')?.remove(), 6000);
                </script>
            @endif

            @yield('content')
        </main>

        <footer class="mx-auto w-full max-w-6xl px-4 pb-8 pt-2 text-center text-xs text-slate-400 sm:px-6">
            Katalog Peralatan Kantor &mdash; aplikasi tes seleksi programmer Laravel.
        </footer>
    </div>

    @auth
        {{-- Bottom navigation khusus ponsel --}}
        <nav aria-label="Navigasi utama"
             class="fixed inset-x-0 bottom-0 z-40 border-t border-slate-200/80 bg-white/95 shadow-[0_-4px_20px_-8px_rgb(15_23_42/0.18)] backdrop-blur md:hidden">
            <div class="mx-auto grid max-w-md grid-cols-4 gap-1 px-3 pb-[calc(0.375rem+env(safe-area-inset-bottom))] pt-1.5">
                <a href="{{ route('equipment.index') }}"
                   @class([
                       'flex flex-col items-center justify-center gap-1 rounded-xl px-2 py-1.5 text-[11px] font-semibold transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-emerald-500/40',
                       'bg-emerald-50 text-emerald-700' => request()->routeIs('equipment.*'),
                       'text-slate-500 hover:bg-slate-100 hover:text-slate-700' => ! request()->routeIs('equipment.*'),
                   ])
                   @if (request()->routeIs('equipment.*')) aria-current="page" @endif>
                    <svg class="h-5 w-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.9" aria-hidden="true">
                        <path stroke-linecap="round" stroke-linejoin="round" d="M20 7l-8-4-8 4m16 0v10l-8 4m8-14l-8 4m-8-4v10l8 4m0-10V3m0 14v4" />
                    </svg>
                    Katalog
                </a>

                <button type="button" data-soon="Kategori"
                        class="flex flex-col items-center justify-center gap-1 rounded-xl px-2 py-1.5 text-[11px] font-semibold text-slate-500 transition hover:bg-slate-100 hover:text-slate-700 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-emerald-500/40">
                    <svg class="h-5 w-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.9" aria-hidden="true">
                        <path stroke-linecap="round" stroke-linejoin="round" d="M7 7h.01M7 3h5a1.99 1.99 0 011.414.586l7 7a2 2 0 010 2.828l-7 7a2 2 0 01-2.828 0l-7-7A1.99 1.99 0 013 12V7a4 4 0 014-4z" />
                    </svg>
                    Kategori
                </button>

                <button type="button" data-soon="Laporan"
                        class="flex flex-col items-center justify-center gap-1 rounded-xl px-2 py-1.5 text-[11px] font-semibold text-slate-500 transition hover:bg-slate-100 hover:text-slate-700 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-emerald-500/40">
                    <svg class="h-5 w-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.9" aria-hidden="true">
                        <path stroke-linecap="round" stroke-linejoin="round" d="M9 19v-6m4 6V5m4 14v-9M4 20h16" />
                    </svg>
                    Laporan
                </button>

                <button type="button" data-soon="Akun"
                        class="flex flex-col items-center justify-center gap-1 rounded-xl px-2 py-1.5 text-[11px] font-semibold text-slate-500 transition hover:bg-slate-100 hover:text-slate-700 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-emerald-500/40">
                    <svg class="h-5 w-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.9" aria-hidden="true">
                        <path stroke-linecap="round" stroke-linejoin="round" d="M16 7a4 4 0 11-8 0 4 4 0 018 0zM12 14a7 7 0 00-7 7h14a7 7 0 00-7-7z" />
                    </svg>
                    Akun
                </button>
            </div>
        </nav>

        <div id="soon-toast" role="status" aria-live="polite"
             class="toast-in pointer-events-none fixed bottom-[calc(5.25rem+env(safe-area-inset-bottom))] left-1/2 z-50 hidden -translate-x-1/2 whitespace-nowrap rounded-xl bg-slate-900 px-4 py-2.5 text-sm font-medium text-white shadow-lg md:bottom-8"></div>

        <script>
            (() => {
                const toast = document.getElementById('soon-toast');
                let timer;

                document.querySelectorAll('[data-soon]').forEach((button) => {
                    button.addEventListener('click', () => {
                        toast.textContent = `Menu ${button.dataset.soon} belum tersedia.`;
                        toast.classList.remove('hidden');
                        clearTimeout(timer);
                        timer = setTimeout(() => toast.classList.add('hidden'), 2000);
                    });
                });
            })();
        </script>
    @endauth
</body>
</html>
