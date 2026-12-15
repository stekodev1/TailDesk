# Guía de Desarrollo Local — TailDesk

## 1. Requisitos
- **Rust** stable (`rustup`), **Node.js 22+**, **pnpm 9+**
- **Go 1.23+** (o **Docker Desktop**) para el servidor de señalización `signal/`
- **Windows**: Visual Studio Build Tools (MSVC) + WebView2
- **macOS**: Xcode Command Line Tools

## 2. Levantar el servidor de señalización en local (sin VPS)
```bash
docker compose -f deploy/docker-compose.dev.yml up -d --build
curl http://localhost:8080/health
```
En la app TailDesk (*Ajustes → Red*):
- **Host**: `localhost` (o la IP LAN de tu PC si pruebas desde tu Mac)
- **Puerto**: `8080`
- **Modo desarrollo local (sin TLS)**: activado → pulsa **Probar conexión**.

## 3. Comandos de desarrollo y tests
```bash
# Workspace Rust (18 crates + 3 binarios)
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Servidor Go (signal/)
cd signal && go vet ./... && go test -race -v ./...

# App de escritorio (Tauri 2 + React + TS)
pnpm -C apps/desktop install
pnpm -C apps/desktop lint
pnpm -C apps/desktop typecheck
pnpm -C apps/desktop test
pnpm -C apps/desktop tauri dev

# Simulación de red y validación de deploy
bash tests/netsim/run-netsim.sh
```
