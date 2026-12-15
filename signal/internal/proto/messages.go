package proto

import "encoding/json"

const ProtocolVersion = 1

// Error codes defined in Plan v3 Section 9.2
const (
	ErrTargetOffline      = "TARGET_OFFLINE"
	ErrTargetNotFound     = "TARGET_NOT_FOUND"
	ErrRateLimited        = "RATE_LIMITED"
	ErrBadSignature       = "BAD_SIGNATURE"
	ErrVersionUnsupported = "VERSION_UNSUPPORTED"
	ErrInternal           = "INTERNAL"
)

type Envelope struct {
	V       int             `json:"v"`
	Type    string          `json:"type"`
	Payload json.RawMessage `json:"payload,omitempty"`
}

type HelloMsg struct {
	PubKey   string `json:"pubkey"`
	Version  string `json:"version"`
	Platform string `json:"platform"`
	Name     string `json:"name"`
}

type ChallengeMsg struct {
	Nonce string `json:"nonce"`
}

type RegisterMsg struct {
	Sig string `json:"sig"`
}

type TurnCredentials struct {
	URLs       []string `json:"urls"`
	Username   string   `json:"username"`
	Credential string   `json:"credential"`
	TTL        int      `json:"ttl"`
}

type RegisteredMsg struct {
	ID         string          `json:"id"`
	Turn       TurnCredentials `json:"turn"`
	ServerTime int64           `json:"server_time"`
}

type PresenceQueryMsg struct {
	IDs []string `json:"ids"`
}

type PresenceMsg struct {
	Online map[string]bool `json:"online"`
}

type RequesterInfo struct {
	ID       string `json:"id"`
	Name     string `json:"name"`
	Platform string `json:"platform"`
	PubKey   string `json:"pubkey"`
}

type ConnectMsg struct {
	TargetID  string        `json:"target_id"`
	SessionID string        `json:"session_id"`
	Requester RequesterInfo `json:"requester"`
	Mode      string        `json:"mode"` // control | files | view
}

type RelayMsg struct {
	SessionID string          `json:"session_id"`
	Payload   json.RawMessage `json:"payload"`
}

type SessionEndMsg struct {
	SessionID string `json:"session_id"`
	Reason    string `json:"reason"`
}

type AuthFailedMsg struct {
	SourceID string `json:"source_id"`
}

type ErrorMsg struct {
	Code       string `json:"code"`
	Message    string `json:"message"`
	RetryAfter int    `json:"retry_after,omitempty"`
}

func MarshalEnvelope(msgType string, payload any) ([]byte, error) {
	var raw json.RawMessage
	if payload != nil {
		b, err := json.Marshal(payload)
		if err != nil {
			return nil, err
		}
		raw = b
	}
	return json.Marshal(Envelope{
		V:       ProtocolVersion,
		Type:    msgType,
		Payload: raw,
	})
}
