package domain

import "context"

// UserRepository adalah kontrak penyimpanan pengguna.
type UserRepository interface {
	FindByEmail(ctx context.Context, email string) (*User, error)
	Count(ctx context.Context) (int, error)
}

// CategoryRepository adalah kontrak penyimpanan kategori.
type CategoryRepository interface {
	List(ctx context.Context) ([]Category, error)
	Exists(ctx context.Context, id int64) (bool, error)
}

// EquipmentRepository adalah kontrak penyimpanan peralatan.
type EquipmentRepository interface {
	FindByID(ctx context.Context, id int64) (*Equipment, error)
	CodeExists(ctx context.Context, code string, excludeID int64) (bool, error)
	Create(ctx context.Context, input EquipmentInput) (int64, error)
	Update(ctx context.Context, id int64, input EquipmentInput) error
	Delete(ctx context.Context, id int64) error
	List(ctx context.Context, filter EquipmentFilter) (EquipmentPage, error)
}

// SessionRepository adalah kontrak penyimpanan sesi login.
type SessionRepository interface {
	Create(ctx context.Context, session *Session) error
	FindWithUser(ctx context.Context, id string) (*Session, *User, error)
	Delete(ctx context.Context, id string) error
	SetFlash(ctx context.Context, id, message string) error
	TakeFlash(ctx context.Context, id string) (string, error)
	SetIntended(ctx context.Context, id, url string) error
	TakeIntended(ctx context.Context, id string) (string, error)
}
