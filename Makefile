.PHONY: build run test migrate seed fresh fmt vet tidy

build:
	go build -o katalog-peralatan ./cmd/server

run:
	go run ./cmd/server

test:
	go test ./... -v

migrate:
	go run ./cmd/server -migrate

seed:
	go run ./cmd/server -seed

fresh:
	go run ./cmd/server -fresh

fmt:
	gofmt -w .

vet:
	go vet ./...

tidy:
	go mod tidy
