.PHONY: all check cli-check landing-check assets install release clean \
	cli-fmt cli-clippy cli-test landing-format landing-lint landing-typecheck \
	landing-test landing-build

CLI_DIR := crates
LANDING_DIR := packages/landing

all: check

cli-fmt:
	cargo fmt --all -- --check

cli-clippy:
	cargo clippy --workspace --all-targets -- -D warnings

cli-test:
	cargo test --workspace

cli-check: cli-fmt cli-clippy cli-test

landing-format:
	cd $(LANDING_DIR) && pnpm format:check

landing-lint:
	cd $(LANDING_DIR) && pnpm lint

landing-typecheck:
	cd $(LANDING_DIR) && pnpm typecheck

landing-test:
	cd $(LANDING_DIR) && pnpm test:coverage

landing-build:
	cd $(LANDING_DIR) && pnpm build

landing-check: landing-lint landing-typecheck landing-test landing-build

assets:
	./assets/svg-to-png.sh
	./assets/sync-assets.sh

check: cli-check landing-check

install:
	cargo install --path crates/ovm-cli --bin ovm

release:
	gh release create latest --generate-notes

clean:
	cargo clean
	rm -rf $(LANDING_DIR)/.next $(LANDING_DIR)/out .turbo
