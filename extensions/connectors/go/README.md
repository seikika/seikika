# Go connector SDK

[Test a Go connector against the stdio contract](https://seikika.com/authors/connector-quickstart/).

Use Go 1.21 or later. In a new consumer directory, point the module at your checkout. The SDK uses the standard library.

```sh
go mod init example.com/inventory
go mod edit -require=github.com/seikika/seikika/extensions/connectors/go@v0.0.0
go mod edit -replace=github.com/seikika/seikika/extensions/connectors/go=/absolute/path/to/seikika/extensions/connectors/go
```

Save this as `main.go` and run `go build -o inventory .`. Supply the resulting executable after `--` in the author guide's `seikika connector test --name example` command.

```go
package main

import (
	"context"
	"log"

	connector "github.com/seikika/seikika/extensions/connectors/go"
)

func main() {
	items := map[string]connector.Data{
		"example:alpha": {"id": "alpha", "title": "Example alpha"},
	}
	source := connector.RecordKind{
		Scan: func(_ context.Context, emit func(string, connector.Data) error) error {
			for id, data := range items {
				if err := emit(id, data); err != nil {
					return err
				}
			}
			return nil
		},
		Lookup: func(_ context.Context, id string) (connector.Data, error) {
			return items[id], nil
		},
	}
	if err := connector.Serve(connector.Source{
		Name: "example", Version: "0.1.0",
		Kinds: map[string]connector.RecordKind{"example-item": source},
	}); err != nil {
		log.Fatal(err)
	}
}
```

Use the callback context when reading an upstream service. Return a `*connector.Error` to report a typed diagnostic and a regular error to signal a generic source failure. The [Grafana example](cmd/grafana-dashboards/main.go) makes an HTTP request with a deadline. [Full author guide and protocol](../README.md)

Pass `connector.Deleted` to `emit`, or return it from `Lookup`, when the source itself reports that it deleted the item. The portal then removes the record at once. A `nil` answer from `Lookup` leaves the record until the next full scan.
