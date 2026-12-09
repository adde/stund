.PHONY: check check-gui test cli dev web app install install-cli

# Everything a step must pass before it is called done.
check:
	cargo fmt --all --check
	cargo clippy --workspace --all-targets -- -D warnings
	cargo test --workspace
	cd app && pnpm install --frozen-lockfile
	cd app && pnpm check
	cd app && pnpm test
	cd app && pnpm build

# The window code of the desktop app (the `gui` feature of stund-app) needs
# the system webview to build, so it is not part of the default workspace
# build. On a Mac it is checked natively and is part of `check`. Elsewhere this
# type-checks it for macOS instead, which needs zig and cargo-zigbuild.
ifeq ($(shell uname),Darwin)
check: check-gui
check-gui:
	cargo clippy -p stund-app --features gui --all-targets -- -D warnings
else
check-gui:
	cargo-zigbuild clippy -p stund-app --features gui --all-targets \
		--target aarch64-apple-darwin -- -D warnings
endif

test:
	cargo test --workspace

# Run the command-line tool, e.g. `make cli ARGS="status"`.
cli:
	cargo run -p stund-cli -- $(ARGS)

# The desktop app with live reload.
dev:
	cd app && pnpm tauri dev

# The frontend alone in a browser, against mock data: http://localhost:1420
web:
	cd app && pnpm dev

# macOS only: build Stund.app.
APP := target/release/bundle/macos/Stund.app

app:
ifneq ($(shell uname),Darwin)
	@echo "make app: Stund.app can only be built on macOS." >&2; exit 1
else
	cd app && pnpm install --frozen-lockfile && pnpm tauri build
	@echo "Built $(CURDIR)/$(APP)"
endif

# Replaces /Applications/Stund.app with a fresh build. Touches nothing else;
# the database is not in the bundle.
install: app
	rm -rf /Applications/Stund.app
	ditto $(APP) /Applications/Stund.app
	@echo "Installed /Applications/Stund.app"

# Puts the `stund` command in ~/.cargo/bin.
install-cli:
	cargo install --path crates/stund-cli
