// Writes the cel-spec conformance cases as one JSON object per line.
package main

import (
	"encoding/hex"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"sort"
	"strconv"
	"strings"

	expr "cel.dev/expr"
	_ "cel.dev/expr/conformance/proto2"
	_ "cel.dev/expr/conformance/proto3"
	test "cel.dev/expr/conformance/test"
	"google.golang.org/protobuf/encoding/prototext"
	"google.golang.org/protobuf/types/known/durationpb"
	"google.golang.org/protobuf/types/known/timestamppb"
)

type obj = map[string]any

// A value with its CEL type, or an error for one that only a protobuf runtime has.
func value(v *expr.Value) (any, error) {
	switch k := v.GetKind().(type) {
	case *expr.Value_NullValue:
		return obj{"null": true}, nil
	case *expr.Value_BoolValue:
		return obj{"bool": k.BoolValue}, nil
	case *expr.Value_Int64Value:
		return obj{"int": strconv.FormatInt(k.Int64Value, 10)}, nil
	case *expr.Value_Uint64Value:
		return obj{"uint": strconv.FormatUint(k.Uint64Value, 10)}, nil
	case *expr.Value_DoubleValue:
		return obj{"double": strconv.FormatFloat(k.DoubleValue, 'g', -1, 64)}, nil
	case *expr.Value_StringValue:
		return obj{"string": k.StringValue}, nil
	case *expr.Value_BytesValue:
		return obj{"bytes": hex.EncodeToString(k.BytesValue)}, nil
	case *expr.Value_TypeValue:
		return obj{"type": k.TypeValue}, nil
	case *expr.Value_ListValue:
		out := []any{}
		for _, e := range k.ListValue.Values {
			x, err := value(e)
			if err != nil {
				return nil, err
			}
			out = append(out, x)
		}
		return obj{"list": out}, nil
	case *expr.Value_MapValue:
		out := []any{}
		for _, e := range k.MapValue.Entries {
			key, err := value(e.Key)
			if err != nil {
				return nil, err
			}
			x, err := value(e.Value)
			if err != nil {
				return nil, err
			}
			out = append(out, []any{key, x})
		}
		return obj{"map": out}, nil
	case *expr.Value_ObjectValue:
		var ts timestamppb.Timestamp
		if k.ObjectValue.UnmarshalTo(&ts) == nil {
			return obj{"google.protobuf.Timestamp": fmt.Sprintf("%ds %dns", ts.Seconds, ts.Nanos)}, nil
		}
		var d durationpb.Duration
		if k.ObjectValue.UnmarshalTo(&d) == nil {
			return obj{"google.protobuf.Duration": fmt.Sprintf("%ds %dns", d.Seconds, d.Nanos)}, nil
		}
		return nil, fmt.Errorf("message %s", k.ObjectValue.TypeUrl)
	}
	return nil, fmt.Errorf("%T", v.GetKind())
}

func main() {
	files, err := filepath.Glob(filepath.Join(os.Args[1], "*.textproto"))
	if err != nil || len(files) == 0 {
		panic("no cases")
	}
	sort.Strings(files)
	enc := json.NewEncoder(os.Stdout)
	enc.SetEscapeHTML(false)
	for _, f := range files {
		raw, err := os.ReadFile(f)
		if err != nil {
			panic(err)
		}
		var tf test.SimpleTestFile
		if err := prototext.Unmarshal(raw, &tf); err != nil {
			panic(fmt.Errorf("%s: %w", f, err))
		}
		name := strings.TrimSuffix(filepath.Base(f), ".textproto")
		for _, s := range tf.Section {
			for _, t := range s.Test {
				o := obj{"id": name + "/" + s.Name + "/" + t.Name, "expr": t.Expr}
				if t.Container != "" {
					o["container"] = t.Container
				}
				if t.CheckOnly {
					o["checkOnly"] = true
				}
				vars := obj{}
				for k, v := range t.Bindings {
					x, err := value(v.GetValue())
					if err != nil {
						o["needs"] = "protobuf"
						continue
					}
					vars[k] = x
				}
				if len(vars) > 0 {
					o["vars"] = vars
				}
				var want *expr.Value
				switch m := t.ResultMatcher.(type) {
				case *test.SimpleTest_Value:
					want = m.Value
				case *test.SimpleTest_TypedResult:
					want = m.TypedResult.Result
					o["typed"] = true
				case *test.SimpleTest_EvalError, *test.SimpleTest_AnyEvalErrors:
					o["error"] = true
				case nil:
					want = &expr.Value{Kind: &expr.Value_BoolValue{BoolValue: true}}
				default:
					panic(fmt.Sprintf("%T", m))
				}
				if want != nil {
					x, err := value(want)
					if err != nil {
						o["needs"] = "protobuf"
					} else {
						o["want"] = x
					}
				}
				if err := enc.Encode(o); err != nil {
					panic(err)
				}
			}
		}
	}
}
