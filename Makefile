# QunYingHui 群英會 — Xiangqi against Three Kingdoms heroes (Tauri 2 + Rust engine).
#
#   make setup    install the Tauri CLI and the pre-push hook
#   make test     run the tests
#   make check    everything CI gates on; run before push or tag

SHELL   := /bin/bash
CRATE   := src-tauri
OUT     := build
VERSION ?=

# Local builds skip the shipping LTO (Cargo.toml: lto = true, codegen-units = 1);
# the release workflow builds with Cargo.toml as written.
export CARGO_PROFILE_RELEASE_LTO           ?= false
export CARGO_PROFILE_RELEASE_CODEGEN_UNITS ?= 16

# The one pin for rustfmt and clippy. fmt/lint run locally (pre-push), not in CI.
# Bump on purpose, together with the fixes the new lints ask for.
LINT_RUST := 1.100

.DEFAULT_GOAL := help
.PHONY: help setup build run test lint fmt check clean release bump

help: ## Show this help
	@awk 'BEGIN {FS = ":.*## "} /^[a-zA-Z0-9_-]+:.*## / {printf "  \033[36m%-12s\033[0m %s\n", $$1, $$2}' $(MAKEFILE_LIST)

setup: ## Install the Tauri CLI and the pre-push hook
	cargo install tauri-cli --version "^2" --locked
	git config core.hooksPath .githooks

build: ## Dev build
	cd $(CRATE) && cargo build

run: ## Launch the app in dev mode
	cd $(CRATE) && cargo tauri dev

# --release because perft move-generation tests are too slow unoptimised.
test: ## Unit and integration tests (release profile, same as CI)
	cd $(CRATE) && cargo test --release --no-fail-fast

# The last line lets .githooks/pre-push skip a tree that already passed.
lint: ## Format and lint checks (run here and in pre-push, not in CI)
	cd $(CRATE) && cargo +$(LINT_RUST) fmt --check
	cd $(CRATE) && cargo +$(LINT_RUST) clippy --all-targets -- -D warnings
	@git diff --quiet HEAD && git rev-parse 'HEAD^{tree}' >"$$(git rev-parse --git-path lint-ok)" || true

fmt: ## Format in place, with the same rustfmt lint checks against
	cd $(CRATE) && cargo +$(LINT_RUST) fmt

check: lint test ## Everything CI gates on

clean: ## Remove build output
	rm -rf $(OUT)
	cd $(CRATE) && cargo clean

# Depends on check so every regression test (docs/regressions.md) passes before anything
# ships. Published builds come from the tag-triggered release workflow; this is the local
# macOS equivalent (a portable .app), used to try a build before tagging.
release: check ## Local macOS .app; needs VERSION=x.y.z
	@test -n "$(VERSION)" || { echo "VERSION is required: make release VERSION=x.y.z" >&2; exit 2; }
	@app=$$(sed -nE 's/^ *"version": "([^"]+)".*/\1/p' $(CRATE)/tauri.conf.json | head -1); \
		test "$$app" = "$(VERSION)" || { echo "tauri.conf.json is $$app, not $(VERSION); run make bump first" >&2; exit 1; }
	cd $(CRATE) && cargo tauri build --bundles app

# The release workflow refuses a tag that differs from either file, so both move together.
bump: ## Set the version in tauri.conf.json and Cargo.toml (VERSION=x.y.z)
	@test -n "$(VERSION)" || { echo "VERSION is required: make bump VERSION=x.y.z" >&2; exit 2; }
	sed -i '' -E 's/^(  "version": )"[^"]+"/\1"$(VERSION)"/' $(CRATE)/tauri.conf.json
	sed -i '' -E 's/^version = "[^"]+"/version = "$(VERSION)"/' $(CRATE)/Cargo.toml
	cd $(CRATE) && cargo update --workspace --offline
