// Command grafana-dashboards reads one configured dashboard through Grafana's HTTP API.
package main

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"log"
	"net/http"
	"net/url"
	"os"
	"regexp"
	"time"

	connector "github.com/seikika/seikika/extensions/connectors/go"
)

func run() error {
	var cfg struct{ URL, UID string }
	if err := json.Unmarshal([]byte(os.Getenv("SEIKIKA_CONNECTOR_CONFIG")), &cfg); err != nil {
		return errors.New("invalid SEIKIKA_CONNECTOR_CONFIG")
	}
	base, err := url.Parse(cfg.URL)
	if err != nil || (base.Scheme != "http" && base.Scheme != "https") || base.Hostname() == "" ||
		base.User != nil || base.RawQuery != "" || base.Fragment != "" || !regexp.MustCompile("^[A-Za-z0-9_-]{1,40}$").MatchString(cfg.UID) {
		return errors.New("expected a Grafana base URL and dashboard UID")
	}
	id := "grafana:" + cfg.UID
	endpoint := base.JoinPath("api", "dashboards", "uid", cfg.UID).String()
	client := &http.Client{Timeout: 5 * time.Second, CheckRedirect: func(*http.Request, []*http.Request) error { return http.ErrUseLastResponse }}
	lookup := func(ctx context.Context, requested string) (connector.Data, error) {
		if requested != id {
			return nil, nil
		}
		req, err := http.NewRequestWithContext(ctx, http.MethodGet, endpoint, nil)
		if err != nil {
			return nil, err
		}
		res, err := client.Do(req)
		if err != nil {
			return nil, err
		}
		defer res.Body.Close()
		if res.StatusCode == http.StatusNotFound {
			return nil, nil
		}
		if res.StatusCode != http.StatusOK {
			return nil, &connector.Error{Code: "upstream", Message: fmt.Sprintf("Grafana returned HTTP %d", res.StatusCode)}
		}
		var body struct {
			Dashboard struct {
				UID   string
				Title *string
			}
		}
		if err := json.NewDecoder(res.Body).Decode(&body); err != nil {
			return nil, err
		}
		if body.Dashboard.UID != cfg.UID || body.Dashboard.Title == nil {
			return nil, &connector.Error{Code: "upstream", Message: "invalid Grafana dashboard"}
		}
		return connector.Data{"uid": cfg.UID, "title": *body.Dashboard.Title}, nil
	}
	scan := func(ctx context.Context, emit func(string, connector.Data) error) error {
		data, err := lookup(ctx, id)
		if err != nil || data == nil {
			return err
		}
		return emit(id, data)
	}
	return connector.Serve(connector.Source{
		Name: "grafana-dashboards", Version: "0.1.0",
		Kinds: map[string]connector.RecordKind{"dashboard": {Scan: scan, Lookup: lookup}},
	})
}
func main() {
	if err := run(); err != nil {
		log.Fatal(err)
	}
}
