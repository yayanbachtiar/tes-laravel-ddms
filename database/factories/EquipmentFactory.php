<?php

namespace Database\Factories;

use App\Models\Category;
use App\Models\Equipment;
use Illuminate\Database\Eloquent\Factories\Factory;

/**
 * @extends Factory<Equipment>
 */
class EquipmentFactory extends Factory
{
    public function definition(): array
    {
        return [
            'code' => 'EQ-'.fake()->unique()->numerify('####'),
            'name' => fake()->words(3, true),
            'category_id' => Category::factory(),
            'status' => Equipment::STATUS_AKTIF,
        ];
    }
}
