// Package connector serves a single pull record kind over Seikika v1 stdio.
package connector

import (
	"bufio"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"regexp"
	"time"
	"unicode/utf8"
)

const maxFrame = 8 << 20

var kindName = regexp.MustCompile("^[a-z0-9-]+$")
var recordID = regexp.MustCompile("(?s)^[a-z0-9-]+:.+$")

// Data contains the JSON fields consumed by the portal mapping.
type Data map[string]any

// Source describes one record kind. Return a non-nil error on an incomplete read.
type Source struct {
	Name, Version, Kind string
	// Scan calls emit for each record, propagating any error from emit.
	Scan func(ctx context.Context, emit func(string, Data) error) error
	// Lookup returns nil data for a missing external ID.
	Lookup func(ctx context.Context, id string) (Data, error)
}

// Error carries a code and diagnostic safe to display to portal users.
type Error struct {
	Code    string `json:"code"`
	Message string `json:"message"`
}

func (e *Error) Error() string { return e.Message }

type message map[string]any
type writer func(message) error

func write(w io.Writer, m message) error {
	buf, err := json.Marshal(m)
	if err != nil {
		return err
	}
	if len(buf) > maxFrame {
		return &Error{"limit", "output frame exceeds 8 MiB"}
	}
	_, err = w.Write(append(buf, '\n'))
	return err
}

// Serve registers src on stdout and reads serially until stdin closes.
// Source callbacks receive the host deadline in their context. Bound upstream
// I/O even for commands without a deadline. Return any framing or transport error.
func Serve(src Source) error {
	if !kindName.MatchString(src.Kind) || src.Scan == nil || src.Lookup == nil {
		return errors.New("invalid connector source")
	}
	capabilities := message{"resync": []string{src.Kind}, "refresh": message{src.Kind: []string{"external_ids"}}, "max_concurrency": 1}
	if err := write(os.Stdout, message{"type": "register", "connector": src.Name, "version": src.Version,
		"instance": fmt.Sprintf("%s-%d", src.Name, os.Getpid()), "capabilities": capabilities}); err != nil {
		return err
	}
	// ReadSlice caps the allocation even for a peer that never sends a newline.
	reader := bufio.NewReaderSize(os.Stdin, maxFrame+1)
	for {
		line, err := reader.ReadSlice('\n')
		switch {
		case errors.Is(err, io.EOF) && len(line) == 0:
			return nil
		case errors.Is(err, io.EOF):
			return errors.New("unterminated input frame")
		case errors.Is(err, bufio.ErrBufferFull):
			return errors.New("input frame exceeds 8 MiB")
		case err != nil:
			return err
		}
		var cmd map[string]json.RawMessage
		if !utf8.Valid(line) || !json.Valid(line) {
			fmt.Fprintln(os.Stderr, "invalid JSON frame")
			continue
		}
		if json.Unmarshal(line, &cmd) != nil || field(cmd, "type") != "command" {
			continue
		}
		id := field(cmd, "command_id")
		if id == "" || field(cmd, "command") == "cancel" {
			continue
		}
		reply := func(m message) error { m["command_id"] = id; return write(os.Stdout, m) }
		if err := reply(message{"type": "ack"}); err != nil {
			return err
		}
		counts := map[string]int{"records": 0, "not_found": 0}
		result := message{"type": "complete", "status": "succeeded", "counts": counts}
		if err := handle(src, cmd, reply, counts); err != nil {
			var detail *Error
			if errors.Is(err, context.DeadlineExceeded) {
				detail = &Error{"deadline", "command deadline elapsed"}
			} else if !errors.As(err, &detail) {
				detail = &Error{"source", "source failed"}
			}
			result["status"] = "failed"
			result["errors"] = []*Error{detail}
		}
		if err := reply(result); err != nil {
			return err
		}
	}
}

func field(cmd map[string]json.RawMessage, key string) string {
	var s string
	_ = json.Unmarshal(cmd[key], &s)
	return s
}

func stringsField(raw json.RawMessage) ([]string, bool) {
	// encoding/json silently maps null array elements to empty strings in []string.
	var items []any
	if json.Unmarshal(raw, &items) != nil || items == nil {
		return nil, false
	}
	out := make([]string, len(items))
	for i, value := range items {
		s, ok := value.(string)
		if !ok {
			return nil, false
		}
		out[i] = s
	}
	return out, true
}

func handle(src Source, cmd map[string]json.RawMessage, reply writer, counts map[string]int) error {
	ctx := context.Background()
	if _, exists := cmd["deadline"]; exists {
		deadline, err := time.Parse(time.RFC3339Nano, field(cmd, "deadline"))
		if err != nil {
			return &Error{"invalid_command", "invalid deadline"}
		}
		var cancel context.CancelFunc
		ctx, cancel = context.WithDeadline(ctx, deadline)
		defer cancel()
	}
	if err := ctx.Err(); err != nil {
		return err
	}
	emit := func(id string, data Data) error {
		if err := ctx.Err(); err != nil {
			return err
		}
		if !recordID.MatchString(id) || data == nil {
			return &Error{"source", "invalid source record"}
		}
		if err := reply(message{"type": "record", "kind": src.Kind, "externalId": id, "data": data}); err != nil {
			return err
		}
		counts["records"]++
		return nil
	}
	switch field(cmd, "command") {
	case "resync":
		kinds, ok := stringsField(cmd["kinds"])
		if !ok || len(kinds) != 1 || kinds[0] != src.Kind {
			break
		}
		if err := src.Scan(ctx, emit); err != nil {
			return err
		}
		if err := ctx.Err(); err != nil {
			return err
		}
		return reply(message{"type": "snapshot_complete", "kind": src.Kind})
	case "refresh":
		if field(cmd, "kind") != src.Kind {
			break
		}
		if cmd["selector"] != nil || cmd["since"] != nil {
			return &Error{"unsupported", "unsupported refresh scope"}
		}
		ids, ok := stringsField(cmd["external_ids"])
		if !ok {
			return &Error{"invalid_command", "expected external_ids array of strings"}
		}
		seen := make(map[string]bool)
		for _, id := range ids {
			if seen[id] {
				continue
			}
			seen[id] = true
			if err := ctx.Err(); err != nil {
				return err
			}
			data, err := src.Lookup(ctx, id)
			if err != nil {
				return err
			}
			if err := ctx.Err(); err != nil {
				return err
			}
			if data == nil {
				if err := reply(message{"type": "not_found", "kind": src.Kind, "externalId": id}); err != nil {
					return err
				}
				counts["not_found"]++
			} else if err := emit(id, data); err != nil {
				return err
			}
		}
		return nil
	}
	return &Error{"unsupported", "unsupported command or kind"}
}
