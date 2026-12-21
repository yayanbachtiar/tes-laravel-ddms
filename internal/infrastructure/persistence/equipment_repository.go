package persistence

import (
	"context"
	"database/sql"
	"errors"
	"strings"

	"katalog-peralatan/internal/domain"
)

// EquipmentRepository adalah implementasi domain.EquipmentRepository berbasis SQL.
type EquipmentRepository struct {
	db *DB
}

// NewEquipmentRepository membuat repository peralatan.
func NewEquipmentRepository(db *DB) *EquipmentRepository { return &EquipmentRepository{db: db} }

// FindByID mengambil satu peralatan beserta nama kategorinya.
func (r *EquipmentRepository) FindByID(ctx context.Context, id int64) (*domain.Equipment, error) {
	e := &domain.Equipment{}
	err := r.db.db.QueryRowContext(ctx,
		`SELECT e.id, e.code, e.name, e.category_id, COALESCE(c.name, ''), e.status
		 FROM equipment e LEFT JOIN categories c ON c.id = e.category_id
		 WHERE e.id = ?`, id,
	).Scan(&e.ID, &e.Code, &e.Name, &e.CategoryID, &e.CategoryName, &e.Status)
	if errors.Is(err, sql.ErrNoRows) {
		return nil, nil
	}
	if err != nil {
		return nil, err
	}
	return e, nil
}

// CodeExists memeriksa apakah kode sudah dipakai peralatan lain. excludeID
// adalah id peralatan yang sedang diubah (0 saat membuat data baru).
func (r *EquipmentRepository) CodeExists(ctx context.Context, code string, excludeID int64) (bool, error) {
	var n int
	err := r.db.db.QueryRowContext(ctx,
		`SELECT COUNT(*) FROM equipment WHERE code = ? AND id <> ?`, code, excludeID,
	).Scan(&n)
	if err != nil {
		return false, err
	}
	return n > 0, nil
}

// Create menyimpan peralatan baru dan mengembalikan id-nya.
func (r *EquipmentRepository) Create(ctx context.Context, input domain.EquipmentInput) (int64, error) {
	now := nowString()
	res, err := r.db.db.ExecContext(ctx,
		`INSERT INTO equipment (code, name, category_id, status, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?)`,
		input.Code, input.Name, input.CategoryID, input.Status, now, now,
	)
	if err != nil {
		return 0, err
	}
	return res.LastInsertId()
}

// Update memperbarui peralatan berdasarkan id.
func (r *EquipmentRepository) Update(ctx context.Context, id int64, input domain.EquipmentInput) error {
	_, err := r.db.db.ExecContext(ctx,
		`UPDATE equipment SET code = ?, name = ?, category_id = ?, status = ?, updated_at = ? WHERE id = ?`,
		input.Code, input.Name, input.CategoryID, input.Status, nowString(), id,
	)
	return err
}

// Delete menghapus peralatan berdasarkan id.
func (r *EquipmentRepository) Delete(ctx context.Context, id int64) error {
	_, err := r.db.db.ExecContext(ctx, `DELETE FROM equipment WHERE id = ?`, id)
	return err
}

// List menjalankan query daftar peralatan lengkap dengan filter, ringkasan
// (sebelum pagination), dan metadata pagination.
func (r *EquipmentRepository) List(ctx context.Context, f domain.EquipmentFilter) (domain.EquipmentPage, error) {
	where := make([]string, 0, 3)
	args := make([]any, 0, 4)

	if f.Search != "" {
		where = append(where, "(e.code LIKE ? OR e.name LIKE ?)")
		pattern := "%" + f.Search + "%"
		args = append(args, pattern, pattern)
	}
	if f.CategoryID > 0 {
		where = append(where, "e.category_id = ?")
		args = append(args, f.CategoryID)
	}
	if f.Status != "" {
		where = append(where, "e.status = ?")
		args = append(args, f.Status)
	}

	whereSQL := ""
	if len(where) > 0 {
		whereSQL = " WHERE " + strings.Join(where, " AND ")
	}

	var summary domain.Summary
	err := r.db.db.QueryRowContext(ctx,
		`SELECT COUNT(*),
		        COALESCE(SUM(CASE WHEN e.status = 'aktif' THEN 1 ELSE 0 END), 0),
		        COALESCE(SUM(CASE WHEN e.status = 'nonaktif' THEN 1 ELSE 0 END), 0)
		 FROM equipment e`+whereSQL,
		args...,
	).Scan(&summary.Total, &summary.Aktif, &summary.Nonaktif)
	if err != nil {
		return domain.EquipmentPage{}, err
	}

	lastPage := 1
	if summary.Total > 0 {
		lastPage = (summary.Total + f.PerPage - 1) / f.PerPage
	}
	meta := domain.PaginationMeta{
		CurrentPage: f.Page,
		LastPage:    lastPage,
		PerPage:     f.PerPage,
		Total:       summary.Total,
	}

	items := make([]domain.APIEquipment, 0)
	offset := (f.Page - 1) * f.PerPage
	if offset < summary.Total {
		queryArgs := append(append([]any{}, args...), f.PerPage, offset)
		rows, err := r.db.db.QueryContext(ctx,
			`SELECT e.id, e.code, e.name, COALESCE(c.name, ''), e.category_id, e.status
			 FROM equipment e LEFT JOIN categories c ON c.id = e.category_id`+whereSQL+`
			 ORDER BY e.code ASC, e.id ASC LIMIT ? OFFSET ?`,
			queryArgs...,
		)
		if err != nil {
			return domain.EquipmentPage{}, err
		}
		defer rows.Close()

		for rows.Next() {
			var item domain.APIEquipment
			if err := rows.Scan(&item.ID, &item.Code, &item.Name, &item.Category, &item.CategoryID, &item.Status); err != nil {
				return domain.EquipmentPage{}, err
			}
			items = append(items, item)
		}
		if err := rows.Err(); err != nil {
			return domain.EquipmentPage{}, err
		}

		if len(items) > 0 {
			from := offset + 1
			to := offset + len(items)
			meta.From = &from
			meta.To = &to
		}
	}

	return domain.EquipmentPage{Items: items, Meta: meta, Summary: summary}, nil
}
