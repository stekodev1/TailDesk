package turn

import (
	"crypto/hmac"
	"crypto/sha1"
	"encoding/base64"
	"fmt"
	"time"

	"github.com/stekodev1/TailDesk/signal/internal/proto"
)

const DefaultTTLSeconds = 3600

// GenerateCredentials creates ephemeral TURN REST API credentials per RFC / coturn use-auth-secret.
// username = "<unix_expiry>:<device_id>"
// credential = base64(HMAC-SHA1(secret, username))
func GenerateCredentials(urls []string, secret, deviceID string, now time.Time, ttlSecs int) proto.TurnCredentials {
	if ttlSecs <= 0 {
		ttlSecs = DefaultTTLSeconds
	}
	expiry := now.Unix() + int64(ttlSecs)
	username := fmt.Sprintf("%d:%s", expiry, deviceID)
	mac := hmac.New(sha1.New, []byte(secret))
	_, _ = mac.Write([]byte(username))
	credential := base64.StdEncoding.EncodeToString(mac.Sum(nil))
	return proto.TurnCredentials{
		URLs:       urls,
		Username:   username,
		Credential: credential,
		TTL:        ttlSecs,
	}
}
