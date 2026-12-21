package usecase

import (
	"context"
	"strconv"
	"strings"
	"unicode/utf8"

	"katalog-peralatan/internal/domain"
	"katalog-peralatan/internal/infrastructure/logging"
)

// EquipmentService menangani validasi dan operasi CRUD peralatan.
type EquipmentService struct {
	equipment  domain.EquipmentRepository
	categories domain.CategoryRepository
}

// NewEquipmentService membuat layanan peralatan.
func NewEquipmentService(equipment domain.EquipmentRepository, categories domain.CategoryRepository) *EquipmentService {
	return &EquipmentService{equipment: equipment, categories: categories}
}

// EquipmentForm adalah isian mentah form peralatan (sebelum divalidasi).
type EquipmentForm struct {
	Code       string
	Name       string
	CategoryID string
	Status     string
}

// EquipmentQuery adalah parameter query mentah daftar peralatan dari API.
type EquipmentQuery struct {
	Search     string
	CategoryID string
	Status     string
	Page       string
	PerPage    string
}

func (s *EquipmentService) logger(ctx context.Context) *logging.Logger {
	return logging.FromContext(ctx).With(logging.Fields{"logger": "equipment"})
}

// ListCategories mengembalikan seluruh kategori, terurut berdasarkan nama.
func (s *EquipmentService) ListCategories(ctx context.Context) ([]domain.Category, error) {
	categories, err := s.categories.List(ctx)
	if err != nil {
		s.logger(ctx).Error("failed to list categories", logging.Fields{
			"error_type":    "db_error",
			"error_message": err.Error(),
		})
		return nil, err
	}
	return categories, nil
}

// Get mengambil satu peralatan berdasarkan id. Bila tidak ada, dikembalikan
// domain.ErrNotFound.
func (s *EquipmentService) Get(ctx context.Context, id int64) (*domain.Equipment, error) {
	equipment, err := s.equipment.FindByID(ctx, id)
	if err != nil {
		s.logger(ctx).Error("failed to find equipment", logging.Fields{
			"error_type":    "db_error",
			"error_message": err.Error(),
			"equipment_id":  id,
		})
		return nil, err
	}
	if equipment == nil {
		return nil, domain.ErrNotFound
	}
	return equipment, nil
}

// Create memvalidasi lalu menyimpan peralatan baru.
func (s *EquipmentService) Create(ctx context.Context, form EquipmentForm) (*domain.Equipment, error) {
	log := s.logger(ctx)
	input, errs, err := s.validate(ctx, form, 0)
	if err != nil {
		return nil, err
	}
	if len(errs) > 0 {
		log.Info("equipment create rejected", logging.Fields{
			"event_action":   "equipment.create",
			"event_outcome":  "failure",
			"reason":         "validation_failed",
			"invalid_fields": errs.Keys(),
		})
		return nil, errs
	}

	id, err := s.equipment.Create(ctx, input)
	if err != nil {
		log.Error("failed to create equipment", logging.Fields{
			"event_action":   "equipment.create",
			"event_outcome":  "failure",
			"error_type":     "db_error",
			"error_message":  err.Error(),
			"equipment_code": input.Code,
		})
		return nil, err
	}

	log.Info("equipment created", logging.Fields{
		"event_action":   "equipment.create",
		"event_outcome":  "success",
		"equipment_id":   id,
		"equipment_code": input.Code,
	})

	return &domain.Equipment{
		ID:         id,
		Code:       input.Code,
		Name:       input.Name,
		CategoryID: input.CategoryID,
		Status:     input.Status,
	}, nil
}

// Update memvalidasi lalu memperbarui peralatan yang sudah ada.
func (s *EquipmentService) Update(ctx context.Context, id int64, form EquipmentForm) (*domain.Equipment, error) {
	log := s.logger(ctx)
	existing, err := s.Get(ctx, id)
	if err != nil {
		return nil, err
	}

	input, errs, err := s.validate(ctx, form, existing.ID)
	if err != nil {
		return nil, err
	}
	if len(errs) > 0 {
		log.Info("equipment update rejected", logging.Fields{
			"event_action":   "equipment.update",
			"event_outcome":  "failure",
			"reason":         "validation_failed",
			"invalid_fields": errs.Keys(),
			"equipment_id":   existing.ID,
		})
		return nil, errs
	}

	if err := s.equipment.Update(ctx, existing.ID, input); err != nil {
		log.Error("failed to update equipment", logging.Fields{
			"event_action":   "equipment.update",
			"event_outcome":  "failure",
			"error_type":     "db_error",
			"error_message":  err.Error(),
			"equipment_id":   existing.ID,
			"equipment_code": input.Code,
		})
		return nil, err
	}

	log.Info("equipment updated", logging.Fields{
		"event_action":   "equipment.update",
		"event_outcome":  "success",
		"equipment_id":   existing.ID,
		"equipment_code": input.Code,
	})

	updated := *existing
	updated.Code = input.Code
	updated.Name = input.Name
	updated.CategoryID = input.CategoryID
	updated.Status = input.Status
	return &updated, nil
}

// Delete menghapus peralatan berdasarkan id.
func (s *EquipmentService) Delete(ctx context.Context, id int64) error {
	log := s.logger(ctx)
	existing, err := s.Get(ctx, id)
	if err != nil {
		return err
	}

	if err := s.equipment.Delete(ctx, existing.ID); err != nil {
		log.Error("failed to delete equipment", logging.Fields{
			"event_action":   "equipment.delete",
			"event_outcome":  "failure",
			"error_type":     "db_error",
			"error_message":  err.Error(),
			"equipment_id":   existing.ID,
			"equipment_code": existing.Code,
		})
		return err
	}

	log.Info("equipment deleted", logging.Fields{
		"event_action":   "equipment.delete",
		"event_outcome":  "success",
		"equipment_id":   existing.ID,
		"equipment_code": existing.Code,
	})
	return nil
}

// Search memvalidasi parameter query lalu mengambil daftar peralatan lengkap
// dengan filter, ringkasan, dan pagination.
func (s *EquipmentService) Search(ctx context.Context, q EquipmentQuery) (domain.EquipmentPage, error) {
	log := s.logger(ctx)
	errs := domain.FieldErrors{}

	search := strings.TrimSpace(q.Search)
	if utf8.RuneCountInString(search) > 100 {
		errs["search"] = "Pencarian maksimal 100 karakter."
	}

	var categoryID int64
	if raw := strings.TrimSpace(q.CategoryID); raw != "" {
		id, err := strconv.ParseInt(raw, 10, 64)
		exists := false
		if err == nil && id > 0 {
			exists, err = s.categories.Exists(ctx, id)
			if err != nil {
				log.Error("failed to check category", logging.Fields{
					"error_type":    "db_error",
					"error_message": err.Error(),
					"category_id":   id,
				})
			}
		}
		if !exists {
			errs["category_id"] = "Kategori yang dipilih tidak valid."
		} else {
			categoryID = id
		}
	}

	status := strings.TrimSpace(q.Status)
	if status != "" && status != domain.StatusAktif && status != domain.StatusNonaktif {
		errs["status"] = "Status harus aktif atau nonaktif."
	}

	page := 1
	if raw := strings.TrimSpace(q.Page); raw != "" {
		n, err := strconv.Atoi(raw)
		if err != nil || n < 1 {
			errs["page"] = "Halaman minimal 1."
		} else {
			page = n
		}
	}

	perPage := 8
	if raw := strings.TrimSpace(q.PerPage); raw != "" {
		n, err := strconv.Atoi(raw)
		if err != nil || n < 1 || n > 50 {
			errs["per_page"] = "Jumlah per halaman antara 1 sampai 50."
		} else {
			perPage = n
		}
	}

	if len(errs) > 0 {
		log.Info("equipment list rejected", logging.Fields{
			"event_action":   "equipment.list",
			"event_outcome":  "failure",
			"reason":         "validation_failed",
			"invalid_fields": errs.Keys(),
		})
		return domain.EquipmentPage{}, errs
	}

	result, err := s.equipment.List(ctx, domain.EquipmentFilter{
		Search:     search,
		CategoryID: categoryID,
		Status:     status,
		Page:       page,
		PerPage:    perPage,
	})
	if err != nil {
		log.Error("failed to list equipment", logging.Fields{
			"error_type":    "db_error",
			"error_message": err.Error(),
		})
		return domain.EquipmentPage{}, err
	}
	return result, nil
}

// validate menerapkan aturan validasi backend yang sama dengan
// EquipmentRequest Laravel. excludeID adalah id data yang sedang diubah agar
// kode milik data itu sendiri tidak dianggap duplikat.
func (s *EquipmentService) validate(ctx context.Context, form EquipmentForm, excludeID int64) (domain.EquipmentInput, domain.FieldErrors, error) {
	log := s.logger(ctx)
	errs := domain.FieldErrors{}
	input := domain.EquipmentInput{
		Code:   strings.TrimSpace(form.Code),
		Name:   strings.TrimSpace(form.Name),
		Status: strings.TrimSpace(form.Status),
	}

	if input.Code == "" {
		errs["code"] = "Kode peralatan wajib diisi."
	} else if utf8.RuneCountInString(input.Code) > 50 {
		errs["code"] = "Kode peralatan maksimal 50 karakter."
	} else {
		exists, err := s.equipment.CodeExists(ctx, input.Code, excludeID)
		if err != nil {
			log.Error("failed to check equipment code", logging.Fields{
				"error_type":    "db_error",
				"error_message": err.Error(),
			})
			errs["code"] = "Kode peralatan gagal diperiksa, coba lagi."
		} else if exists {
			errs["code"] = "Kode peralatan sudah digunakan, gunakan kode lain."
		}
	}

	if input.Name == "" {
		errs["name"] = "Nama peralatan wajib diisi."
	} else if utf8.RuneCountInString(input.Name) > 255 {
		errs["name"] = "Nama peralatan maksimal 255 karakter."
	}

	rawCategory := strings.TrimSpace(form.CategoryID)
	if rawCategory == "" {
		errs["category_id"] = "Kategori wajib dipilih."
	} else if id, err := strconv.ParseInt(rawCategory, 10, 64); err != nil || id < 1 {
		errs["category_id"] = "Kategori yang dipilih tidak valid."
	} else {
		exists, err := s.categories.Exists(ctx, id)
		if err != nil {
			log.Error("failed to check category", logging.Fields{
				"error_type":    "db_error",
				"error_message": err.Error(),
				"category_id":   id,
			})
		}
		if err != nil || !exists {
			errs["category_id"] = "Kategori yang dipilih tidak valid."
		} else {
			input.CategoryID = id
		}
	}

	if input.Status == "" {
		errs["status"] = "Status wajib dipilih."
	} else if input.Status != domain.StatusAktif && input.Status != domain.StatusNonaktif {
		errs["status"] = "Status harus aktif atau nonaktif."
	}

	return input, errs, nil
}
