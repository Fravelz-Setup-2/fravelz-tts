#!/usr/bin/env bash
# Crea (o rehace) el entorno Python de la CLI edge-tts que usa la app Tauri:
# ${XDG_DATA_HOME:-~/.local/share}/fravelz-tts/edge-venv
# Con un argumento, lo crea ahí: bash scripts/install-edge.sh desktop/.edge-venv
# Hay que repetirlo cuando Arch cambia de versión de Python.
set -euo pipefail

HERE="$(cd "$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")" && pwd)"
# En el repositorio está en desktop/; instalado por el paquete, junto al script.
REQS="$HERE/requirements-edge.txt"
[[ -f "$REQS" ]] || REQS="$HERE/../desktop/requirements-edge.txt"
VENV="${1:-${XDG_DATA_HOME:-$HOME/.local/share}/fravelz-tts/edge-venv}"

mkdir -p "$(dirname "$VENV")"
python3 -m venv --clear "$VENV"
"$VENV/bin/python" -m pip install --quiet --disable-pip-version-check \
  -r "$REQS"
"$VENV/bin/edge-tts" --version
echo "edge-tts listo en $VENV"
