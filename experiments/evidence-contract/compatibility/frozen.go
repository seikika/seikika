// Frozen v1 envelope reader. Build this file alone with Go 1.27.
// Recognition implies neither authorization nor trust in connector data.
package main

import (
	"bytes"
	"encoding/json/jsontext"
	"encoding/json/v2"
	"fmt"
	"io"
	"os"
	"regexp"
)

const (
	maxBytes   = 32 << 20
	maxInteger = 1<<53 - 1
)

var (
	token   = regexp.MustCompile(`^[a-zA-Z0-9][a-zA-Z0-9_.:-]{0,127}$`)
	digest  = regexp.MustCompile(`^[0-9a-f]{64}$`)
	control = regexp.MustCompile(`[\x00-\x1f\x7f]`)
)

func opaque(s string) bool {
	return len(s) > 0 && len(s) <= 1024 && !control.MatchString(s)
}

// jsontext rejects duplicate names and ill-formed Unicode by default.
// Check depth and number spelling even in unknown formats and opaque data.
func validEncoding(raw []byte) bool {
	d := jsontext.NewDecoder(bytes.NewBuffer(raw))
	if d.PeekKind() != jsontext.KindBeginObject {
		return false
	}
	for {
		t, err := d.ReadToken()
		if err != nil {
			return false
		}
		if t.Kind() == jsontext.KindNumber {
			n, err := t.Int()
			if err != nil || n < -maxInteger || n > maxInteger || t.String() == "-0" {
				return false
			}
		}
		if d.StackDepth() > 48 {
			return false
		}
		if d.StackDepth() == 0 {
			_, err := d.ReadToken()
			return err == io.EOF
		}
	}
}

type envelope struct {
	Format     string                    `json:"format"`
	Requires   []string                  `json:"requires"`
	Extensions map[string]jsontext.Value `json:"extensions"`
	Scope      string                    `json:"scope"`
	Portal     string                    `json:"portal"`
	Connector  string                    `json:"connector"`
	Issuer     string                    `json:"issuer"`
	ID         string                    `json:"id"`
	Attempt    string                    `json:"attempt"`
	State      struct {
		Scheme string `json:"scheme"`
		Value  string `json:"value"`
	} `json:"state"`
	Task      string         `json:"task"`
	Artifact  string         `json:"artifact"`
	Procedure string         `json:"procedure"`
	Observed  int64          `json:"observed"`
	Records   jsontext.Value `json:"records"`
}

type record struct {
	Kind       string         `json:"kind"`
	ExternalID string         `json:"externalId"`
	Observed   int64          `json:"observed"`
	Data       jsontext.Value `json:"data"`
}

// Read the validated array one row at a time. Retain only the identity set.
func (e *envelope) validRecords() bool {
	if e.Records.Kind() != jsontext.KindBeginArray {
		return false
	}
	d := jsontext.NewDecoder(bytes.NewBuffer(e.Records))
	if _, err := d.ReadToken(); err != nil {
		return false
	}
	seen := make(map[[2]string]bool)
	for d.PeekKind() != jsontext.KindEndArray {
		var r record
		if err := json.UnmarshalDecode(d, &r, json.RejectUnknownMembers(true)); err != nil {
			return false
		}
		key := [2]string{r.Kind, r.ExternalID}
		if seen[key] || !token.MatchString(r.Kind) || !opaque(r.ExternalID) ||
			r.Observed <= 0 || r.Observed > e.Observed || r.Data.Kind() != jsontext.KindBeginObject {
			return false
		}
		seen[key] = true
	}
	return len(seen) > 0
}

func (e *envelope) valid() bool {
	for _, name := range []string{e.Scope, e.Portal, e.Connector, e.Issuer, e.ID, e.Attempt, e.Procedure, e.State.Scheme} {
		if !token.MatchString(name) {
			return false
		}
	}
	if e.Requires == nil || e.Extensions == nil {
		return false
	}
	for name := range e.Extensions {
		if !token.MatchString(name) {
			return false
		}
	}
	required := make(map[string]bool)
	for _, name := range e.Requires {
		if _, present := e.Extensions[name]; !present || required[name] {
			return false
		}
		required[name] = true
	}
	return opaque(e.State.Value) && digest.MatchString(e.Task) && digest.MatchString(e.Artifact) &&
		e.Observed > 0 && e.validRecords()
}

func classify(raw []byte) string {
	var header struct {
		Format string `json:"format"`
	}
	if len(raw) > maxBytes || !validEncoding(raw) || json.Unmarshal(raw, &header) != nil || header.Format == "" {
		return "invalid"
	}
	if header.Format != "seikika.observations/1" {
		return "unsupported"
	}
	var e envelope
	if json.Unmarshal(raw, &e, json.RejectUnknownMembers(true)) != nil || !e.valid() {
		return "invalid"
	}
	if len(e.Requires) != 0 {
		return "unsupported"
	}
	switch e.State.Scheme {
	case "git", "tree", "sql", "image", "window", "publication":
		return "ok"
	default:
		return "unsupported"
	}
}

func main() {
	raw, err := io.ReadAll(io.LimitReader(os.Stdin, maxBytes+1))
	result := "invalid"
	if err == nil {
		result = classify(raw)
	}
	if len(os.Args) == 1 {
		fmt.Println(result)
		return
	}
	if len(os.Args) != 2 || os.Args[1] != "relay" || result != "ok" {
		os.Exit(1)
	}
	if _, err := os.Stdout.Write(raw); err != nil {
		os.Exit(1)
	}
}
