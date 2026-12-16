<?php

namespace Database\Seeders;

use App\Models\Category;
use App\Models\Equipment;
use Illuminate\Database\Seeder;

class EquipmentSeeder extends Seeder
{
    public function run(): void
    {
        $categories = Category::pluck('id', 'name');

        $items = [
            ['code' => 'ELK-001', 'name' => 'Laptop Lenovo ThinkPad', 'category' => 'Elektronik', 'status' => Equipment::STATUS_AKTIF],
            ['code' => 'ELK-002', 'name' => 'Monitor 24 inci', 'category' => 'Elektronik', 'status' => Equipment::STATUS_AKTIF],
            ['code' => 'ELK-003', 'name' => 'Printer Laser', 'category' => 'Elektronik', 'status' => Equipment::STATUS_NONAKTIF],
            ['code' => 'FRN-001', 'name' => 'Meja Kerja', 'category' => 'Furnitur', 'status' => Equipment::STATUS_AKTIF],
            ['code' => 'FRN-002', 'name' => 'Kursi Ergonomis', 'category' => 'Furnitur', 'status' => Equipment::STATUS_AKTIF],
            ['code' => 'ATK-001', 'name' => 'Paket Alat Tulis', 'category' => 'Alat Tulis', 'status' => Equipment::STATUS_AKTIF],
            ['code' => 'DPK-001', 'name' => 'Dispenser Air', 'category' => 'Peralatan Dapur Kantor', 'status' => Equipment::STATUS_AKTIF],
            ['code' => 'DPK-002', 'name' => 'Mesin Kopi', 'category' => 'Peralatan Dapur Kantor', 'status' => Equipment::STATUS_NONAKTIF],
        ];

        foreach ($items as $item) {
            Equipment::updateOrCreate(
                ['code' => $item['code']],
                [
                    'name' => $item['name'],
                    'category_id' => $categories[$item['category']],
                    'status' => $item['status'],
                ]
            );
        }
    }
}
