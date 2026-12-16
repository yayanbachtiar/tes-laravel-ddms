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
            ->assertJsonPath('data.0.status', 'aktif');
    }
}
