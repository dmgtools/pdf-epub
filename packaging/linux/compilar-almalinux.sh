#!/usr/bin/env bash
# Compila y empaqueta la app para Linux dentro de AlmaLinux 9 (glibc 2.34, la mínima admitida), como root.
# Lo usan GitHub Actions (container: almalinux:9) y, en local, podman:
#
#   podman run --rm -v "$PWD:/src:Z" -w /src almalinux:9 packaging/linux/compilar-almalinux.sh
#
# Deja los paquetes en dist/ (packaging/linux/empaquetar.sh) y lo compilado en target/almalinux9. Rust (la versión de
# RUST_VERSION) se instala con rustup en $HOME/.cargo y $HOME/.rustup si no está.
set -euo pipefail

RUST_VERSION="${RUST_VERSION:-1.100.1}"
RAIZ="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$RAIZ"

echo "== Herramientas y bibliotecas del sistema"
dnf install -y -q --setopt=install_weak_deps=False \
    gcc pkgconf-pkg-config fontconfig-devel squashfs-tools binutils findutils tar gzip unzip curl-minimal python3 \
    > /dev/null

export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
export PATH="$CARGO_HOME/bin:$PATH"
if ! command -v rustup > /dev/null; then
    echo "== Rust $RUST_VERSION"
    curl -fsSL --proto '=https' --tlsv1.2 https://sh.rustup.rs \
        | sh -s -- -y -q --profile minimal --default-toolchain "$RUST_VERSION" --no-modify-path
fi
rustup toolchain install "$RUST_VERSION" --profile minimal > /dev/null
rustup default "$RUST_VERSION" > /dev/null
rustc --version

echo "== Compilar"
export CARGO_TARGET_DIR="$RAIZ/target/almalinux9"
cargo build --locked --release -p pdf-epub-app -p pdf-epub

echo "== Recursos (PDFium, ONNX Runtime y los modelos del OCR)"
herramientas/recursos.sh linux-x64

packaging/linux/empaquetar.sh "$CARGO_TARGET_DIR/release"
