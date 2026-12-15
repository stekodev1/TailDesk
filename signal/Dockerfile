FROM golang:1.23-alpine AS builder
WORKDIR /src
COPY go.mod ./
COPY . .
RUN go mod tidy && CGO_ENABLED=0 GOOS=linux go build -trimpath -ldflags="-s -w" -o /out/taildesk-signal ./cmd/taildesk-signal

FROM alpine:3.20
RUN adduser -D -H -u 10001 taildesk
WORKDIR /app
COPY --from=builder /out/taildesk-signal /usr/local/bin/taildesk-signal
RUN mkdir -p /data && chown -R taildesk:taildesk /data
USER taildesk
EXPOSE 8080
HEALTHCHECK --interval=15s --timeout=3s --retries=3 CMD wget -qO- http://127.0.0.1:8080/health || exit 1
ENTRYPOINT ["/usr/local/bin/taildesk-signal"]
