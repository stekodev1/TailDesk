package main

import (
	"log"
	"net/http"
	"os"
	"strings"
	"time"

	"github.com/stekodev1/TailDesk/signal/internal/server"
	"github.com/stekodev1/TailDesk/signal/internal/store"
)

func envOr(key, fallback string) string {
	if v := strings.TrimSpace(os.Getenv(key)); v != "" {
		return v
	}
	return fallback
}

func main() {
	addr := envOr("SIGNAL_ADDR", ":8080")
	dataPath := envOr("DATA_PATH", "/data/devices.json")
	turnSecret := envOr("TURN_SECRET", "dev-turn-secret")
	metricsToken := os.Getenv("METRICS_TOKEN")
	turnURLsRaw := envOr("TURN_URLS", "stun:localhost:3478,turn:localhost:3478")

	var turnURLs []string
	for _, u := range strings.Split(turnURLsRaw, ",") {
		if t := strings.TrimSpace(u); t != "" {
			turnURLs = append(turnURLs, t)
		}
	}

	st, err := store.Open(dataPath)
	if err != nil {
		log.Fatalf("failed to open device store: %v", err)
	}

	srv := server.New(server.Config{
		Store:        st,
		TurnURLs:     turnURLs,
		TurnSecret:   turnSecret,
		MetricsToken: metricsToken,
	})

	httpSrv := &http.Server{
		Addr:              addr,
		Handler:           srv.Handler(),
		ReadHeaderTimeout: 10 * time.Second,
	}

	log.Printf("taildesk-signal listening on %s (registered devices: %d)", addr, st.Count())
	if err := httpSrv.ListenAndServe(); err != nil {
		log.Fatalf("server error: %v", err)
	}
}
