// A conformance source with an interrupted scan and a deletion.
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
	changed := func(_ context.Context, emit func(string, connector.Data) error) error {
		if err := emit("item:kept", connector.Data{"title": "kept"}); err != nil {
			return err
		}
		return emit("item:gone", connector.Deleted)
	}
	lookup := func(_ context.Context, id string) (connector.Data, error) {
		return map[string]connector.Data{"item:kept": {"title": "kept"}, "item:gone": connector.Deleted}[id], nil
	}
	if err := connector.Serve(connector.Source{Name: "catalog", Version: "0.1.0",
		Kinds: map[string]connector.RecordKind{"empty": {Scan: empty}, "broken": {Scan: broken},
			"changed": {Scan: changed, Lookup: lookup}}}); err != nil {
		log.Fatal(err)
	}
}
