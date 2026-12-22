.PHONY: check
check:
	python3 -B reference.py
	python3 -B -m unittest test_reference test_impact

.PHONY: independent
independent: check
	cd independent && npm test
	python3 -B compare.py

.PHONY: proof
proof:
	lean -DwarningAsError=true Intervals.lean
