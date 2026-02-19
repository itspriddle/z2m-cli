.PHONY: build test lint fmt check install

build:
	cargo build

test:
	cargo test

lint:
	cargo clippy -- -D warnings

fmt:
	cargo fmt

check:
	cargo fmt -- --check
	cargo clippy -- -D warnings
	cargo test

PREFIX ?= /usr/local

install:
	cargo install --path .
	cargo run -- completions bash > "$(PREFIX)/share/bash-completion/completions/z2m"
	cargo run -- completions zsh > "$(PREFIX)/share/zsh/site-functions/_z2m"
	cargo run -- completions fish > "$(PREFIX)/share/fish/vendor_completions.d/z2m.fish"
	mkdir -p "$(PREFIX)/share/man/man1"
	cargo run -- manpage "$(PREFIX)/share/man/man1"
