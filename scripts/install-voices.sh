#!/usr/bin/env bash
# Download Piper binary + Spanish ONNX voices into ~/.local/share/fravelz-tts/piper/
set -euo pipefail

SHARE="${XDG_DATA_HOME:-$HOME/.local/share}/fravelz-tts/piper"
mkdir -p "$SHARE"

ARCH="$(uname -m)"
case "$ARCH" in
  x86_64) PIPER_ASSET="piper_linux_x86_64.tar.gz" ;;
  aarch64|arm64) PIPER_ASSET="piper_linux_aarch64.tar.gz" ;;
  *)
    echo "Arquitectura no soportada: $ARCH" >&2
    exit 1
    ;;
esac

PIPER_VER="2023.11.14-2"

# SHA-256 de lo descargado, tomadas de la instalación que ya funciona (2026-12-17).
# Si una no coincide, el archivo se borra y el script se detiene.
declare -A SHA256=(
  [piper_linux_x86_64]=12672a94ca6716e5a8f335cfa68bf43bd9a33284960e3f9d16b85090bf7aab6b
  [es_ES-davefx-medium.onnx]=6658b03b1a6c316ee4c265a9896abc1393353c2d9e1bca7d66c2c442e222a917
  [es_ES-davefx-medium.onnx.json]=0e0dda87c732f6f38771ff274a6380d9252f327dca77aa2963d5fbdf9ec54842
  [es_ES-mls_9972-low.onnx]=afdd61beb26d3aba18245c0352a8173e7f96196fbe4979e115590e8f775c95f0
  [es_ES-mls_9972-low.onnx.json]=32234a0701c480bb6ba62d4f05d0c03a95369f2133aa655370db1c00b2193340
)

verify() { # ARCHIVO CLAVE
  local expected="${SHA256[$2]:-}"
  if [[ -z "$expected" ]]; then
    echo "Aviso: no hay suma conocida para $2; no se comprueba" >&2
    return 0
  fi
  if ! echo "$expected  $1" | sha256sum --check --status; then
    echo "La suma SHA-256 de $2 no coincide; se borra $1" >&2
    rm -f "$1"
    exit 1
  fi
}
PIPER_URL="https://github.com/rhasspy/piper/releases/download/${PIPER_VER}/${PIPER_ASSET}"

if [[ ! -x "$SHARE/piper" ]]; then
  echo "Descargando Piper (${PIPER_ASSET})…"
  TMP="$(mktemp -d)"
  trap 'rm -rf "$TMP"' EXIT
  curl -fsSL -o "$TMP/piper.tgz" "$PIPER_URL"
  tar -xzf "$TMP/piper.tgz" -C "$TMP"
  # Archive contains a top-level directory named "piper/"
  if [[ -x "$TMP/piper/piper" ]]; then
    verify "$TMP/piper/piper" "${PIPER_ASSET%.tar.gz}"
    # Move binary + libs into SHARE (flat)
    shopt -s dotglob
    mv "$TMP/piper"/* "$SHARE/"
    shopt -u dotglob
  else
    echo "Estructura de tarball inesperada" >&2
    find "$TMP" -maxdepth 3 >&2
    exit 1
  fi
  chmod +x "$SHARE/piper"
  rm -rf "$TMP"
  trap - EXIT
fi

if [[ ! -x "$SHARE/piper" ]]; then
  echo "No se encontró el binario piper en $SHARE" >&2
  ls -la "$SHARE" >&2 || true
  exit 1
fi

HF="https://huggingface.co/rhasspy/piper-voices/resolve/main"

download_voice() {
  local rel="$1"   # e.g. es/es_ES/davefx/medium/es_ES-davefx-medium
  local stem
  stem="$(basename "$rel")"
  if [[ -f "$SHARE/${stem}.onnx" && -f "$SHARE/${stem}.onnx.json" ]]; then
    echo "OK ${stem}"
    return 0
  fi
  echo "Descargando ${stem}…"
  curl -fsSL -o "$SHARE/${stem}.onnx" "${HF}/${rel}.onnx"
  curl -fsSL -o "$SHARE/${stem}.onnx.json" "${HF}/${rel}.onnx.json"
  verify "$SHARE/${stem}.onnx" "${stem}.onnx"
  verify "$SHARE/${stem}.onnx.json" "${stem}.onnx.json"
}

# Male ES + female-leaning ES (MLS)
download_voice "es/es_ES/davefx/medium/es_ES-davefx-medium"
download_voice "es/es_ES/mls_9972/low/es_ES-mls_9972-low"

echo "Piper listo en $SHARE"
# Libs live next to the binary; ensure runtime finds them
export LD_LIBRARY_PATH="$SHARE${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
"$SHARE/piper" --help 2>&1 | head -5 || true
