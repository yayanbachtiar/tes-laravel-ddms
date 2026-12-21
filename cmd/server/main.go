// Command server adalah entry point aplikasi Katalog Peralatan Kantor versi Go.
// File ini hanya berisi komposisi dependensi (composition root): membaca
// konfigurasi, menyiapkan logger, database, repository, usecase, dan server
// HTTP, lalu menjalankan server sampai menerima sinyal berhenti.
package main

import (
	"context"
	"errors"
	"flag"
	"net/http"
	"os"
	"os/signal"
	"strings"
	"syscall"
	"time"

	"katalog-peralatan/internal/config"
	httpdelivery "katalog-peralatan/internal/delivery/http"
	"katalog-peralatan/internal/infrastructure/logging"
	"katalog-peralatan/internal/infrastructure/persistence"
	"katalog-peralatan/internal/infrastructure/security"
	"katalog-peralatan/internal/usecase"
)

func main() {
	migrateOnly := flag.Bool("migrate", false, "jalankan migrasi database lalu keluar")
	seedOnly := flag.Bool("seed", false, "jalankan seeder (update-or-create) lalu keluar")
	fresh := flag.Bool("fresh", false, "hapus semua tabel, migrasi ulang, lalu seed")
	flag.Parse()

	config.LoadDotEnv(".env")
	cfg := config.LoadConfig()

	log := logging.New(logging.Config{
		Service:     "katalog-peralatan",
		Version:     config.Version,
		Environment: cfg.Env,
		GCPProject:  cfg.GCPProject,
		Level:       logging.ParseLevel(cfg.LogLevel),
		Format:      logging.ParseFormat(cfg.LogFormat),
		Out:         os.Stdout,
	})

	if err := run(cfg, log, *migrateOnly, *seedOnly, *fresh); err != nil {
		log.Error("application stopped with error", logging.Fields{
			"logger":        "server",
			"error_type":    "fatal",
			"error_message": err.Error(),
		})
		os.Exit(1)
	}
}

func run(cfg config.Config, log *logging.Logger, migrateOnly, seedOnly, fresh bool) error {
	ctx, stop := signal.NotifyContext(context.Background(), syscall.SIGINT, syscall.SIGTERM)
	defer stop()

	dbLog := log.With(logging.Fields{"logger": "database"})
	db, err := persistence.Open(cfg)
	if err != nil {
		dbLog.Error("failed to connect to database", logging.Fields{
			"error_type":    "db_error",
			"error_message": err.Error(),
			"db_driver":     cfg.DBDriver,
		})
		return err
	}
	defer db.Close()

	hasher := security.NewBcryptHasher(cfg.BcryptCost)
	seeder := persistence.NewSeeder(db, hasher, dbLog)

	runMigrate := func() error {
		if err := db.Migrate(ctx); err != nil {
			dbLog.Error("database migration failed", logging.Fields{
				"event_action":  "database.migrated",
				"event_outcome": "failure",
				"error_type":    "db_error",
				"error_message": err.Error(),
				"db_driver":     db.Driver(),
			})
			return err
		}
		dbLog.Info("database migrated", logging.Fields{
			"event_action":  "database.migrated",
			"event_outcome": "success",
			"db_driver":     db.Driver(),
		})
		return nil
	}

	runSeed := func() error {
		if err := seeder.Seed(ctx); err != nil {
			dbLog.Error("database seeding failed", logging.Fields{
				"event_action":  "database.seeded",
				"event_outcome": "failure",
				"error_type":    "db_error",
				"error_message": err.Error(),
			})
			return err
		}
		return nil
	}

	switch {
	case fresh:
		if err := db.DropAll(ctx); err != nil {
			dbLog.Error("database reset failed", logging.Fields{
				"event_action":  "database.refreshed",
				"event_outcome": "failure",
				"error_type":    "db_error",
				"error_message": err.Error(),
			})
			return err
		}
		if err := runMigrate(); err != nil {
			return err
		}
		if err := runSeed(); err != nil {
			return err
		}
		dbLog.Info("database refreshed", logging.Fields{
			"event_action":  "database.refreshed",
			"event_outcome": "success",
			"db_driver":     db.Driver(),
		})
		return nil

	case migrateOnly:
		return runMigrate()

	case seedOnly:
		if err := runMigrate(); err != nil {
			return err
		}
		return runSeed()
	}

	// Mode server: migrasi otomatis, lalu seed hanya bila database masih kosong.
	if err := runMigrate(); err != nil {
		return err
	}

	userRepo := persistence.NewUserRepository(db)
	userCount, err := userRepo.Count(ctx)
	if err != nil {
		dbLog.Error("failed to count users", logging.Fields{
			"error_type":    "db_error",
			"error_message": err.Error(),
		})
		return err
	}
	if userCount == 0 {
		if err := runSeed(); err != nil {
			return err
		}
	}

	categoryRepo := persistence.NewCategoryRepository(db)
	equipmentRepo := persistence.NewEquipmentRepository(db)
	sessionRepo := persistence.NewSessionRepository(db)

	sessionSvc := usecase.NewSessionService(sessionRepo, cfg.SessionLifetime, cfg.RememberLifetime)
	authSvc := usecase.NewAuthService(userRepo, sessionSvc, hasher)
	equipmentSvc := usecase.NewEquipmentService(equipmentRepo, categoryRepo)

	srv, err := httpdelivery.New(cfg, authSvc, sessionSvc, equipmentSvc, log)
	if err != nil {
		log.Error("failed to load templates", logging.Fields{
			"logger":        "server",
			"error_type":    "template_error",
			"error_message": err.Error(),
		})
		return err
	}

	httpServer := &http.Server{
		Addr:              cfg.Addr,
		Handler:           srv.Handler(),
		ReadHeaderTimeout: 10 * time.Second,
	}

	shutdownDone := make(chan struct{})
	go func() {
		defer close(shutdownDone)
		<-ctx.Done()
		shutdownCtx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
		defer cancel()
		_ = httpServer.Shutdown(shutdownCtx)
	}()

	serverLog := log.With(logging.Fields{"logger": "server"})
	serverLog.Info("server started", logging.Fields{
		"event_action":     "server.started",
		"event_outcome":    "success",
		"http_listen_addr": "http://" + displayAddr(cfg.Addr),
		"db_driver":        cfg.DBDriver,
		"log_level":        logging.ParseLevel(cfg.LogLevel).String(),
		"log_format":       string(logging.ParseFormat(cfg.LogFormat)),
	})

	if err := httpServer.ListenAndServe(); err != nil && !errors.Is(err, http.ErrServerClosed) {
		serverLog.Error("server stopped unexpectedly", logging.Fields{
			"error_type":    "server_error",
			"error_message": err.Error(),
		})
		return err
	}
	<-shutdownDone

	serverLog.Info("server stopped", logging.Fields{
		"event_action":  "server.stopped",
		"event_outcome": "success",
	})
	return nil
}

func displayAddr(addr string) string {
	if strings.HasPrefix(addr, ":") {
		return "localhost" + addr
	}
	return addr
}
