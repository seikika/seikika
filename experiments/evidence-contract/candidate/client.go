// Command client exchanges one observation per request. Identity conflicts,
// provenance and policy decisions belong to consumers of the decoded record.
package main

import (
	"bufio"
	"bytes"
	"encoding/json"
	"log"
	"os"
	"regexp"
	"strconv"
)

var (
	token  = regexp.MustCompile(`^[A-Za-z0-9._:-]{1,128}$`)
	commit = regexp.MustCompile(`^[0-9a-f]{40}$`)
	digest = regexp.MustCompile(`^[0-9a-f]{64}$`)
)

// Keep keys case sensitive and retain number spellings until validation.
// Every required string is nonempty and every integer is nonnegative.
type object map[string]json.RawMessage

func (o object) text(key string) string {
	var s string
	if json.Unmarshal(o[key], &s) != nil {
		return ""
	}
	return s
}

func (o object) number(key string) int64 {
	n, err := strconv.ParseUint(string(o[key]), 10, 63)
	if err != nil {
		return -1
	}
	return int64(n)
}

// Struct field order defines the packet encoding. An absent v2 field differs
// from an observed zero or false, so only v2 additions may be omitted.
type observation struct {
	Version   int64  `json:"version"`
	Source    string `json:"source"`
	ID        string `json:"id"`
	Subject   string `json:"subject"`
	Revision  string `json:"revision"`
	Observed  int64  `json:"observed"`
	Task      string `json:"task"`
	Native    string `json:"native"`
	Procedure string `json:"procedure"`
	Kind      string `json:"kind"`
	Facts     any    `json:"facts"`
}

type coverage struct {
	Hit   int64  `json:"hit"`
	Total int64  `json:"total"`
	Files int64  `json:"files,omitempty"`
	Unit  string `json:"unit,omitempty"`
}

type findings struct {
	Count    int64 `json:"count"`
	Scanned  int64 `json:"scanned,omitempty"`
	Complete *bool `json:"complete,omitempty"`
}

func (f object) facts(version int64, kind string) any {
	const limit = 1_000_000_000
	switch kind {
	case "coverage":
		c := coverage{Hit: f.number("hit"), Total: f.number("total")}
		if c.Total < 1 || c.Total > limit || c.Hit < 0 || c.Hit > c.Total {
			return nil
		}
		if version == 1 && len(f) == 2 {
			return c
		}
		c.Files, c.Unit = f.number("files"), f.text("unit")
		if version == 2 && len(f) == 4 && c.Files >= 1 && c.Files <= c.Total && c.Unit == "line" {
			return c
		}
	case "findings":
		result := findings{Count: f.number("count")}
		if result.Count < 0 || result.Count > limit {
			return nil
		}
		if version == 1 && len(f) == 1 {
			return result
		}
		result.Scanned = f.number("scanned")
		if version == 2 && len(f) == 3 && result.Scanned >= 1 && result.Scanned <= limit &&
			json.Unmarshal(f["complete"], &result.Complete) == nil && result.Complete != nil {
			return result
		}
	}
	return nil
}

func encode(raw []byte, ceiling int64) []byte {
	var o, f object
	if json.Unmarshal(raw, &o) != nil || len(o) != 11 || json.Unmarshal(o["facts"], &f) != nil {
		return nil
	}
	v := observation{
		Version: o.number("version"), Source: o.text("source"), ID: o.text("id"),
		Subject: o.text("subject"), Revision: o.text("revision"), Observed: o.number("observed"),
		Task: o.text("task"), Native: o.text("native"), Procedure: o.text("procedure"), Kind: o.text("kind"),
	}
	if v.Version < 1 || v.Version > ceiling || v.Observed < 1 || v.Observed > 4102444800 ||
		!token.MatchString(v.Source) || !token.MatchString(v.ID) || !token.MatchString(v.Subject) ||
		!commit.MatchString(v.Revision) || !digest.MatchString(v.Task) ||
		!digest.MatchString(v.Native) || !digest.MatchString(v.Procedure) {
		return nil
	}
	v.Facts = f.facts(v.Version, v.Kind)
	if v.Facts == nil {
		return nil
	}
	packet, err := json.Marshal(v)
	if err != nil || len(packet) > 2048 {
		return nil
	}
	return packet
}

func exchange(line []byte) objectResponse {
	var req object
	if json.Unmarshal(line, &req) != nil || len(req) != 3 {
		return nil
	}
	ceiling := req.number("max")
	if ceiling != 1 && ceiling != 2 {
		return nil
	}
	switch req.text("op") {
	case "write":
		if packet := encode(req["value"], ceiling); packet != nil {
			return objectResponse{"packet": string(packet)}
		}
	case "read":
		packet := []byte(req.text("packet"))
		// Re-encoding emits only ASCII and one copy of each field. Equality
		// also rejects duplicates, escapes, padding and alternative orders.
		if len(packet) > 0 && len(packet) <= 2048 && bytes.Equal(packet, encode(packet, ceiling)) {
			return objectResponse{"value": json.RawMessage(packet)}
		}
	}
	return nil
}

type objectResponse map[string]any

func main() {
	in := bufio.NewScanner(os.Stdin)
	out := json.NewEncoder(os.Stdout)
	for in.Scan() {
		response := exchange(in.Bytes())
		if response == nil {
			response = objectResponse{"error": "invalid"}
		}
		if err := out.Encode(response); err != nil {
			log.Fatal(err)
		}
	}
	if err := in.Err(); err != nil {
		log.Fatal(err)
	}
}
