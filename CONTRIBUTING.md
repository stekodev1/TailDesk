# Contributing to TailDesk

Thank you for your interest in contributing to **TailDesk**!

## Development Setup

### Prerequisites
- **Rust** (stable toolchain) + `cargo`
- **Node.js** 20+ and **pnpm** 9+
- **Windows 10/11** (MSVC Build Tools + WebView2) or **macOS** (Xcode Command Line Tools)

### Commands
```bash
# Rust workspace checks
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Desktop UI (Tauri + React + TypeScript)
pnpm -C apps/desktop install
pnpm -C apps/desktop lint
pnpm -C apps/desktop typecheck
pnpm -C apps/desktop test
pnpm -C apps/desktop tauri dev
```

## License Compliance
All dependencies MUST use permissive licenses (`MIT`, `Apache-2.0`, `BSD-2-Clause`, `BSD-3-Clause`, `ISC`, `Zlib`, `MPL-2.0`). Never copy code from GPL/AGPL projects. Run `cargo deny check` before opening a PR.

## Pull Requests
- Keep commits small and follow [Conventional Commits](https://www.conventionalcommits.org/).
- Ensure all Rust and frontend checks pass cleanly.
