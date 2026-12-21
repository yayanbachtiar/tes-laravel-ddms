.PHONY: build run test migrate seed fresh tidy

build:
	go build -o katalog-peralatan .

run:
	go run .

test:
	go test ./... -v

migrate:
	go run . -migrate

seed:
	go run . -seed

fresh:
	go run . -fresh

tidy:
	go mod tidy
