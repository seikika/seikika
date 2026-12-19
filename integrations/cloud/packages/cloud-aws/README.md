# AWS inventory

Use AWS CLI v2 with a read-only profile named for each account ID. The adapter
checks the caller through STS and lists general-purpose S3 buckets. It requests
the location when the list omits the region. Missing permissions stop the capture.
Protect the plan independently. [Run the package](../../README.md).

```json
{"provider":"aws","scopes":{"123456789012":{"minimum":{"Buckets":1},"requiredIds":["cloud-resource:aws/123456789012/bucket/blue"],"owners":{"blue":"group:storage"}}}}
```

## Add compute evidence

Explicitly list regions to enable EC2 and IAM. Pick independent coverage floors.
The collector lists roles, their attached managed policy ARNs and instance profiles
once per account. For each region it describes VPCs, subnets, security groups and
instances. It retains relationship IDs and discards tags, trust documents and rules.
IAM requires one attached-policy list per role. Budget for that call count and
the 15-minute freshness window.

```json
{
  "provider": "aws",
  "scopes": {
    "123456789012": {
      "options": {"regions": ["us-east-1"]},
      "minimum": {
        "Buckets": 0, "Roles": 1, "InstanceProfiles": 1, "Vpcs": 1,
        "Subnets": 1, "SecurityGroups": 1, "Instances": 1
      },
      "requiredIds": ["aws-instance:123456789012/us-east-1/i-1"],
      "owners": {"us-east-1/i-1": "group:checkout"}
    }
  }
}
```

Counts span all selected regions. Protect critical IDs in each. CloudResource
includes buckets and instances. AwsInstance exposes subnet-to-VPC membership,
security groups and the four-hop path through profile, role, grant and policy.
An attachment establishes a review lead. Inline policies, users, trust, explicit
denies, permission boundaries, network reachability and effective access remain
outside this check. The trial assumes ordinary VPC instances and same-VPC
groups. Unsupported network relationships stop the snapshot.
