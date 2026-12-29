TARGET := $(or $(CARGO_TARGET_DIR),target)
.PHONY: help build check demo release-build bench
help:
	@echo 'build          debug CLI'
	@echo 'check          format, lint, tests and lighthouse proof'
	@echo 'demo           temporary cold reader and target/demo.json'
	@echo 'release-build  optimized local binary'
	@echo 'bench          synthetic process measurements'
build:
	cargo build --locked
check:
	cargo fmt --check
	cargo clippy --locked --all-targets -- -D warnings
	cargo test --locked
	python3 -B scripts/test_directory.py
	$(MAKE) demo
demo: build
	cargo build --locked --example pointer_control
	python3 scripts/demo.py $(TARGET)/debug/majakka $(TARGET)/debug/examples/pointer_control $(TARGET)/demo.json
	cmp research/demo.json $(TARGET)/demo.json
release-build:
	cargo build --release --locked
bench: release-build
	python3 scripts/bench.py $(TARGET)/release/majakka
