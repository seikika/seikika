# Keep build outputs outside the subject, including during verification.
BUILD_DIR ?= $(abspath ../seikika-proof-target)
export CARGO_TARGET_DIR := $(BUILD_DIR)

.PHONY: check demo build replay
build:
	cargo build --locked

.PHONY: standards local-tools
local-tools: build
	cargo build --locked --example rust-metrics
	python3 -B tests/test_standards.py
	python3 -B tests/test_defects.py Defects

.PHONY: native-controls
native-controls: local-tools
	SEIKIKA_NATIVE_CONTROLS=1 python3 -B tests/test_defects.py NativeTools

check: local-tools
	python3 -B tests/live.py "$(BUILD_DIR)/debug/seikika"
	python3 -B tools/check.py

standards: local-tools
	python3 -B tools/check.py --all

demo: build
	python3 -B examples/demo.py "$(BUILD_DIR)/debug/seikika"

replay: build
	python3 -B trial/replay.py "$(BUILD_DIR)/debug/seikika" trial/evidence
	python3 -B trial/transfer.py "$(BUILD_DIR)/debug/seikika" replay trial/transfer.json

# The independent draft is needed only for cross-project checks.
SPEC_DIR ?= ../openclausespec-foundation
.PHONY: meta
meta: build
	python3 -B "$(SPEC_DIR)/reference.py"
	python3 -B tests/conformance.py "$(SPEC_DIR)" "$(BUILD_DIR)/debug/seikika"
	python3 -B tests/meta.py "$(SPEC_DIR)" "$(BUILD_DIR)/debug/seikika"
	python3 -B tests/amendment.py "$(SPEC_DIR)"
