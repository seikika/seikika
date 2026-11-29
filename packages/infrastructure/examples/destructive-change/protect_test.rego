package infrastructure.change_test

import data.infrastructure.change.findings
import rego.v1

decision(actions, protected) := actual if {
	actual := findings with input as {"resource_changes": [{"address": "aws_s3_bucket.archive", "change": {"actions": actions}}]}
		with data.protected_addresses as protected
}

test_create_and_update_are_allowed if {
	count(decision(["create"], ["aws_s3_bucket.archive"])) == 0
	count(decision(["update"], ["aws_s3_bucket.archive"])) == 0
}

test_replacement_deletes_a_protected_resource if {
	count(decision(["create", "delete"], ["aws_s3_bucket.archive"])) == 1
	count(decision(["delete", "create"], ["aws_s3_bucket.archive"])) == 1
	count(decision(["delete"], ["aws_s3_bucket.archive"])) == 1
}

test_out_of_scope_deletion if {
	count(decision(["delete"], [])) == 0
}

test_allow_requires_explicit_protection_scope if {
	plan := {"resource_changes": [{"address": "bucket", "change": {"actions": ["delete"]}}]}
	not data.infrastructure.change.allow with input as plan
	not data.infrastructure.change.allow with input as plan with data.protected_addresses as "bucket"
	not data.infrastructure.change.allow with input as plan with data.protected_addresses as [null]
	not data.infrastructure.change.allow with input as plan with data.protected_addresses as ["bucket"]
	data.infrastructure.change.allow with input as plan with data.protected_addresses as []
}

test_invalid_or_incomplete_plans_are_denied if {
	every plan in [
		{}, {"resource_changes": null}, {"resource_changes": [{}]},
		{"resource_changes": [{"address": "bucket", "change": {"actions": []}}]},
		{"resource_changes": [{"address": "bucket", "change": {"actions": ["unknown"]}}]},
		{"resource_changes": [], "errored": true}, {"resource_changes": [], "complete": false},
		{"resource_changes": [], "deferred_changes": [{}]},
	] {
		not data.infrastructure.change.allow with input as plan with data.protected_addresses as []
	}
}
