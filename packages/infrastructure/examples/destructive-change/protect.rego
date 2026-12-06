package infrastructure.change

import rego.v1

# Addresses come from the release owner's inventory for this deployment target.
findings contains sprintf("%s: protected resource scheduled for deletion", [resource.address]) if {
	some resource in input.resource_changes
	resource.address in data.protected_addresses
	"delete" in resource.change.actions
}

# The gate consumes allow. An empty list of findings alone is insufficient.
default allow := false

allow if {
	is_array(data.protected_addresses)
	every address in data.protected_addresses {
		is_string(address)
		trim_space(address) != ""
	}
	is_array(input.resource_changes)
	object.get(input, "errored", false) == false
	object.get(input, "complete", true) == true
	object.get(input, "deferred_changes", []) == []
	every resource in input.resource_changes {
		is_string(resource.address)
		trim_space(resource.address) != ""
		is_array(resource.change.actions)
		count(resource.change.actions) > 0
		every action in resource.change.actions {
			action in {"no-op", "create", "read", "update", "delete"}
		}
	}
	count(findings) == 0
}
