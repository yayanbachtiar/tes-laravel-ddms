<?php

namespace Tests\Feature;

use App\Models\Category;
use App\Models\Equipment;
use App\Models\User;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

class EquipmentTest extends TestCase
{
    use RefreshDatabase;

    private User $admin;

    private User $viewer;

    private Category $category;

    protected function setUp(): void
    {
        parent::setUp();

        $this->admin = User::factory()->admin()->create();
        $this->viewer = User::factory()->viewer()->create();
        $this->category = Category::factory()->create(['name' => 'Elektronik']);
    }

    private function validPayload(array $overrides = []): array
    {
        return array_merge([
            'code' => 'ELK-100',
            'name' => 'Laptop Uji',
            'category_id' => $this->category->id,
            'status' => Equipment::STATUS_AKTIF,
        ], $overrides);
    }

    /**
     * Tes wajib 1: viewer tidak dapat mengubah data melalui backend,
     * meskipun request dikirim langsung ke endpoint (tanpa lewat UI).
     */
    public function test_viewer_tidak_dapat_mengubah_data_melalui_backend(): void
    {
        $equipment = Equipment::factory()->create(['category_id' => $this->category->id]);

        // Viewer tidak dapat menambah data.
        $this->actingAs($this->viewer)
            ->post(route('equipment.store'), $this->validPayload())
            ->assertForbidden();
        $this->assertDatabaseMissing('equipment', ['code' => 'ELK-100']);

        // Viewer tetap ditolak 403 meskipun payload yang dikirim tidak valid.
        $this->actingAs($this->viewer)
            ->post(route('equipment.store'), [])
            ->assertForbidden();

        // Viewer tidak dapat membuka form tambah/ubah.
        $this->actingAs($this->viewer)
            ->get(route('equipment.create'))
            ->assertForbidden();
        $this->actingAs($this->viewer)
            ->get(route('equipment.edit', $equipment))
            ->assertForbidden();

        // Viewer tidak dapat mengubah data.
        $this->actingAs($this->viewer)
            ->put(route('equipment.update', $equipment), $this->validPayload([
                'code' => $equipment->code,
                'name' => 'Nama Diubah Viewer',
            ]))
            ->assertForbidden();
        $this->assertDatabaseHas('equipment', [
            'id' => $equipment->id,
            'name' => $equipment->name,
        ]);

        // Viewer tidak dapat menghapus data.
        $this->actingAs($this->viewer)
            ->delete(route('equipment.destroy', $equipment))
            ->assertForbidden();
        $this->assertDatabaseHas('equipment', ['id' => $equipment->id]);
    }

    /**
     * Tes wajib 2: penambahan peralatan dengan kode duplikat ditolak.
     */
    public function test_penambahan_dengan_kode_duplikat_ditolak(): void
    {
        Equipment::factory()->create([
            'code' => 'ELK-100',
            'category_id' => $this->category->id,
        ]);

        $this->actingAs($this->admin)
            ->post(route('equipment.store'), $this->validPayload())
            ->assertSessionHasErrors('code');

        $this->assertSame(1, Equipment::where('code', 'ELK-100')->count());
    }

    /**
     * Tes wajib 3: perubahan data tanpa mengganti kode berhasil disimpan.
     */
    public function test_perubahan_tanpa_mengganti_kode_berhasil_disimpan(): void
    {
        $equipment = Equipment::factory()->create([
            'code' => 'ELK-100',
            'name' => 'Nama Lama',
            'category_id' => $this->category->id,
            'status' => Equipment::STATUS_AKTIF,
        ]);

        $this->actingAs($this->admin)
            ->put(route('equipment.update', $equipment), $this->validPayload([
                'name' => 'Nama Baru',
                'status' => Equipment::STATUS_NONAKTIF,
            ]))
            ->assertRedirect(route('equipment.index'))
            ->assertSessionHas('success');

        $this->assertDatabaseHas('equipment', [
            'id' => $equipment->id,
            'code' => 'ELK-100',
            'name' => 'Nama Baru',
            'status' => Equipment::STATUS_NONAKTIF,
        ]);
    }

    public function test_admin_dapat_menambah_dan_menghapus_peralatan(): void
    {
        $this->actingAs($this->admin)
            ->post(route('equipment.store'), $this->validPayload())
            ->assertRedirect(route('equipment.index'))
            ->assertSessionHas('success');

        $equipment = Equipment::where('code', 'ELK-100')->firstOrFail();

        $this->actingAs($this->admin)
            ->delete(route('equipment.destroy', $equipment))
            ->assertRedirect(route('equipment.index'))
            ->assertSessionHas('success');

        $this->assertDatabaseMissing('equipment', ['id' => $equipment->id]);
    }

    public function test_validasi_menolak_input_kosong(): void
    {
        $this->actingAs($this->admin)
            ->post(route('equipment.store'), [
                'code' => '',
                'name' => '',
                'category_id' => '',
                'status' => '',
            ])
            ->assertSessionHasErrors(['code', 'name', 'category_id', 'status']);
    }

    public function test_update_ke_kode_milik_peralatan_lain_ditolak(): void
    {
        Equipment::factory()->create([
            'code' => 'ELK-001',
            'category_id' => $this->category->id,
        ]);
        $equipment = Equipment::factory()->create([
            'code' => 'ELK-002',
            'category_id' => $this->category->id,
        ]);

        $this->actingAs($this->admin)
            ->put(route('equipment.update', $equipment), $this->validPayload([
                'code' => 'ELK-001',
            ]))
            ->assertSessionHasErrors('code');
    }

    public function test_pengguna_belum_login_diarahkan_ke_login(): void
    {
        $this->get(route('equipment.index'))->assertRedirect(route('login'));
    }

    public function test_admin_dapat_membuka_form_tambah_dan_ubah(): void
    {
        $equipment = Equipment::factory()->create(['category_id' => $this->category->id]);

        $this->actingAs($this->admin)
            ->get(route('equipment.create'))
            ->assertOk()
            ->assertSee($this->category->name);

        $this->actingAs($this->admin)
            ->get(route('equipment.edit', $equipment))
            ->assertOk()
            ->assertSee($equipment->code);
    }

    public function test_viewer_dapat_melihat_daftar_peralatan(): void
    {
        $this->actingAs($this->viewer)
            ->get(route('equipment.index'))
            ->assertOk();
    }
}
