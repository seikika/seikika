// Package connector serves pull record kinds over Seikika v1 stdio.
package connector

import (
	"bufio"
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"reflect"
	"regexp"
	"sort"
	"time"
	"unicode/utf8"
)

const maxFrame = 8 << 20

var kindName = regexp.MustCompile("^[a-z0-9-]+$")
var recordID = regexp.MustCompile("^[a-z0-9-]+:.+$")
var timestamp = regexp.MustCompile(`^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\.[0-9]+)?(Z|[+-]([01][0-9]|2[0-3]):[0-5][0-9])$`)
var commandID = regexp.MustCompile("^cmd_[A-Za-z0-9]+$")

// Data contains the JSON fields consumed by the portal mapping.
type Data map[string]any

// Deleted stands in place of a record's Data when the source says that it deleted the item. The
// portal removes the record at once, however many go. Pass this value itself and not a copy.
var Deleted = Data{}

func (d Data) deleted() bool {
	return d != nil && reflect.ValueOf(d).Pointer() == reflect.ValueOf(Deleted).Pointer()
}

// Source registers a connector's name, implementation version and record readers.
type Source struct {
	Name, Version string
	Kinds         map[string]RecordKind
}

// RecordKind reads one complete kind and optionally implements targeted refresh.
// Return a non-nil error on an incomplete read.
type RecordKind struct {
	// Scan calls emit for each record, or with Deleted, propagating any error from emit.
	Scan func(ctx context.Context, emit func(string, Data) error) error
	// Lookup returns nil data for a missing external ID and Deleted for an item that the source
	// reports as deleted. Leave nil for scan-only kinds.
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
	if version, set := os.LookupEnv("SEIKIKA_CONNECTOR_PROTOCOL"); set && version != "v1" {
		return errors.New("unsupported Seikika connector protocol")
	}
	kinds := make([]string, 0, len(src.Kinds))
	refresh := message{}
	if len(src.Kinds) == 0 {
		return errors.New("expected named record kinds")
	}
	for name, reader := range src.Kinds {
		if !kindName.MatchString(name) || reader.Scan == nil {
			return errors.New("invalid connector source")
		}
		kinds = append(kinds, name)
		if reader.Lookup != nil {
			refresh[name] = []string{"external_ids"}
		}
	}
	sort.Strings(kinds)
	capabilities := message{"resync": kinds, "refresh": refresh, "max_concurrency": 1}
	if err := write(os.Stdout, message{"type": "register", "connector": src.Name, "version": src.Version,
		"instance": fmt.Sprintf("%s-%d", src.Name, os.Getpid()), "capabilities": capabilities}); err != nil {
		return err
	}
	scanner := bufio.NewScanner(os.Stdin)
	scanner.Buffer(make([]byte, 64<<10), maxFrame+2)
	scanner.Split(splitFrame)
	for scanner.Scan() {
		line := scanner.Bytes()
		var cmd map[string]json.RawMessage
		if !utf8.Valid(line) || !json.Valid(line) {
			fmt.Fprintln(os.Stderr, "invalid JSON frame")
			continue
		}
		if json.Unmarshal(line, &cmd) != nil || field(cmd, "type") != "command" {
			continue
		}
		id := field(cmd, "command_id")
		verb := field(cmd, "command")
		legacy := verb == "resync" && (id == "report" || id == "drive_resync")
		if (!commandID.MatchString(id) && !legacy) || verb == "cancel" {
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
			result["status"] = "failed"
			if errors.Is(err, context.DeadlineExceeded) {
				result["status"] = "cancelled"
				detail = &Error{"deadline_exceeded", "command deadline elapsed"}
			} else if !errors.As(err, &detail) {
				// Its text can hold a token or a private answer, so the log gets only its type.
				fmt.Fprintf(os.Stderr, "source failed: %T. Return a connector.Error to say why\n", err)
				detail = &Error{"source", "source failed"}
			}
			result["errors"] = []*Error{detail}
		}
		if err := reply(result); err != nil {
			return err
		}
	}
	return scanner.Err()
}

func splitFrame(data []byte, eof bool) (int, []byte, error) {
	end := bytes.IndexByte(data, '\n')
	if end > maxFrame || (end < 0 && len(data) > maxFrame) {
		return 0, nil, errors.New("input frame exceeds 8 MiB")
	}
	if end >= 0 {
		return end + 1, data[:end], nil
	}
	if eof && len(data) != 0 {
		return 0, nil, errors.New("unterminated input frame")
	}
	return 0, nil, nil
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
	if field(cmd, "command") == "refresh" {
		switch field(cmd, "priority") {
		case "interactive", "verification", "freshness", "background":
		default:
			return &Error{"invalid_command", "refresh requires priority and deadline"}
		}
		if _, ok := cmd["deadline"]; !ok {
			return &Error{"invalid_command", "refresh requires priority and deadline"}
		}
	}
	if _, exists := cmd["deadline"]; exists {
		stamp := field(cmd, "deadline")
		deadline, err := time.Parse(time.RFC3339Nano, stamp)
		if err != nil || !timestamp.MatchString(stamp) || deadline.Year() == 0 {
			return &Error{"invalid_command", "invalid deadline"}
		}
		var cancel context.CancelFunc
		ctx, cancel = context.WithDeadline(ctx, deadline)
		defer cancel()
	}
	if err := ctx.Err(); err != nil {
		return err
	}
	emit := func(kind, id string, data Data) error {
		if err := ctx.Err(); err != nil {
			return err
		}
		if !recordID.MatchString(id) || data == nil {
			return &Error{"source", "invalid source record"}
		}
		if data.deleted() {
			if err := reply(message{"type": "delete", "kind": kind, "externalId": id}); err != nil {
				return err
			}
			counts["deletes"]++
			return nil
		}
		if err := reply(message{"type": "record", "kind": kind, "externalId": id, "data": data}); err != nil {
			return err
		}
		counts["records"]++
		return nil
	}
	switch field(cmd, "command") {
	case "resync":
		kinds, ok := stringsField(cmd["kinds"])
		if !ok {
			return &Error{"invalid_command", "expected kinds array of strings"}
		}
		for _, kind := range kinds {
			if _, ok := src.Kinds[kind]; !ok {
				return &Error{"unsupported", "unsupported command or kind"}
			}
		}
		seen := make(map[string]bool)
		for _, kind := range kinds {
			if seen[kind] {
				continue
			}
			seen[kind] = true
			if err := ctx.Err(); err != nil {
				return err
			}
			var emitErr error
			err := src.Kinds[kind].Scan(ctx, func(id string, data Data) error {
				if emitErr == nil {
					emitErr = emit(kind, id, data)
				}
				return emitErr
			})
			if emitErr != nil {
				return emitErr
			}
			if err != nil {
				return err
			}
			if err := ctx.Err(); err != nil {
				return err
			}
			if err := reply(message{"type": "snapshot_complete", "kind": kind}); err != nil {
				return err
			}
		}
		return nil
	case "refresh":
		kind := field(cmd, "kind")
		source, ok := src.Kinds[kind]
		if !ok || source.Lookup == nil {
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
			data, err := source.Lookup(ctx, id)
			if err != nil {
				return err
			}
			if err := ctx.Err(); err != nil {
				return err
			}
			if data == nil {
				if err := reply(message{"type": "not_found", "kind": kind, "externalId": id}); err != nil {
					return err
				}
				counts["not_found"]++
			} else if err := emit(kind, id, data); err != nil {
				return err
			}
		}
		return nil
	}
	return &Error{"unsupported", "unsupported command or kind"}
}
