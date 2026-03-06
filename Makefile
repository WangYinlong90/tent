PREFIX ?= $(HOME)/.local

build:
	cargo build --release --features man

install: build
	install -d $(PREFIX)/bin
	install target/release/tent $(PREFIX)/bin/tent
	install -d $(PREFIX)/share/man/man1
	target/release/tent man > $(PREFIX)/share/man/man1/tent.1

uninstall:
	rm -f $(PREFIX)/bin/tent
	rm -f $(PREFIX)/share/man/man1/tent.1

lint:
	cargo fmt --check
	cargo clippy -- -D warnings

fmt:
	cargo fmt

.PHONY: build install uninstall lint fmt
