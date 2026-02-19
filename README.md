# z2m

A command-line interface for interacting with [Zigbee2MQTT](https://www.zigbee2mqtt.io/) via its WebSocket API. Manage devices, groups, and scenes from your terminal.

## Installation

### From source

Requires [Rust](https://www.rust-lang.org/tools/install) 1.85+ (2024 edition).

```bash
git clone https://github.com/your-org/z2m-cli.git
cd z2m-cli
make install
```

This installs the `z2m` binary, shell completions (bash, zsh, fish), and man pages.

To install to a custom prefix:

```bash
make install PREFIX=$HOME/.local
```

### Build only

```bash
make build
```

## Quick Start

1. Configure your Zigbee2MQTT connection:

```bash
z2m auth setup
```

This prompts for your WebSocket URL (default: `ws://localhost:8080`) and optional API token, then saves the configuration.

2. Verify the connection:

```bash
z2m auth status
```

3. List your devices:

```bash
z2m device list
```

## Commands

### Auth

Manage authentication and connection settings.

```bash
z2m auth setup     # Interactive connection configuration
z2m auth status    # Verify connection and show bridge info
z2m auth clear     # Remove saved credentials
```

### Devices

```bash
z2m device list                    # List all devices
z2m device show "Living Room Lamp" # Show device details, state, and capabilities
z2m device set "Living Room Lamp" state=ON brightness=200
z2m device set "Living Room Lamp" --json '{"state": "ON", "brightness": 200}'
```

The `set` command supports key=value pairs with automatic type coercion:
- `ON`, `OFF`, `TOGGLE` are sent as strings
- `true`, `false` are sent as booleans
- Numeric values are sent as numbers
- Everything else is sent as a string

### Groups

```bash
z2m group list           # List all groups
z2m group show "Kitchen" # Show group members and scenes
```

### Scenes

```bash
z2m scene list "Kitchen"    # List scenes for a group or device
z2m scene show "Kitchen" 1  # Show scene details
z2m scene run "Kitchen" 1   # Activate a scene
```

### Shell Completions

```bash
z2m completions bash  # Generate bash completions
z2m completions zsh   # Generate zsh completions
z2m completions fish  # Generate fish completions
```

Completions are installed automatically with `make install`. To install manually:

```bash
z2m completions bash > /usr/local/share/bash-completion/completions/z2m
z2m completions zsh > /usr/local/share/zsh/site-functions/_z2m
z2m completions fish > /usr/local/share/fish/vendor_completions.d/z2m.fish
```

### Man Pages

```bash
z2m manpage /usr/local/share/man/man1  # Generate man pages
man z2m                                 # View after installation
```

## Configuration

Configuration is stored at `$XDG_CONFIG_HOME/z2m/config.toml` (typically `~/.config/z2m/config.toml`).

```toml
[server]
url = "ws://192.168.1.100:8080"
token = "your-api-token"
```

| Field | Description | Default |
|-------|-------------|---------|
| `server.url` | Zigbee2MQTT WebSocket URL (`ws://` or `wss://`) | `ws://localhost:8080` |
| `server.token` | API token (optional, required if Z2M auth is enabled) | none |

If no config file exists, `z2m` uses the default URL with no token. Run `z2m auth setup` to create one interactively.

## Development

```bash
make build   # Build the project
make test    # Run tests
make lint    # Run clippy with -D warnings
make fmt     # Format code
make check   # All of the above (fmt check + clippy + tests)
```
