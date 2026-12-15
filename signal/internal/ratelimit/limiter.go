package ratelimit

import (
	"sync"
	"time"
)

const (
	MaxMsgPerSec      = 30
	MaxConnectPerMin  = 10
	MaxFailedAuth     = 5
	FailedAuthWindow  = 5 * time.Minute
	FailedAuthBlock   = 10 * time.Minute
)

type Limiter struct {
	mu           sync.Mutex
	connectTimes map[string][]time.Time
	authFailures map[string][]time.Time
	authBlocked  map[string]time.Time
}

func New() *Limiter {
	return &Limiter{
		connectTimes: make(map[string][]time.Time),
		authFailures: make(map[string][]time.Time),
		authBlocked:  make(map[string]time.Time),
	}
}

// AllowConnect enforces max 10 connect attempts per minute per client IP.
func (l *Limiter) AllowConnect(ip string, now time.Time) (bool, int) {
	l.mu.Lock()
	defer l.mu.Unlock()
	cutoff := now.Add(-1 * time.Minute)
	recent := l.connectTimes[ip][:0]
	for _, ts := range l.connectTimes[ip] {
		if ts.After(cutoff) {
			recent = append(recent, ts)
		}
	}
	if len(recent) >= MaxConnectPerMin {
		l.connectTimes[ip] = recent
		retry := int(recent[0].Add(time.Minute).Sub(now).Seconds()) + 1
		if retry < 1 {
			retry = 1
		}
		return false, retry
	}
	recent = append(recent, now)
	l.connectTimes[ip] = recent
	return true, 0
}

// RecordAuthFailure tracks failed password attempts from sourceID -> targetID.
// After 5 failures in 5 minutes, blocks connect for 10 minutes.
func (l *Limiter) RecordAuthFailure(sourceID, targetID string, now time.Time) {
	l.mu.Lock()
	defer l.mu.Unlock()
	key := sourceID + "->" + targetID
	cutoff := now.Add(-FailedAuthWindow)
	recent := l.authFailures[key][:0]
	for _, ts := range l.authFailures[key] {
		if ts.After(cutoff) {
			recent = append(recent, ts)
		}
	}
	recent = append(recent, now)
	l.authFailures[key] = recent
	if len(recent) >= MaxFailedAuth {
		l.authBlocked[key] = now.Add(FailedAuthBlock)
		delete(l.authFailures, key)
	}
}

// CheckAuthBlocked returns (blocked, retryAfterSecs) for sourceID -> targetID.
func (l *Limiter) CheckAuthBlocked(sourceID, targetID string, now time.Time) (bool, int) {
	l.mu.Lock()
	defer l.mu.Unlock()
	key := sourceID + "->" + targetID
	until, ok := l.authBlocked[key]
	if !ok {
		return false, 0
	}
	if !until.After(now) {
		delete(l.authBlocked, key)
		return false, 0
	}
	secs := int(until.Sub(now).Seconds()) + 1
	return true, secs
}

// ConnRate tracks per-connection message rate (max 30 msgs/sec).
type ConnRate struct {
	windowStart time.Time
	count       int
}

func (c *ConnRate) Allow(now time.Time) bool {
	if c.windowStart.IsZero() || now.Sub(c.windowStart) >= time.Second {
		c.windowStart = now
		c.count = 1
		return true
	}
	if c.count >= MaxMsgPerSec {
		return false
	}
	c.count++
	return true
}
