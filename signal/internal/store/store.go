package store

import (
	"crypto/rand"
	"encoding/json"
	"fmt"
	"math/big"
	"os"
	"path/filepath"
	"sync"
	"time"
)

type DeviceRecord struct {
	ID        string `json:"id"`
	PubKey    string `json:"pubkey"`
	Name      string `json:"name"`
	Platform  string `json:"platform"`
	Version   string `json:"version"`
	CreatedAt int64  `json:"created_at"`
	LastSeen  int64  `json:"last_seen"`
}

// Store persists device ID <-> Ed25519 pubkey bindings cleanly without CGO.
// Never stores passwords or session contents.
type Store struct {
	mu       sync.RWMutex
	path     string
	byID     map[string]*DeviceRecord
	byPubKey map[string]*DeviceRecord
}

func Open(path string) (*Store, error) {
	s := &Store{
		path:     path,
		byID:     make(map[string]*DeviceRecord),
		byPubKey: make(map[string]*DeviceRecord),
	}
	if path != "" {
		if err := os.MkdirAll(filepath.Dir(path), 0o700); err != nil {
			return nil, err
		}
		if raw, err := os.ReadFile(path); err == nil && len(raw) > 0 {
			var list []*DeviceRecord
			if err := json.Unmarshal(raw, &list); err == nil {
				for _, rec := range list {
					s.byID[rec.ID] = rec
					s.byPubKey[rec.PubKey] = rec
				}
			}
		}
	}
	return s, nil
}

func (s *Store) RegisterOrUpdate(pubKey, name, platform, version string, now time.Time) (*DeviceRecord, error) {
	s.mu.Lock()
	defer s.mu.Unlock()

	if existing, ok := s.byPubKey[pubKey]; ok {
		existing.Name = name
		existing.Platform = platform
		existing.Version = version
		existing.LastSeen = now.Unix()
		_ = s.flushLocked()
		cp := *existing
		return &cp, nil
	}

	id, err := s.generateUniqueIDLocked()
	if err != nil {
		return nil, err
	}
	rec := &DeviceRecord{
		ID:        id,
		PubKey:    pubKey,
		Name:      name,
		Platform:  platform,
		Version:   version,
		CreatedAt: now.Unix(),
		LastSeen:  now.Unix(),
	}
	s.byID[id] = rec
	s.byPubKey[pubKey] = rec
	_ = s.flushLocked()
	cp := *rec
	return &cp, nil
}

func (s *Store) Exists(id string) bool {
	s.mu.RLock()
	defer s.mu.RUnlock()
	_, ok := s.byID[id]
	return ok
}

func (s *Store) Count() int {
	s.mu.RLock()
	defer s.mu.RUnlock()
	return len(s.byID)
}

func (s *Store) generateUniqueIDLocked() (string, error) {
	max := big.NewInt(900_000_000)
	for i := 0; i < 64; i++ {
		n, err := rand.Int(rand.Reader, max)
		if err != nil {
			return "", err
		}
		candidate := fmt.Sprintf("%09d", 100_000_000+n.Int64())
		if _, exists := s.byID[candidate]; !exists {
			return candidate, nil
		}
	}
	return "", fmt.Errorf("failed to allocate unique 9-digit id")
}

func (s *Store) flushLocked() error {
	if s.path == "" {
		return nil
	}
	list := make([]*DeviceRecord, 0, len(s.byID))
	for _, rec := range s.byID {
		list = append(list, rec)
	}
	data, err := json.MarshalIndent(list, "", "  ")
	if err != nil {
		return err
	}
	tmp := s.path + ".tmp"
	if err := os.WriteFile(tmp, data, 0o600); err != nil {
		return err
	}
	return os.Rename(tmp, s.path)
}
