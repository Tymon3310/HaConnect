# HaConnect

HaConnect is a Home Assistant companion app for linux (with cli/gui) made with Rust

It requires custom ha addon (or switch to mqtt mode).

## Features

- CLI & GUI modes
- 2 way communication with Home Assistant
- Auto discovery of entities
- Custom actions
- Quick tray "dropdown"
- Easily extendable with plugins

## Installation

### Arch Linux

```bash
yay -S haconnect
```

### From Source

```bash
git clone https://github.com/tymon3310/haconnect.git
cd haconnect
cargo build --release
# Binary will be in target/release/haconnect
```
  
## Configuration

Configuration is done via a json5 file located at `~/.config/haconnect/config.jsonc`. You can also specify a custom path with the `HACONNECT_CONFIG` environment variable.

### Required

- `ha_url`: URL of your Home Assistant instance (e.g. `http://localhost:8123`)
- `connection_mode`: "api" or "mqtt" or "hybrid" (depending on how you want to connect to Home Assistant)
- 'device_name': Name of the device (used for notifications and actions)
- 'device_name': Name of the device

#### API Mode

- `ha_token`: Long-lived access token for Home Assistant (see [here](https://developers.home-assistant.io/docs/auth_api/#long-lived-access-tokens))

#### MQTT Mode

- `mqtt_broker`: URL of your MQTT broker (e.g. `mqtt://localhost:1883`)
- `mqtt_username`: Username for MQTT broker
- `mqtt_password`: Password for MQTT broker

#### Hybrid Mode

- Requires both API and MQTT configuration


