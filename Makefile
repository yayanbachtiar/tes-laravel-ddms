.PHONY: build run test migrate seed fresh fmt check

build:
	cargo build --release

run:
	cargo run

test:
	cargo test

migrate:
	cargo run -- -migrate

seed:
	cargo run -- -seed

fresh:
	cargo run -- -fresh

fmt:
	cargo fmt

check:
	cargo check --all-targets
