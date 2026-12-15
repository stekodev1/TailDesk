package server

import (
	"encoding/json"
	"fmt"
	"net"
	"net/http"
	"strings"
	"sync"
	"sync/atomic"
	"time"

	"github.com/gorilla/websocket"
	"github.com/stekodev1/TailDesk/signal/internal/auth"
	"github.com/stekodev1/TailDesk/signal/internal/proto"
	"github.com/stekodev1/TailDesk/signal/internal/ratelimit"
	"github.com/stekodev1/TailDesk/signal/internal/store"
	"github.com/stekodev1/TailDesk/signal/internal/turn"
)

type Config struct {
	Store        *store.Store
	TurnURLs     []string
	TurnSecret   string
	MetricsToken string
}

type clientConn struct {
	id       string
	pubKey   string
	name     string
	platform string
	ip       string
	ws       *websocket.Conn
	sendMu   sync.Mutex
	lastSeen time.Time
}

func (c *clientConn) writeRaw(b []byte) error {
	c.sendMu.Lock()
	defer c.sendMu.Unlock()
	_ = c.ws.SetWriteDeadline(time.Now().Add(10 * time.Second))
	return c.ws.WriteMessage(websocket.TextMessage, b)
}

func (c *clientConn) send(msgType string, payload any) error {
	b, err := proto.MarshalEnvelope(msgType, payload)
	if err != nil {
		return err
	}
	return c.writeRaw(b)
}

type sessionPair struct {
	callerID string
	targetID string
}

type Server struct {
	cfg      Config
	limiter  *ratelimit.Limiter
	upgrader websocket.Upgrader

	mu       sync.RWMutex
	clients  map[string]*clientConn
	sessions map[string]sessionPair

	totalConns    atomic.Uint64
	totalSessions atomic.Uint64
}

func New(cfg Config) *Server {
	return &Server{
		cfg:     cfg,
		limiter: ratelimit.New(),
		upgrader: websocket.Upgrader{
			CheckOrigin: func(_ *http.Request) bool { return true },
		},
		clients:  make(map[string]*clientConn),
		sessions: make(map[string]sessionPair),
	}
}

func (s *Server) Handler() http.Handler {
	mux := http.NewServeMux()
	mux.HandleFunc("/health", s.handleHealth)
	mux.HandleFunc("/metrics", s.handleMetrics)
	mux.HandleFunc("/ws", s.handleWS)
	return mux
}

func (s *Server) handleHealth(w http.ResponseWriter, _ *http.Request) {
	w.Header().Set("Content-Type", "application/json")
	_, _ = w.Write([]byte(`{"status":"ok","service":"taildesk-signal","v":1}`))
}

func (s *Server) handleMetrics(w http.ResponseWriter, r *http.Request) {
	if s.cfg.MetricsToken != "" {
		authHdr := strings.TrimPrefix(r.Header.Get("Authorization"), "Bearer ")
		if authHdr != s.cfg.MetricsToken {
			http.Error(w, "unauthorized", http.StatusUnauthorized)
			return
		}
	}
	s.mu.RLock()
	online := len(s.clients)
	activeSessions := len(s.sessions)
	s.mu.RUnlock()

	w.Header().Set("Content-Type", "text/plain; version=0.0.4")
	fmt.Fprintf(w, "taildesk_signal_registered_devices %d\n", s.cfg.Store.Count())
	fmt.Fprintf(w, "taildesk_signal_online_devices %d\n", online)
	fmt.Fprintf(w, "taildesk_signal_active_sessions %d\n", activeSessions)
	fmt.Fprintf(w, "taildesk_signal_total_connections %d\n", s.totalConns.Load())
	fmt.Fprintf(w, "taildesk_signal_total_sessions %d\n", s.totalSessions.Load())
}

func clientIP(r *http.Request) string {
	if xff := r.Header.Get("X-Forwarded-For"); xff != "" {
		parts := strings.Split(xff, ",")
		return strings.TrimSpace(parts[0])
	}
	host, _, err := net.SplitHostPort(r.RemoteAddr)
	if err != nil {
		return r.RemoteAddr
	}
	return host
}

func (s *Server) handleWS(w http.ResponseWriter, r *http.Request) {
	ws, err := s.upgrader.Upgrade(w, r, nil)
	if err != nil {
		return
	}
	defer ws.Close()
	s.totalConns.Add(1)

	ip := clientIP(r)
	ws.SetReadLimit(256 * 1024)

	// 1. Expect hello
	_ = ws.SetReadDeadline(time.Now().Add(10 * time.Second))
	_, raw, err := ws.ReadMessage()
	if err != nil {
		return
	}
	var env proto.Envelope
	if err := json.Unmarshal(raw, &env); err != nil || env.V != proto.ProtocolVersion {
		b, _ := proto.MarshalEnvelope("error", proto.ErrorMsg{
			Code:    proto.ErrVersionUnsupported,
			Message: "protocol version 1 required",
		})
		_ = ws.WriteMessage(websocket.TextMessage, b)
		return
	}
	if env.Type != "hello" {
		return
	}
	var hello proto.HelloMsg
	if err := json.Unmarshal(env.Payload, &hello); err != nil || hello.PubKey == "" {
		return
	}

	// 2. Send challenge nonce
	nonce, err := auth.GenerateNonce()
	if err != nil {
		return
	}
	chalBytes, _ := proto.MarshalEnvelope("challenge", proto.ChallengeMsg{Nonce: nonce})
	if err := ws.WriteMessage(websocket.TextMessage, chalBytes); err != nil {
		return
	}

	// 3. Expect signed register
	_ = ws.SetReadDeadline(time.Now().Add(10 * time.Second))
	_, raw, err = ws.ReadMessage()
	if err != nil {
		return
	}
	if err := json.Unmarshal(raw, &env); err != nil || env.Type != "register" {
		return
	}
	var reg proto.RegisterMsg
	if err := json.Unmarshal(env.Payload, &reg); err != nil {
		return
	}
	if err := auth.VerifyChallenge(hello.PubKey, nonce, reg.Sig); err != nil {
		b, _ := proto.MarshalEnvelope("error", proto.ErrorMsg{
			Code:    proto.ErrBadSignature,
			Message: "invalid Ed25519 challenge signature",
		})
		_ = ws.WriteMessage(websocket.TextMessage, b)
		return
	}

	now := time.Now()
	rec, err := s.cfg.Store.RegisterOrUpdate(hello.PubKey, hello.Name, hello.Platform, hello.Version, now)
	if err != nil {
		b, _ := proto.MarshalEnvelope("error", proto.ErrorMsg{
			Code:    proto.ErrInternal,
			Message: "registration failed",
		})
		_ = ws.WriteMessage(websocket.TextMessage, b)
		return
	}

	cc := &clientConn{
		id:       rec.ID,
		pubKey:   rec.PubKey,
		name:     rec.Name,
		platform: rec.Platform,
		ip:       ip,
		ws:       ws,
		lastSeen: now,
	}

	s.mu.Lock()
	s.clients[cc.id] = cc
	s.mu.Unlock()
	defer s.removeClient(cc)

	turnCreds := turn.GenerateCredentials(s.cfg.TurnURLs, s.cfg.TurnSecret, cc.id, now, turn.DefaultTTLSeconds)
	if err := cc.send("registered", proto.RegisteredMsg{
		ID:         cc.id,
		Turn:       turnCreds,
		ServerTime: now.Unix(),
	}); err != nil {
		return
	}

	// 4. Main signaling loop (60s idle offline timeout, heartbeat every 20s)
	var connRate ratelimit.ConnRate
	for {
		_ = ws.SetReadDeadline(time.Now().Add(65 * time.Second))
		_, msgBytes, err := ws.ReadMessage()
		if err != nil {
			return
		}
		now := time.Now()
		if !connRate.Allow(now) {
			_ = cc.send("error", proto.ErrorMsg{
				Code:       proto.ErrRateLimited,
				Message:    "too many messages per second",
				RetryAfter: 1,
			})
			continue
		}
		var m proto.Envelope
		if err := json.Unmarshal(msgBytes, &m); err != nil {
			continue
		}
		cc.lastSeen = now
		switch m.Type {
		case "ping":
			_ = cc.send("pong", nil)
		case "presence_query":
			s.handlePresenceQuery(cc, m.Payload)
		case "connect":
			s.handleConnect(cc, m.Payload, now)
		case "relay":
			s.handleRelay(cc, m.Payload)
		case "session_end":
			s.handleSessionEnd(cc, m.Payload)
		case "auth_failed":
			var af proto.AuthFailedMsg
			if json.Unmarshal(m.Payload, &af) == nil && af.SourceID != "" {
				s.limiter.RecordAuthFailure(af.SourceID, cc.id, now)
			}
		}
	}
}

func (s *Server) removeClient(cc *clientConn) {
	s.mu.Lock()
	defer s.mu.Unlock()
	if cur, ok := s.clients[cc.id]; ok && cur == cc {
		delete(s.clients, cc.id)
	}
	for sid, pair := range s.sessions {
		if pair.callerID == cc.id || pair.targetID == cc.id {
			delete(s.sessions, sid)
		}
	}
}

func (s *Server) handlePresenceQuery(cc *clientConn, raw json.RawMessage) {
	var q proto.PresenceQueryMsg
	if err := json.Unmarshal(raw, &q); err != nil {
		return
	}
	if len(q.IDs) > 100 {
		q.IDs = q.IDs[:100]
	}
	res := make(map[string]bool, len(q.IDs))
	s.mu.RLock()
	for _, id := range q.IDs {
		_, online := s.clients[id]
		res[id] = online
	}
	s.mu.RUnlock()
	_ = cc.send("presence", proto.PresenceMsg{Online: res})
}

func (s *Server) handleConnect(cc *clientConn, raw json.RawMessage, now time.Time) {
	var req proto.ConnectMsg
	if err := json.Unmarshal(raw, &req); err != nil || req.TargetID == "" || req.SessionID == "" {
		return
	}
	if ok, retry := s.limiter.AllowConnect(cc.ip, now); !ok {
		_ = cc.send("error", proto.ErrorMsg{
			Code:       proto.ErrRateLimited,
			Message:    "too many connection attempts",
			RetryAfter: retry,
		})
		return
	}
	if blocked, retry := s.limiter.CheckAuthBlocked(cc.id, req.TargetID, now); blocked {
		_ = cc.send("error", proto.ErrorMsg{
			Code:       proto.ErrRateLimited,
			Message:    "temporarily blocked after failed password attempts",
			RetryAfter: retry,
		})
		return
	}

	s.mu.RLock()
	target, online := s.clients[req.TargetID]
	s.mu.RUnlock()

	if !online {
		code := proto.ErrTargetOffline
		msg := "target device is offline"
		if !s.cfg.Store.Exists(req.TargetID) {
			code = proto.ErrTargetNotFound
			msg = "target ID does not exist"
		}
		_ = cc.send("error", proto.ErrorMsg{Code: code, Message: msg})
		return
	}

	req.Requester = proto.RequesterInfo{
		ID:       cc.id,
		Name:     cc.name,
		Platform: cc.platform,
		PubKey:   cc.pubKey,
	}

	s.mu.Lock()
	s.sessions[req.SessionID] = sessionPair{callerID: cc.id, targetID: target.id}
	s.mu.Unlock()
	s.totalSessions.Add(1)

	_ = target.send("incoming", req)
}

func (s *Server) handleRelay(cc *clientConn, raw json.RawMessage) {
	var msg proto.RelayMsg
	if err := json.Unmarshal(raw, &msg); err != nil || msg.SessionID == "" {
		return
	}
	s.mu.RLock()
	pair, ok := s.sessions[msg.SessionID]
	if !ok {
		s.mu.RUnlock()
		return
	}
	var peerID string
	if pair.callerID == cc.id {
		peerID = pair.targetID
	} else if pair.targetID == cc.id {
		peerID = pair.callerID
	} else {
		s.mu.RUnlock()
		return
	}
	peer := s.clients[peerID]
	s.mu.RUnlock()

	if peer != nil {
		_ = peer.send("relay", msg)
	}
}

func (s *Server) handleSessionEnd(cc *clientConn, raw json.RawMessage) {
	var msg proto.SessionEndMsg
	if err := json.Unmarshal(raw, &msg); err != nil || msg.SessionID == "" {
		return
	}
	s.mu.Lock()
	pair, ok := s.sessions[msg.SessionID]
	if ok && (pair.callerID == cc.id || pair.targetID == cc.id) {
		delete(s.sessions, msg.SessionID)
		peerID := pair.targetID
		if peerID == cc.id {
			peerID = pair.callerID
		}
		peer := s.clients[peerID]
		s.mu.Unlock()
		if peer != nil {
			_ = peer.send("session_end", msg)
		}
		return
	}
	s.mu.Unlock()
}
