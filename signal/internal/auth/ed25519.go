package auth

import (
	"crypto/ed25519"
	"crypto/rand"
	"encoding/base64"
	"errors"
)

// GenerateNonce creates a 32-byte cryptographically secure random nonce encoded as base64.
func GenerateNonce() (string, error) {
	buf := make([]byte, 32)
	if _, err := rand.Read(buf); err != nil {
		return "", err
	}
	return base64.StdEncoding.EncodeToString(buf), nil
}

// VerifyChallenge checks that sigB64 is a valid Ed25519 signature over nonceB64 by pubKeyB64.
func VerifyChallenge(pubKeyB64, nonceB64, sigB64 string) error {
	pubBytes, err := base64.StdEncoding.DecodeString(pubKeyB64)
	if err != nil || len(pubBytes) != ed25519.PublicKeySize {
		return errors.New("invalid ed25519 public key")
	}
	sigBytes, err := base64.StdEncoding.DecodeString(sigB64)
	if err != nil || len(sigBytes) != ed25519.SignatureSize {
		return errors.New("invalid ed25519 signature")
	}
	if !ed25519.Verify(ed25519.PublicKey(pubBytes), []byte(nonceB64), sigBytes) {
		return errors.New("signature verification failed")
	}
	return nil
}
