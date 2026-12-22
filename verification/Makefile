BUILD_DIR ?= $(abspath ../target/verification)
export CARGO_TARGET_DIR := $(BUILD_DIR)
CLI := $(BUILD_DIR)/debug/seikika-verify
SPEC_DIR ?= ../openclausespec

.PHONY: build check demo replay meta
build:
	cargo build --locked

check: build
	python3 -B tests/boundaries.py
	cargo fmt --all --check
	cargo clippy --locked --workspace --all-targets -- -D warnings
	cargo test --locked --workspace
	python3 -B tests/live.py "$(CLI)"

demo: build
	python3 -B examples/demo.py "$(CLI)"

replay: build
	python3 -B trial/replay.py "$(CLI)" trial/evidence --impact "$(SPEC_DIR)/impact.py"
	python3 -B trial/transfer.py "$(CLI)" replay trial/transfer.json

meta: build
	python3 -B "$(SPEC_DIR)/impact.py" analyze standards/*.yaml --format text
	python3 -B tests/conformance.py "$(SPEC_DIR)" "$(CLI)"
	python3 -B tests/meta.py "$(SPEC_DIR)" "$(CLI)"
	python3 -B tests/amendment.py "$(SPEC_DIR)"

.PHONY: handbook
handbook: build
	python3 -B ../experiments/benchmark-authoring/test_claims.py
	VERIFY="$(CLI)" python3 -B ../experiments/professional-use/verify_use.py
	python3 -B guide/test_guide.py "$(CLI)"
	python3 -B guide/test_inspection.py
	python3 -B product/design/test_panel.py "$(CLI)"

.PHONY: benchmark
benchmark: build
	python3 -B trial/benchmark.py "$(CLI)" --controls | diff -u ../benchmark/controls.json -
	python3 -B trial/benchmark.py "$(CLI)"
