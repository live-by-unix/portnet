# Installation

## Prebuilt binaries

PortNet publishes binaries for six targets on
[GitHub Releases](https://github.com/live-by-unix/portnet/releases):

| OS | Arch | File pattern |
|---|---|---|
| macOS | arm64 | `portnet-<ver>-aarch64-apple-darwin.tar.gz` |
| macOS | x86_64 | `portnet-<ver>-x86_64-apple-darwin.tar.gz` |
| Linux | x86_64 | `portnet-<ver>-x86_64-unknown-linux-gnu.tar.gz` |
| Linux | arm64 | `portnet-<ver>-aarch64-unknown-linux-gnu.tar.gz` |
| Windows | x86_64 | `portnet-<ver>-x86_64-pc-windows-msvc.zip` |
| Windows | arm64 | `portnet-<ver>-aarch64-pc-windows-msvc.zip` |

Each release includes `SHA256SUMS` and a `manifest.json`. Verify:

```sh
sha256sum -c SHA256SUMS        # Linux
shasum -a 256 -c SHA256SUMS    # macOS
certutil -hashfile portnet.exe SHA256   # Windows
```

### macOS Gatekeeper

Binaries are not notarized. After downloading:

```sh
xattr -d com.apple.quarantine ./portnet
chmod +x ./portnet
```

### Linux

The binaries are dynamically linked against glibc. They target a baseline
compatible with common distributions (Ubuntu 20.04+, Debian 11+, Fedora 34+,
alpine via gcompat is not supported — use musl builds if needed).

### Windows

Extract the `.zip`, then run `portnet.exe` from PowerShell, cmd, or Windows
Terminal. The TUI requires a terminal that supports ANSI escape sequences
(Windows Terminal, modern PowerShell, and conhost on Windows 10 1903+ all do).

## From source

Requirements: Rust stable (see `rust-toolchain.toml`), a C toolchain for
`bindgen`-using dependencies on macOS/Linux.

```sh
git clone https://github.com/live-by-unix/portnet.git
cd portnet
cargo build --release
install -m 755 target/release/portnet ~/.local/bin/
```

## Shell completions

```sh
portnet completion bash      > /etc/bash_completion.d/portnet   # or ~/.local/share/bash-completion/completions/
portnet completion zsh       > ~/.zfunc/_portnet                 # add ~/.zfunc to fpath
portnet completion fish      > ~/.config/fish/completions/portnet.fish
portnet completion powershell > $PROFILE                         # append to PowerShell profile
```

## Package managers

No package-manager packages are published yet. Releases and source builds
are the supported installation paths.
