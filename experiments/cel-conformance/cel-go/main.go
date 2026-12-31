// Runs expressions on JSON data with cel-go and compares its answers with those recorded from Seikika.
package main

import (
	"bufio"
	"encoding/json"
	"fmt"
	"os"
	"reflect"
	"sort"
	"strconv"
	"strings"

	"cel.dev/cel-go/cel"
	"cel.dev/cel-go/common/types"
	"cel.dev/cel-go/common/types/ref"
	"cel.dev/cel-go/common/types/traits"
	"cel.dev/cel-go/ext"
)

func in(v any) any {
	switch x := v.(type) {
	case json.Number:
		if i, err := strconv.ParseInt(x.String(), 10, 64); err == nil {
			return i
		}
		if u, err := strconv.ParseUint(x.String(), 10, 64); err == nil {
			return u
		}
		f, _ := x.Float64()
		return f
	case []any:
		out := make([]any, len(x))
		for i := range x {
			out[i] = in(x[i])
		}
		return out
	case map[string]any:
		out := map[string]any{}
		for k := range x {
			out[k] = in(x[k])
		}
		return out
	}
	return v
}

func out(v ref.Val) any {
	switch x := v.(type) {
	case types.Null:
		return nil
	case types.Bool:
		return bool(x)
	case types.Int:
		return int64(x)
	case types.Uint:
		return uint64(x)
	case types.Double:
		return float64(x)
	case types.String:
		return string(x)
	case traits.Mapper:
		m := map[string]any{}
		for it := x.Iterator(); it.HasNext() == types.True; {
			k := it.Next()
			m[fmt.Sprint(k.Value())] = out(x.Get(k))
		}
		return m
	case traits.Lister:
		l := []any{}
		for it := x.Iterator(); it.HasNext() == types.True; {
			l = append(l, out(it.Next()))
		}
		return l
	}
	return "NOJSON"
}

type row struct {
	Expr string
	Vars map[string]any
	Ok   any
	Err  *string
}

func main() {
	sc := bufio.NewScanner(os.Stdin)
	sc.Buffer(nil, 1<<28)
	n := map[string]int{}
	progs := map[string]cel.Program{}
	for sc.Scan() {
		d := json.NewDecoder(strings.NewReader(sc.Text()))
		d.UseNumber()
		var r row
		if d.Decode(&r) != nil {
			n["unreadable"]++
			continue
		}
		names := []string{}
		for k := range r.Vars {
			names = append(names, k)
		}
		sort.Strings(names)
		key := strings.Join(names, ",") + "|" + r.Expr
		p, ok := progs[key]
		if !ok {
			opts := []cel.EnvOption{ext.Strings()}
			for _, k := range names {
				opts = append(opts, cel.Variable(k, cel.DynType))
			}
			env, err := cel.NewEnv(opts...)
			if err != nil {
				panic(err)
			}
			ast, iss := env.Compile(r.Expr)
			if iss.Err() != nil && !strings.Contains(iss.Err().Error(), "undeclared") {
				n["refused by the type checker, run without it"]++
				ast, iss = env.Parse(r.Expr)
			}
			if iss.Err() != nil {
				msg := strings.Split(iss.Err().Error(), "\n")[0]
				if !strings.Contains(msg, "undeclared") {
					fmt.Println("COMPILE", r.Expr, "=>", msg)
				}
			} else if p, err = env.Program(ast); err != nil {
				fmt.Println("PROGRAM", r.Expr, err)
			}
			progs[key] = p
		}
		if p == nil {
			n["not compiled"]++
			continue
		}
		v, _, err := p.Eval(in(r.Vars))
		switch {
		case (err != nil) != (r.Err != nil):
			n["ERROR STATUS DIFFERS"]++
			fmt.Printf("STATUS %s\n   go err=%v rust=%v\n", r.Expr, err, r.Err)
		case err != nil:
			n["both fail"]++
		case reflect.DeepEqual(fmt.Sprintf("%#v", norm(out(v))), fmt.Sprintf("%#v", norm(in(r.Ok)))):
			n["same"]++
		default:
			n["ANSWER DIFFERS"]++
			a, _ := json.Marshal(out(v))
			b, _ := json.Marshal(r.Ok)
			fmt.Printf("ANSWER %s\n   go=%.300s\n   rs=%.300s\n", r.Expr, a, b)
		}
	}
	for k, v := range n {
		fmt.Fprintln(os.Stderr, v, k)
	}
}

func norm(v any) any { b, _ := json.Marshal(v); var x any; json.Unmarshal(b, &x); return x }
