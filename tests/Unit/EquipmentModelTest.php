<?php

namespace Tests\Unit;

use App\Models\Category;
use App\Models\Equipment;
use Illuminate\Database\Eloquent\Relations\BelongsTo;
use Illuminate\Database\Eloquent\Relations\HasMany;
use Tests\TestCase;

/**
 * Unit test model Equipment dan Category tanpa database:
 * helper status, relasi, dan mass assignment.
 */
class EquipmentModelTest extends TestCase
{
    public function test_is_active_mengikuti_status_peralatan(): void
    {
        $this->assertTrue((new Equipment(['status' => Equipment::STATUS_AKTIF]))->isActive());
        $this->assertFalse((new Equipment(['status' => Equipment::STATUS_NONAKTIF]))->isActive());
    }

    public function test_equipment_belongs_to_category(): void
    {
        $relation = (new Equipment)->category();

        $this->assertInstanceOf(BelongsTo::class, $relation);
        $this->assertInstanceOf(Category::class, $relation->getRelated());
        $this->assertSame('category_id', $relation->getForeignKeyName());
    }

    public function test_category_has_many_equipment(): void
    {
        $relation = (new Category)->equipment();

        $this->assertInstanceOf(HasMany::class, $relation);
        $this->assertInstanceOf(Equipment::class, $relation->getRelated());
        $this->assertSame('category_id', $relation->getForeignKeyName());
    }

    public function test_hanya_kolom_yang_diizinkan_yang_bisa_diisi_massal(): void
    {
        $equipment = new Equipment([
            'code' => 'EQP-001',
            'name' => 'Laptop',
            'category_id' => 1,
            'status' => Equipment::STATUS_AKTIF,
            'id' => 99,
        ]);

        $this->assertSame('EQP-001', $equipment->code);
        $this->assertSame('Laptop', $equipment->name);
        $this->assertSame(1, $equipment->category_id);
        $this->assertNull($equipment->id, 'Kolom id tidak boleh terisi lewat mass assignment.');
    }
}
