package main

import (
	"context"
	"errors"
	"flag"
	"log"
	"net/http"
	"os"
	"os/signal"
	"strings"
	"syscall"
	"time"
)

func main() {
	migrateOnly := flag.Bool("migrate", false, "jalankan migrasi database lalu keluar")
	seedOnly := flag.Bool("seed", false, "jalankan seeder (update-or-create) lalu keluar")
	fresh := flag.Bool("fresh", false, "hapus semua tabel, migrasi ulang, lalu seed")
	flag.Parse()

	loadDotEnv(".env")
	cfg := LoadConfig()

	db, err := openDB(cfg)
	if err != nil {
		log.Fatalf("database: %v", err)
	}
	defer db.Close()

	driver := cfg.DBDriver
	switch driver {
	case "sqlite3":
		driver = "sqlite"
	case "mariadb":
		driver = "mysql"
	}
	store := &Store{db: db, driver: driver}

	switch {
	case *fresh:
		must(store.dropAll())
		must(store.migrate())
		must(store.seed(cfg.BcryptCost))
		log.Println("Database di-fresh: tabel dibuat ulang dan data awal di-seed.")
		return
	case *migrateOnly:
		must(store.migrate())
		log.Println("Migrasi selesai.")
		return
	case *seedOnly:
		must(store.migrate())
		must(store.seed(cfg.BcryptCost))
		log.Println("Seeder selesai.")
		return
	}

	must(store.migrate())
	users, err := store.countUsers()
	must(err)
	if users == 0 {
		must(store.seed(cfg.BcryptCost))
		log.Println("Database kosong terdeteksi: data awal (kategori, akun uji, peralatan) telah di-seed.")
	}

	app, err := newApp(cfg, store)
	must(err)

	server := &http.Server{
		Addr:              cfg.Addr,
		Handler:           app.handler(),
		ReadHeaderTimeout: 10 * time.Second,
	}

	go func() {
		stop := make(chan os.Signal, 1)
		signal.Notify(stop, syscall.SIGINT, syscall.SIGTERM)
		<-stop
		ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
		defer cancel()
		_ = server.Shutdown(ctx)
	}()

	log.Printf("%s berjalan di http://localhost%s (database: %s)", cfg.AppName, normalizeAddr(cfg.Addr), cfg.DBDriver)
	if err := server.ListenAndServe(); err != nil && !errors.Is(err, http.ErrServerClosed) {
		log.Fatalf("server: %v", err)
	}
}

func normalizeAddr(addr string) string {
	if strings.HasPrefix(addr, ":") {
		return "localhost" + addr
	}
	return addr
}

func must(err error) {
	if err != nil {
		log.Fatal(err)
	}
}
