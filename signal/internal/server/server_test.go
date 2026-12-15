package server_test

import (
	"crypto/ed25519"
	"crypto/rand"
	"encoding/base64"
	"encoding/json"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"github.com/gorilla/websocket"
	"github.com/stekodev1/TailDesk/signal/internal/proto"
	"github.com/stekodev1/TailDesk/signal/internal/server"
	"github.com/stekodev1/TailDesk/signal/internal/store"
	"github.com/stekodev1/TailDesk/signal/internal/turn"
)

func connectAndRegister(t *testing.T, wsURL, name, platform string) (*websocket.Conn, string) {
	t.Helper()
	pub, priv, err := ed25519.GenerateKey(rand.Reader)
	if err != nil {
		t.Fatal(err)
	}
	ws, _, err := websocket.DefaultDialer.Dial(wsURL, nil)
	if err != nil {
		t.Fatalf("dial failed: %v", err)
	}

	helloBytes, _ := proto.MarshalEnvelope("hello", proto.HelloMsg{
		PubKey:   base64.StdEncoding.EncodeToString(pub),
		Version:  "1.0.0",
		Platform: platform,
		Name:     name,
	})
	if err := ws.WriteMessage(websocket.TextMessage, helloBytes); err != nil {
		t.Fatal(err)
	}

	_, raw, err := ws.ReadMessage()
	if err != nil {
		t.Fatal(err)
	}
	var env proto.Envelope
	_ = json.Unmarshal(raw, &env)
	if env.Type != "challenge" {
		t.Fatalf("expected challenge, got %s", env.Type)
	}
	var chal proto.ChallengeMsg
	_ = json.Unmarshal(env.Payload, &chal)

	sig := ed25519.Sign(priv, []byte(chal.Nonce))
	regBytes, _ := proto.MarshalEnvelope("register", proto.RegisterMsg{
		Sig: base64.StdEncoding.EncodeToString(sig),
	})
	if err := ws.WriteMessage(websocket.TextMessage, regBytes); err != nil {
		t.Fatal(err)
	}

	_, raw, err = ws.ReadMessage()
	if err != nil {
		t.Fatal(err)
	}
	_ = json.Unmarshal(raw, &env)
	if env.Type != "registered" {
		t.Fatalf("expected registered, got %s", env.Type)
	}
	var regResp proto.RegisteredMsg
	_ = json.Unmarshal(env.Payload, &regResp)
	if len(regResp.ID) != 9 {
		t.Fatalf("expected 9-digit id, got %q", regResp.ID)
	}
	if regResp.Turn.Credential == "" || regResp.Turn.TTL != turn.DefaultTTLSeconds {
		t.Fatalf("invalid turn credentials: %+v", regResp.Turn)
	}
	return ws, regResp.ID
}

func TestTwoClientsRegisterPresenceAndRelay(t *testing.T) {
	st, err := store.Open(t.TempDir() + "/devices.json")
	if err != nil {
		t.Fatal(err)
	}
	srv := server.New(server.Config{
		Store:      st,
		TurnURLs:   []string{"stun:localhost:3478", "turn:localhost:3478"},
		TurnSecret: "test-secret-key",
	})
	ts := httptest.NewServer(srv.Handler())
	defer ts.Close()

	wsURL := "ws" + strings.TrimPrefix(ts.URL, "http") + "/ws"
	wsA, idA := connectAndRegister(t, wsURL, "Workstation-Win", "windows")
	defer wsA.Close()
	wsB, idB := connectAndRegister(t, wsURL, "MacBook-Pro", "macos")
	defer wsB.Close()

	// 1. Presence query
	pq, _ := proto.MarshalEnvelope("presence_query", proto.PresenceQueryMsg{IDs: []string{idB, "999999999"}})
	_ = wsA.WriteMessage(websocket.TextMessage, pq)
	_, raw, err := wsA.ReadMessage()
	if err != nil {
		t.Fatal(err)
	}
	var env proto.Envelope
	_ = json.Unmarshal(raw, &env)
	var pres proto.PresenceMsg
	_ = json.Unmarshal(env.Payload, &pres)
	if !pres.Online[idB] || pres.Online["999999999"] {
		t.Fatalf("unexpected presence map: %+v", pres.Online)
	}

	// 2. Connect A -> B
	connBytes, _ := proto.MarshalEnvelope("connect", proto.ConnectMsg{
		TargetID:  idB,
		SessionID: "sess-1",
		Mode:      "control",
	})
	_ = wsA.WriteMessage(websocket.TextMessage, connBytes)

	_, raw, err = wsB.ReadMessage()
	if err != nil {
		t.Fatal(err)
	}
	_ = json.Unmarshal(raw, &env)
	if env.Type != "incoming" {
		t.Fatalf("expected incoming on B, got %s", env.Type)
	}
	var inc proto.ConnectMsg
	_ = json.Unmarshal(env.Payload, &inc)
	if inc.Requester.ID != idA {
		t.Fatalf("expected requester %s, got %s", idA, inc.Requester.ID)
	}

	// 3. Opaque relay A -> B
	relayBytes, _ := proto.MarshalEnvelope("relay", proto.RelayMsg{
		SessionID: "sess-1",
		Payload:   json.RawMessage(`{"sdp":"v=0..."}`),
	})
	_ = wsA.WriteMessage(websocket.TextMessage, relayBytes)
	_, raw, err = wsB.ReadMessage()
	if err != nil {
		t.Fatal(err)
	}
	_ = json.Unmarshal(raw, &env)
	if env.Type != "relay" {
		t.Fatalf("expected relay on B, got %s", env.Type)
	}
}

func TestTurnCredentialGeneration(t *testing.T) {
	now := time.Unix(1700000000, 0)
	creds := turn.GenerateCredentials([]string{"turn:example.com:3478"}, "my-secret", "482913557", now, 3600)
	if creds.Username != "1700003600:482913557" {
		t.Fatalf("unexpected username: %s", creds.Username)
	}
	if creds.Credential == "" {
		t.Fatal("empty credential")
	}
}
