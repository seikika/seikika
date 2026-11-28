// A two-kind conformance source with an interrupted scan.
package main

import (
	"context"
	"errors"
	"log"

	connector "github.com/seikika/seikika/extensions/connectors/go"
)

func main() {
	empty := func(context.Context, func(string, connector.Data) error) error { return nil }
	broken := func(_ context.Context, emit func(string, connector.Data) error) error {
		if err := emit("item:first", connector.Data{"title": "first"}); err != nil {
			return err
		}
		return errors.New("private diagnostic")
	}
	if err := connector.Serve(connector.Source{Name: "catalog", Version: "0.1.0",
		Kinds: map[string]connector.RecordKind{"empty": {Scan: empty}, "broken": {Scan: broken}}}); err != nil {
		log.Fatal(err)
	}
}
