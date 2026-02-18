# z2m CLI - Project Conventions

## Overview

Rust CLI for interacting with Zigbee2MQTT via WebSocket API. Binary name: `z2m`.

## Build & Quality

```bash
make build    # cargo build
make test     # cargo test
make lint     # cargo clippy -- -D warnings
make fmt      # cargo fmt
make check    # fmt check + clippy + tests
make install  # cargo install --path .
```

All code must pass `make check` before committing.

## Project Structure

```
src/
  main.rs       # CLI entry point with clap command definitions
  config.rs     # TOML config loading ($XDG_CONFIG_HOME/z2m/config.toml)
  client.rs     # WebSocket client for Z2M API
  models.rs     # Serde data types for Z2M API messages
```

## Conventions

- **Rust 2024 edition**
- **Error handling**: `anyhow::Result` for application errors, `thiserror` for typed errors
- **CLI framework**: `clap` with derive macros
- **Async runtime**: `tokio`
- **Serialization**: `serde` + `serde_json` for API, `toml` for config
- **Table output**: `tabled` crate
- **WebSocket**: `tokio-tungstenite`
- **Config path**: `$XDG_CONFIG_HOME/z2m/config.toml` (via `dirs` crate)

## WebSocket Protocol

- Connect to `ws://HOST:PORT/api?token=TOKEN`
- Messages are JSON: `{"topic": "...", "payload": {...}}`
- Request/response correlation via `transaction` UUID
- Auth failure returns close code `4401`
- On connect, server sends retained state (devices, groups, bridge info)

## Code Style

- `rustfmt` with 100 char max width
- All warnings treated as errors in CI (`clippy -- -D warnings`)
- Prefer explicit match arms over wildcard patterns
