D := scripts/with-devroot.sh

.PHONY: check fmt lint test bindings build dev e2e devroot package screenshots

check: lint test bindings
	@echo "check: all green"

lint:
	npm run --silent format:check
	npm run --silent lint
	npm run --silent typecheck
	cargo fmt --all --check
	$(D) cargo clippy --workspace --all-targets --quiet -- -D warnings

test:
	$(D) cargo test --workspace --quiet
	npm run --silent test

# Fails if the generated TypeScript bindings are not what is committed/staged.
bindings:
	git add --intent-to-add src/bindings
	git diff --exit-code --stat -- src/bindings

fmt:
	cargo fmt --all
	npm run --silent format

build:
	$(D) npx tauri build --no-bundle
	cargo build --release --quiet -p deepwork-blockd

dev:
	$(D) npx tauri dev

e2e: build
	$(D) e2e/run.sh

devroot:
	scripts/devroot-setup.sh

# Arch package from the working tree; -d skips the pacman dependency check because
# webkit2gtk-4.1 may come from the dev root (D7). Output: packaging/arch/*.pkg.tar.zst
package:
	cd packaging/arch && ../../$(D) makepkg -f -d --noconfirm --cleanbuild

# Regenerate the README screenshots from seeded demo data.
screenshots: build
	SHOTS_DIR=$(CURDIR)/docs/screenshots $(D) e2e/run.sh e2e/screenshots.e2e.mjs
