#!/usr/bin/env sh
set -eu

REPO="mohtasham-kali/rusty"
INSTALL_DIR="${RUSTY_INSTALL_DIR:-$HOME/.rusty/bin}"

detect_target() {
    os="$(uname -s)"
    arch="$(uname -m)"

    case "$os" in
        Linux)
            case "$arch" in
                x86_64|amd64) echo "x86_64-unknown-linux-gnu" ;;
                *)
                    echo "Error: Unsupported Linux architecture: $arch (supported: x86_64)" >&2
                    exit 1
                    ;;
            esac
            ;;
        Darwin)
            case "$arch" in
                x86_64) echo "x86_64-apple-darwin" ;;
                arm64|aarch64) echo "aarch64-apple-darwin" ;;
                *)
                    echo "Error: Unsupported macOS architecture: $arch (supported: x86_64, arm64)" >&2
                    exit 1
                    ;;
            esac
            ;;
        *)
            echo "Error: Unsupported OS: $os. Use install.ps1 on Windows." >&2
            exit 1
            ;;
    esac
}

add_to_path_file() {
    rc_file="$1"
    export_line="export PATH=\"$INSTALL_DIR:\$PATH\""
    if [ -f "$rc_file" ]; then
        if ! grep -Fq "$INSTALL_DIR" "$rc_file"; then
            printf "\n# Rusty programming language\n%s\n" "$export_line" >> "$rc_file"
            echo "Added $INSTALL_DIR to $rc_file"
        fi
    fi
}

main() {
    target="$(detect_target)"
    archive_name="rusty-${target}.tar.gz"
    url="https://github.com/${REPO}/releases/latest/download/${archive_name}"

    tmp_dir="$(mktemp -d)"
    trap 'rm -rf "$tmp_dir"' EXIT

    echo "Installing Rusty (${target})..."
    echo "Downloading ${url}"

    if command -v curl >/dev/null 2>&1; then
        curl -fsSL "$url" -o "$tmp_dir/$archive_name"
    elif command -v wget >/dev/null 2>&1; then
        wget -qO "$tmp_dir/$archive_name" "$url"
    else
        echo "Error: curl or wget is required to download Rusty." >&2
        exit 1
    fi

    mkdir -p "$INSTALL_DIR" "$tmp_dir/extract"
    tar -xzf "$tmp_dir/$archive_name" -C "$tmp_dir/extract"
    cp "$tmp_dir/extract/rusty" "$INSTALL_DIR/rusty"
    cp "$tmp_dir/extract/rusty-pm" "$INSTALL_DIR/rusty-pm"
    chmod +x "$INSTALL_DIR/rusty" "$INSTALL_DIR/rusty-pm"

    if [ "$(uname -s)" = "Linux" ] && [ -f "$tmp_dir/extract/rusty-icon.png" ] && [ -f "$tmp_dir/extract/rusty-mime.xml" ]; then
        icon_dir="$HOME/.local/share/icons/hicolor/256x256/mimetypes"
        mime_dir="$HOME/.local/share/mime/packages"
        mkdir -p "$icon_dir" "$mime_dir"
        cp "$tmp_dir/extract/rusty-icon.png" "$icon_dir/text-x-rusty.png"
        cp "$tmp_dir/extract/rusty-mime.xml" "$mime_dir/rusty.xml"
        if command -v update-mime-database >/dev/null 2>&1; then
            update-mime-database "$HOME/.local/share/mime" >/dev/null 2>&1 || true
        fi
        if command -v gtk-update-icon-cache >/dev/null 2>&1; then
            gtk-update-icon-cache -f "$HOME/.local/share/icons/hicolor" >/dev/null 2>&1 || true
        fi
    fi

    case ":${PATH}:" in
        *":${INSTALL_DIR}:"*) ;;
        *)
            add_to_path_file "$HOME/.zshrc"
            add_to_path_file "$HOME/.bashrc"
            if [ ! -f "$HOME/.zshrc" ] && [ ! -f "$HOME/.bashrc" ]; then
                touch "$HOME/.profile"
                add_to_path_file "$HOME/.profile"
            fi
            ;;
    esac

    echo ""
    echo "Rusty and rusty-pm installed to: $INSTALL_DIR"
    echo "Run 'export PATH=\"$INSTALL_DIR:\$PATH\"' or restart your shell, then test:"
    echo "  rusty info"
    echo "  rusty-pm --help"
}

main "$@"

