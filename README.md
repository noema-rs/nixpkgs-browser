# nixpkgs-browser

A terminal browser for nixpkgs. It is a Rust TUI that queries the search backend at `search.nixos.org`, shows results with their details, and suggests the install command.

Searches run in Tokio tasks: the UI never blocks on HTTP, and stale responses are discarded by request id.

## Features

- Search by package name, description, or executable program across `unstable` and release channels (for example `26.05`, `25.11`).
- Automatic discovery of the indexes published by `search.nixos.org`, with a fallback channel list when the catalog is unavailable.
- Editable channel field: use the presets with `←`/`→` or type any channel supported by the backend.
- Result list with name and version; detail panel with description, long description, license, homepage, programs, and the `nix profile install` command.
- Copy the selected package name to the system clipboard (X11 or Wayland).
- Visible loading state and search errors.
- The first command-line argument is used as the initial query.

## Quick start

```bash
cargo build --release
./target/release/nixpkgs-browser ripgrep
```

With Nix (once the package is wired into the flake):

```bash
nix run .            # open the TUI
nix develop          # Rust development shell
```

## Keybindings

| Key | Action |
| --- | --- |
| `Tab` / `Shift+Tab` | Switch between the query and channel fields |
| `Enter` | Search |
| `←` / `→` | Change channel (searches again if a query is present) |
| `↑` / `↓` or `Ctrl+p` / `Ctrl+n` | Move through the results |
| `Ctrl+y` | Copy the selected package name to the clipboard |
| `Ctrl+u` | Clear the focused field |
| `Esc`, `Ctrl+c`, or `q` with an empty query | Quit |

## Configuration

The provider uses the public credentials of the search backend. They can be overridden with environment variables:

```bash
export NIXSCOPE_ES_USER="..."
export NIXSCOPE_ES_PASS="..."
```

If the index catalog does not respond, the built-in channels (`unstable`, `26.05`, `25.11`) and their fallback schemas are kept.

## Architecture

| File | Responsibility |
| --- | --- |
| `src/main.rs` | Tokio startup, alternate screen, event loop, and exit signals |
| `src/app.rs` | TUI state, search dispatch, and result handling |
| `src/search/mod.rs` | `Package` model and `SearchProvider` trait |
| `src/search/nixpkgs.rs` | HTTP client, channel discovery, and document conversion |
| `src/ui.rs` | Ratatui rendering (inputs, list, details, and keymap) |

## Development

```bash
cargo build
cargo test --workspace
cargo clippy --workspace -- -D warnings
cargo fmt --all -- --check
```

The Nix shell includes `rustc`, `cargo`, `rust-analyzer`, `rustfmt`, `clippy`, and `cargo-watch`:

```bash
nix develop
```

The `finds_ripgrep_on_live_channels` test hits the network; the other tests are local.

## Releases

The release flow (tags `v*` and GitHub Actions) is described in [RELEASING.md](./RELEASING.md).

## License

MIT OR Apache-2.0.
