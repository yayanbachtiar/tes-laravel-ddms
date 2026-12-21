package persistence

import (
	"context"

	"katalog-peralatan/internal/domain"
)

// CategoryRepository adalah implementasi domain.CategoryRepository berbasis SQL.
type CategoryRepository struct {
	db *DB
}

// NewCategoryRepository membuat repository kategori.
func NewCategoryRepository(db *DB) *CategoryRepository { return &CategoryRepository{db: db} }

// List mengembalikan seluruh kategori, terurut berdasarkan nama.
func (r *CategoryRepository) List(ctx context.Context) ([]domain.Category, error) {
	rows, err := r.db.db.QueryContext(ctx, `SELECT id, name FROM categories ORDER BY name ASC`)
	if err != nil {
		return nil, err
	}
	defer rows.Close()

	list := make([]domain.Category, 0)
	for rows.Next() {
		var c domain.Category
		if err := rows.Scan(&c.ID, &c.Name); err != nil {
			return nil, err
		}
		list = append(list, c)
	}
	return list, rows.Err()
}

// Exists memeriksa apakah kategori dengan id tertentu ada.
func (r *CategoryRepository) Exists(ctx context.Context, id int64) (bool, error) {
	var n int
	if err := r.db.db.QueryRowContext(ctx, `SELECT COUNT(*) FROM categories WHERE id = ?`, id).Scan(&n); err != nil {
		return false, err
	}
	return n > 0, nil
}
