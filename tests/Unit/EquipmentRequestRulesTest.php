<?php

namespace Tests\Unit;

use App\Http\Requests\EquipmentRequest;
use App\Models\Equipment;
use Illuminate\Routing\Route;
use Illuminate\Validation\Rules\Unique;
use ReflectionProperty;
use Tests\TestCase;

/**
 * Unit test konstruksi aturan validasi EquipmentRequest.
 *
 * Fokus pada aturan unik kode: saat membuat data baru tidak ada pengecualian,
 * saat mengubah data aturan harus mengabaikan id peralatan itu sendiri
 * agar penyimpanan tanpa mengganti kode tetap berhasil.
 */
class EquipmentRequestRulesTest extends TestCase
{
    public function test_aturan_wajib_untuk_kode_nama_kategori_dan_status(): void
    {
        $rules = $this->requestWithoutEquipment()->rules();

        foreach (['code', 'name', 'category_id', 'status'] as $field) {
            $this->assertArrayHasKey($field, $rules);
            $this->assertContains('required', $rules[$field], "Field {$field} harus wajib diisi.");
        }
    }

    public function test_aturan_unik_kode_tanpa_pengecualian_saat_membuat_data_baru(): void
    {
        $unique = $this->uniqueRule($this->requestWithoutEquipment()->rules());

        $this->assertNull($this->ignoredId($unique));
    }

    public function test_aturan_unik_kode_mengabaikan_id_sendiri_saat_update(): void
    {
        $equipment = new Equipment(['code' => 'EQP-001']);
        $equipment->id = 42;

        $unique = $this->uniqueRule($this->requestWithEquipment($equipment)->rules());

        $this->assertSame(42, $this->ignoredId($unique));
    }

    private function requestWithoutEquipment(): EquipmentRequest
    {
        $request = new EquipmentRequest;
        $request->setRouteResolver(fn () => $this->routeWithParameters('POST', 'equipment', []));

        return $request;
    }

    private function requestWithEquipment(Equipment $equipment): EquipmentRequest
    {
        $request = new EquipmentRequest;
        $request->setRouteResolver(
            fn () => $this->routeWithParameters('PUT', 'equipment/{equipment}', ['equipment' => $equipment])
        );

        return $request;
    }

    /**
     * Buat route dengan parameter yang sudah ter-bind, tanpa request HTTP.
     *
     * @param  array<string, mixed>  $parameters
     */
    private function routeWithParameters(string $method, string $uri, array $parameters): Route
    {
        $route = new Route($method, $uri, []);

        $property = new ReflectionProperty($route, 'parameters');
        $property->setAccessible(true);
        $property->setValue($route, $parameters);

        return $route;
    }

    /**
     * @param  array<string, mixed>  $rules
     */
    private function uniqueRule(array $rules): Unique
    {
        foreach ($rules['code'] as $rule) {
            if ($rule instanceof Unique) {
                return $rule;
            }
        }

        $this->fail('Aturan unik untuk kode peralatan tidak ditemukan.');
    }

    private function ignoredId(Unique $rule): mixed
    {
        $property = new ReflectionProperty($rule, 'ignore');
        $property->setAccessible(true);

        return $property->getValue($rule);
    }
}
