# mumble-bar

A Mumble plugin that writes the channel you're in, who's in it and who's talking to a JSON file, so your status bar can show it. I wanted to see who was on the call and who was talking on my side monitor's bar while a game is fullscreen on the main one.

The plugin runs inside Mumble and rewrites the file on each join, leave and change in talking, so the bar updates straight away rather than polling Mumble.

    🎤 Borderlands: Alice Bob Carol

with whoever is talking in green. The microphone is a Font Awesome icon, so your bar needs Font Awesome or a Nerd Font, or you can build the line yourself from the `channel` and `members` fields below.

## Prerequisites

    Linux
    Mumble 1.4 or newer (tested on 1.5.939)
    Rust 1.85 to build

## Building

### Via cargo

    cargo build --release

gives `target/release/libmumble_bar.so`.

### Via Nix

    nix build github:RobertPlant/mumble-bar

gives `result/lib/libmumble_bar.so`.

## Installing

Copy or symlink the `.so` into Mumble's plugin folder and restart Mumble:

    mkdir -p ~/.local/share/Mumble/Mumble/Plugins
    cp target/release/libmumble_bar.so ~/.local/share/Mumble/Mumble/Plugins/

(or `result/lib/libmumble_bar.so` from the Nix build). Then tick its Enable box under Settings - Plugins.

## Output

`$XDG_RUNTIME_DIR/mumble-bar/status.json` is replaced in one rename on each change:

```json
{
  "text": " Borderlands: <span foreground='#50fa7b'>Alice</span> Bob Carol",
  "channel": "Borderlands",
  "members": [
    { "name": "Alice", "talking": true },
    { "name": "Bob", "talking": false },
    { "name": "Carol", "talking": false }
  ]
}
```

`text` is Pango markup starting with the Font Awesome microphone (U+F130, invisible above if your font lacks it), for bars that take it as is. `channel` and `members` are there to build your own. When Mumble disconnects or quits `text` is empty, `channel` is null and `members` is empty.

Because the file is swapped with a rename, watch the folder rather than the file.

## Bars

### i3status-rs

This is the one I use:

```toml
[[block]]
block = "custom"
shell = "sh"
command = "cat \"$XDG_RUNTIME_DIR/mumble-bar/status.json\" 2>/dev/null || echo '{\"text\":\"\"}'"
watch_files = ["$XDG_RUNTIME_DIR/mumble-bar"]
interval = "once"
json = true
hide_when_empty = true
```

The folder has to exist when the bar starts, I create it at login with a systemd user tmpfiles rule in `~/.config/user-tmpfiles.d/mumble-bar.conf`:

    d %t/mumble-bar 0700 - - -

### waybar

Untested, waybar takes the same `text` field and polls it:

```json
"custom/mumble": {
  "exec": "cat $XDG_RUNTIME_DIR/mumble-bar/status.json 2>/dev/null || echo '{\"text\":\"\"}'",
  "return-type": "json",
  "interval": 1
}
```

### polybar

Untested, polybar has no Pango so this builds the line from `members` with `jq`:

```ini
[module/mumble]
type = custom/script
exec = jq -r 'if .channel then .channel + ": " + ([.members[] | if .talking then "%{F#50fa7b}" + .name + "%{F-}" else .name end] | join(" ")) else "" end' $XDG_RUNTIME_DIR/mumble-bar/status.json 2>/dev/null
interval = 1
```

## Notes

The colour and icon are constants at the top of `src/bar.rs`.

If Mumble crashes the file keeps the last state until Mumble next starts or disconnects.
