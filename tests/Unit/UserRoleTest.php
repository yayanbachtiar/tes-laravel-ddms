<?php

namespace Tests\Unit;

use App\Models\User;
use PHPUnit\Framework\TestCase;

/**
 * Unit test helper peran pada model User.
 */
class UserRoleTest extends TestCase
{
    public function test_is_admin_hanya_true_untuk_role_admin(): void
    {
        $this->assertTrue((new User(['role' => User::ROLE_ADMIN]))->isAdmin());
        $this->assertFalse((new User(['role' => User::ROLE_VIEWER]))->isAdmin());
    }

    public function test_is_viewer_hanya_true_untuk_role_viewer(): void
    {
        $this->assertTrue((new User(['role' => User::ROLE_VIEWER]))->isViewer());
        $this->assertFalse((new User(['role' => User::ROLE_ADMIN]))->isViewer());
    }

    public function test_role_tidak_dikenal_bukan_admin_maupun_viewer(): void
    {
        $user = new User(['role' => 'superuser']);

        $this->assertFalse($user->isAdmin());
        $this->assertFalse($user->isViewer());
    }
}
