// Draft 0 interoperability probe. The controller supplies a valid plan and
// policy. Only the signed packet bytes cross the evidence trust boundary.
package main

import (
	"bufio"
	"bytes"
	"crypto/ed25519"
	"crypto/sha256"
	"crypto/x509"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"regexp"
	"slices"
)

const (
	maxBody = 1 << 20
	maxInt  = 1<<53 - 1
)

var label = regexp.MustCompile(`^[a-zA-Z0-9:_.-]{1,160}$`)

type plan struct {
	Minor int
	Scope []string
	Mode  string
	Parts []struct {
		Producer, Measurement string
		IDs                   []string
	}
}

type policy struct {
	Minor       int
	Now, MaxAge int64
	Trust       []struct {
		Scope, Modes  []string
		Producer, Key string
	}
}

type row struct {
	ID    string `json:"id"`
	At    int64  `json:"at"`
	Value *int   `json:"value"`
}

type shard struct {
	Index      int               `json:"index"`
	Captured   int64             `json:"captured"`
	Rows       []row             `json:"rows"`
	Extensions map[string]string `json:"extensions"`
}

type packet struct {
	Body, Signature string
}

// Decode the exact field names once each. encoding/json otherwise ignores
// extra fields, folds case and keeps the last occurrence of duplicate keys.
func exactFields(data []byte, fields map[string]any) error {
	bad := errors.New("invalid fields")
	d := json.NewDecoder(bytes.NewReader(data))
	if token, err := d.Token(); err != nil || token != json.Delim('{') {
		return bad
	}
	for d.More() {
		name, err := d.Token()
		key, ok := name.(string)
		if err != nil || !ok || fields[key] == nil || d.Decode(fields[key]) != nil {
			return bad
		}
		delete(fields, key)
	}
	if len(fields) != 0 {
		return bad
	}
	return nil
}

func (p *packet) UnmarshalJSON(data []byte) error {
	return exactFields(data, map[string]any{"body": &p.Body, "signature": &p.Signature})
}

type request struct {
	Op   string
	Plan json.RawMessage
	shard
	PrivateKey string
	Policy     policy
	Packets    []packet
}

type response struct {
	OK        bool     `json:"ok"`
	Body      string   `json:"body,omitempty"`
	Signature string   `json:"signature,omitempty"`
	Bodies    []string `json:"bodies,omitempty"`
}

// Preserve all controller fields, including those the reader never consults.
// encoding/json sorts map keys recursively and preserves array order.
func intent(raw json.RawMessage) string {
	var fields map[string]any
	d := json.NewDecoder(bytes.NewReader(raw))
	d.UseNumber()
	if err := d.Decode(&fields); err != nil {
		return ""
	}
	data, err := json.Marshal(fields)
	if err != nil {
		return ""
	}
	return fmt.Sprintf("%x", sha256.Sum256(append([]byte("seikika-trial\n"), data...)))
}

// Rebuild every fixed field from the plan. A byte comparison against this
// encoding also rejects duplicate or unknown fields and noncanonical numbers.
func (s shard) canonical(p plan, digest string) []byte {
	body := struct {
		Version    [2]int            `json:"version"`
		Requires   [0]string         `json:"requires"`
		Intent     string            `json:"intent"`
		Index      int               `json:"index"`
		Status     string            `json:"status"`
		Captured   int64             `json:"captured"`
		Rows       []row             `json:"rows"`
		Extensions map[string]string `json:"extensions"`
	}{[2]int{0, p.Minor}, [0]string{}, digest, s.Index, "complete", s.Captured, s.Rows, s.Extensions}
	data, err := json.Marshal(body)
	if err != nil || len(data) > maxBody {
		return nil
	}
	return data
}

func (s shard) valid(p plan, earliest, now int64) bool {
	if s.Index < 0 || s.Index >= len(p.Parts) || s.Rows == nil || s.Extensions == nil ||
		s.Captured < earliest || s.Captured > now {
		return false
	}
	for k, v := range s.Extensions {
		if !label.MatchString(k) || !label.MatchString(v) {
			return false
		}
	}
	missing := make(map[string]bool)
	for _, id := range p.Parts[s.Index].IDs {
		missing[id] = true
	}
	for _, r := range s.Rows {
		if !missing[r.ID] || r.At < earliest || r.At > s.Captured {
			return false
		}
		if (r.Value == nil) != (p.Mode == "delete") || r.Value != nil && (*r.Value < 0 || *r.Value > 100) {
			return false
		}
		delete(missing, r.ID)
	}
	return len(missing) == 0
}

func produce(q request, p plan, digest string) response {
	if !q.valid(p, 0, maxInt) {
		return response{}
	}
	der, err := base64.StdEncoding.DecodeString(q.PrivateKey)
	if err != nil {
		return response{}
	}
	key, err := x509.ParsePKCS8PrivateKey(der)
	priv, ok := key.(ed25519.PrivateKey)
	body := q.canonical(p, digest)
	if err != nil || !ok || body == nil {
		return response{}
	}
	sig := ed25519.Sign(priv, body)
	return response{OK: true, Body: string(body), Signature: base64.StdEncoding.EncodeToString(sig)}
}

func (pol policy) verifies(p plan, index int, body []byte, signature string) bool {
	sig, err := base64.StdEncoding.DecodeString(signature)
	if err != nil || len(sig) != ed25519.SignatureSize || base64.StdEncoding.EncodeToString(sig) != signature {
		return false
	}
	for _, grant := range pol.Trust {
		if grant.Producer != p.Parts[index].Producer || !slices.Equal(grant.Scope, p.Scope) ||
			!slices.Contains(grant.Modes, p.Mode) {
			continue
		}
		der, err := base64.StdEncoding.DecodeString(grant.Key)
		if err != nil {
			continue
		}
		key, err := x509.ParsePKIXPublicKey(der)
		pub, ok := key.(ed25519.PublicKey)
		if err == nil && ok && ed25519.Verify(pub, body, sig) {
			return true
		}
	}
	return false
}

func read(q request, p plan, digest string) response {
	pol := q.Policy
	if pol.Minor < p.Minor || len(q.Packets) != len(p.Parts) {
		return response{}
	}
	bodies := make([]string, len(p.Parts))
	captures := make(map[[2]string]int64)
	for _, pkt := range q.Packets {
		var s shard
		if len(pkt.Body) > maxBody {
			return response{}
		}
		body := []byte(pkt.Body)
		if json.Unmarshal(body, &s) != nil || !s.valid(p, max(0, pol.Now-pol.MaxAge), min(maxInt, pol.Now)) ||
			bodies[s.Index] != "" || !bytes.Equal(body, s.canonical(p, digest)) ||
			!pol.verifies(p, s.Index, body, pkt.Signature) {
			return response{}
		}
		part := p.Parts[s.Index]
		pair := [2]string{part.Producer, part.Measurement}
		if t, seen := captures[pair]; seen && t != s.Captured {
			return response{}
		}
		captures[pair] = s.Captured
		bodies[s.Index] = pkt.Body
	}
	return response{OK: true, Bodies: bodies}
}

func handle(line []byte) response {
	var q request
	var p plan
	var header struct{ Op string }
	if json.Unmarshal(line, &header) != nil {
		return response{}
	}
	fields := map[string]any{"op": &q.Op, "plan": &q.Plan}
	if header.Op == "read" {
		fields["policy"], fields["packets"] = &q.Policy, &q.Packets
	} else {
		fields["index"], fields["captured"], fields["rows"] = &q.Index, &q.Captured, &q.Rows
		fields["extensions"], fields["privateKey"] = &q.Extensions, &q.PrivateKey
	}
	if exactFields(line, fields) != nil || json.Unmarshal(q.Plan, &p) != nil ||
		p.Minor < 0 || p.Minor > 2 || len(p.Parts) == 0 || len(p.Parts) > 32 {
		return response{}
	}
	digest := intent(q.Plan)
	if digest == "" {
		return response{}
	}
	switch q.Op {
	case "produce":
		return produce(q, p, digest)
	case "read":
		return read(q, p, digest)
	}
	return response{}
}

func main() {
	in := bufio.NewReader(os.Stdin)
	out := json.NewEncoder(os.Stdout)
	for {
		line, err := in.ReadBytes('\n')
		if err != nil && err != io.EOF {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(1)
		}
		if len(line) > 0 {
			if err := out.Encode(handle(line)); err != nil {
				fmt.Fprintln(os.Stderr, err)
				os.Exit(1)
			}
		}
		if err == io.EOF {
			return
		}
	}
}
