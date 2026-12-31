TARGET := $(or $(CARGO_TARGET_DIR),target)
.PHONY: help build check demo release-build bench
help:
	@echo "site-build     local field manual with supplied fonts"
	@echo "site-public    static build with self-hosted webfonts"
	@echo "site-preview   build and serve the manual on loopback"
	@echo "site-check     verify routes, assets and offline examples"
	@echo "site-test      run checks and browser review"
	@echo 'build          debug CLI'
	@echo 'check          format, lint, tests and lighthouse proof'
	@echo 'demo           temporary cold reader and target/demo.json'
	@echo 'portable       two-profile signed directory proof with socket denial'
	@echo "follow         simulated signed directory gateway tests"
	@echo "follow-walk    Bash and Nushell fixture walkthroughs"
	@echo "follow-smoke   private Freenet website transport check"
	@echo "follow-live    private Freenet Placeville proof"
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
	$(MAKE) portable
	$(MAKE) follow
.PHONY: follow follow-live follow-smoke follow-walk

follow-walk: build
	python3 -B scripts/follow.py $(TARGET)/debug/majakka bash
	python3 -B scripts/follow.py $(TARGET)/debug/majakka nu
follow: build
	python3 -B scripts/follow.py $(TARGET)/debug/majakka
follow-live: build
	ulimit -c 0 && unshare -Urn python3 -B scripts/follow_live.py $(TARGET)/debug/majakka
follow-smoke:
	unshare -Urn python3 -B scripts/lab.py
.PHONY: portable
portable: build
	python3 -B scripts/portable.py $(TARGET)/debug/majakka
demo: build
	cargo build --locked --example pointer_control
	python3 -B scripts/demo.py $(TARGET)/debug/majakka $(TARGET)/debug/examples/pointer_control $(TARGET)/demo.json
	cmp research/demo.json $(TARGET)/demo.json
release-build:
	cargo build --release --locked
bench: release-build
	python3 scripts/bench.py $(TARGET)/release/majakka

SITE_PORT ?= 8176
.PHONY: site site-build site-public site-preview site-dev site-check site-test
site site-build:
	python3 site/build.py
site-public:
	python3 site/build.py --public
	python3 -B site/check.py --public
site-dev site-preview: site-build
	python3 site/serve.py $(SITE_PORT)
site-check: site-build site-public release-build
	diff -qr dist/site dist/site-public
	python3 -B site/check.py --examples
site-test: site-check
	node site/browser.cjs
