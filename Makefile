.PHONY: check test cli

# Everything a step must pass before it is called done.
check:
	cargo fmt --all --check
	cargo clippy --workspace --all-targets -- -D warnings
	cargo test --workspace

test:
	cargo test --workspace

# Run the command-line tool, e.g. `make cli ARGS="status"`.
cli:
	cargo run -p stund-cli -- $(ARGS)
