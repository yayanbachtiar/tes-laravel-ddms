<?php

namespace Tests\Feature;

use App\Models\Category;
use App\Models\Equipment;
use App\Models\User;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

class EquipmentApiTest extends TestCase
{
    use RefreshDatabase;

    public function test_api_menolak_pengguna_belum_login_dengan_401(): void
    {
        $this->getJson(route('api.equipment.index'))
            ->assertUnauthorized()
            ->assertJson(['message' => 'Unauthenticated.']);
    }

    public function test_api_mengembalikan_daftar_peralatan_json_untuk_pengguna_login(): void
    {
        $category = Category::factory()->create(['name' => 'Elektronik']);
        Equipment::factory()->create([
            'code' => 'ELK-001',
            'name' => 'Laptop Lenovo ThinkPad',
            'category_id' => $category->id,
            'status' => Equipment::STATUS_AKTIF,
        ]);

        $viewer = User::factory()->viewer()->create();

        $this->actingAs($viewer)
            ->getJson(route('api.equipment.index'))
            ->assertOk()
            ->assertJsonPath('data.0.code', 'ELK-001')
            ->assertJsonPath('data.0.name', 'Laptop Lenovo ThinkPad')
            ->assertJsonPath('data.0.category', 'Elektronik')
            ->assertJsonPath('data.0.status', 'aktif')
            ->assertJsonPath('meta.total', 1)
            ->assertJsonPath('meta.current_page', 1)
            ->assertJsonPath('meta.last_page', 1)
            ->assertJsonPath('summary.total', 1)
            ->assertJsonPath('summary.aktif', 1)
            ->assertJsonPath('summary.nonaktif', 0);
    }

    public function test_api_dapat_mencari_berdasarkan_kode_atau_nama(): void
    {
        $category = Category::factory()->create(['name' => 'Elektronik']);
        Equipment::factory()->create(['code' => 'ELK-001', 'name' => 'Laptop Lenovo', 'category_id' => $category->id]);
        Equipment::factory()->create(['code' => 'FRN-001', 'name' => 'Meja Kerja', 'category_id' => $category->id]);
        Equipment::factory()->create(['code' => 'ELK-002', 'name' => 'Monitor 24 inci', 'category_id' => $category->id]);

        $viewer = User::factory()->viewer()->create();

        $this->actingAs($viewer)
            ->getJson(route('api.equipment.index', ['search' => 'laptop']))
            ->assertOk()
            ->assertJsonCount(1, 'data')
            ->assertJsonPath('data.0.code', 'ELK-001');

        $this->actingAs($viewer)
            ->getJson(route('api.equipment.index', ['search' => 'ELK']))
            ->assertOk()
            ->assertJsonCount(2, 'data')
            ->assertJsonPath('meta.total', 2);

        $this->actingAs($viewer)
            ->getJson(route('api.equipment.index', ['search' => 'tidak-ada']))
            ->assertOk()
            ->assertJsonCount(0, 'data')
            ->assertJsonPath('meta.total', 0)
            ->assertJsonPath('summary.total', 0);
    }

    public function test_api_dapat_memfilter_kategori_dan_status(): void
    {
        $elektronik = Category::factory()->create(['name' => 'Elektronik']);
        $furnitur = Category::factory()->create(['name' => 'Furnitur']);

        Equipment::factory()->create(['code' => 'ELK-001', 'category_id' => $elektronik->id, 'status' => Equipment::STATUS_AKTIF]);
        Equipment::factory()->create(['code' => 'ELK-002', 'category_id' => $elektronik->id, 'status' => Equipment::STATUS_NONAKTIF]);
        Equipment::factory()->create(['code' => 'FRN-001', 'category_id' => $furnitur->id, 'status' => Equipment::STATUS_AKTIF]);

        $viewer = User::factory()->viewer()->create();

        $this->actingAs($viewer)
            ->getJson(route('api.equipment.index', ['category_id' => $elektronik->id]))
            ->assertOk()
            ->assertJsonCount(2, 'data')
            ->assertJsonPath('summary.total', 2)
            ->assertJsonPath('summary.aktif', 1)
            ->assertJsonPath('summary.nonaktif', 1);

        $this->actingAs($viewer)
            ->getJson(route('api.equipment.index', ['status' => Equipment::STATUS_NONAKTIF]))
            ->assertOk()
            ->assertJsonCount(1, 'data')
            ->assertJsonPath('data.0.code', 'ELK-002');

        // Kombinasi kategori + status + pencarian.
        $this->actingAs($viewer)
            ->getJson(route('api.equipment.index', [
                'category_id' => $elektronik->id,
                'status' => Equipment::STATUS_AKTIF,
                'search' => 'ELK',
            ]))
            ->assertOk()
            ->assertJsonCount(1, 'data')
            ->assertJsonPath('data.0.code', 'ELK-001');
    }

    public function test_api_membagi_hasil_ke_dalam_halaman(): void
    {
        $category = Category::factory()->create();

        for ($i = 1; $i <= 10; $i++) {
            Equipment::factory()->create([
                'code' => sprintf('EQP-%03d', $i),
                'name' => "Peralatan {$i}",
                'category_id' => $category->id,
            ]);
        }

        $viewer = User::factory()->viewer()->create();

        $this->actingAs($viewer)
            ->getJson(route('api.equipment.index'))
            ->assertOk()
            ->assertJsonCount(8, 'data')
            ->assertJsonPath('meta.total', 10)
            ->assertJsonPath('meta.per_page', 8)
            ->assertJsonPath('meta.last_page', 2)
            ->assertJsonPath('meta.from', 1)
            ->assertJsonPath('meta.to', 8);

        $this->actingAs($viewer)
            ->getJson(route('api.equipment.index', ['page' => 2]))
            ->assertOk()
            ->assertJsonCount(2, 'data')
            ->assertJsonPath('meta.current_page', 2)
            ->assertJsonPath('meta.from', 9)
            ->assertJsonPath('meta.to', 10)
            ->assertJsonPath('data.0.code', 'EQP-009');

        $this->actingAs($viewer)
            ->getJson(route('api.equipment.index', ['per_page' => 3, 'page' => 2]))
            ->assertOk()
            ->assertJsonCount(3, 'data')
            ->assertJsonPath('meta.last_page', 4)
            ->assertJsonPath('data.0.code', 'EQP-004');
    }

    public function test_api_menolak_parameter_filter_tidak_valid(): void
    {
        $viewer = User::factory()->viewer()->create();

        $this->actingAs($viewer)
            ->getJson(route('api.equipment.index', ['status' => 'rusak']))
            ->assertUnprocessable()
            ->assertJsonValidationErrors('status');

        $this->actingAs($viewer)
            ->getJson(route('api.equipment.index', ['category_id' => 999]))
            ->assertUnprocessable()
            ->assertJsonValidationErrors('category_id');
    }
}
