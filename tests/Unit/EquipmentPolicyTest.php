<?php

namespace Tests\Unit;

use App\Models\Equipment;
use App\Models\User;
use App\Policies\EquipmentPolicy;
use PHPUnit\Framework\TestCase;

/**
 * Unit test keputusan otorisasi EquipmentPolicy tanpa HTTP/database.
 * Admin boleh mengelola data, viewer hanya boleh melihat.
 */
class EquipmentPolicyTest extends TestCase
{
    private EquipmentPolicy $policy;

    private User $admin;

    private User $viewer;

    private Equipment $equipment;

    protected function setUp(): void
    {
        parent::setUp();

        $this->policy = new EquipmentPolicy;
        $this->admin = new User(['role' => User::ROLE_ADMIN]);
        $this->viewer = new User(['role' => User::ROLE_VIEWER]);
        $this->equipment = new Equipment(['code' => 'EQP-001', 'status' => Equipment::STATUS_AKTIF]);
    }

    public function test_admin_dan_viewer_boleh_melihat_daftar_dan_detail(): void
    {
        $this->assertTrue($this->policy->viewAny($this->admin));
        $this->assertTrue($this->policy->viewAny($this->viewer));
        $this->assertTrue($this->policy->view($this->admin, $this->equipment));
        $this->assertTrue($this->policy->view($this->viewer, $this->equipment));
    }

    public function test_hanya_admin_yang_boleh_menambah_peralatan(): void
    {
        $this->assertTrue($this->policy->create($this->admin));
        $this->assertFalse($this->policy->create($this->viewer));
    }

    public function test_hanya_admin_yang_boleh_mengubah_peralatan(): void
    {
        $this->assertTrue($this->policy->update($this->admin, $this->equipment));
        $this->assertFalse($this->policy->update($this->viewer, $this->equipment));
    }

    public function test_hanya_admin_yang_boleh_menghapus_peralatan(): void
    {
        $this->assertTrue($this->policy->delete($this->admin, $this->equipment));
        $this->assertFalse($this->policy->delete($this->viewer, $this->equipment));
    }
}
