#!/usr/bin/env bash
# Relevo de la fase 6: la app PySide6 pasa a «fravelz-tts-legacy» y «fravelz-tts»
# abre la app Tauri. No toca audios, voces ni preferencias. Lo ejecuta Francisco a mano,
# después de instalar el paquete y de una semana de uso en paralelo.
#   bash relevo.sh             hace el relevo
#   bash relevo.sh --revertir  deja todo como antes
set -euo pipefail
BIN_DIR="$HOME/.local/bin"
APPS="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
NUEVO="${NUEVO:-/usr/bin/fravelz-tts-next}"

viejo_bin="$BIN_DIR/fravelz-tts" legacy_bin="$BIN_DIR/fravelz-tts-legacy"
viejo_desktop="$APPS/fravelz-tts.desktop" legacy_desktop="$APPS/fravelz-tts-legacy.desktop"

refrescar() { update-desktop-database "$APPS" 2>/dev/null || true; }

if [[ "${1:-}" == --revertir ]]; then
  [[ -e "$legacy_bin" || -L "$legacy_bin" ]] || { echo "No hay relevo que revertir" >&2; exit 1; }
  [[ -L "$viejo_bin" && "$(readlink "$viejo_bin")" == "$NUEVO" ]] && rm "$viejo_bin"
  mv "$legacy_bin" "$viejo_bin"
  if [[ -f "$legacy_desktop" ]]; then
    sed -e 's/^Name=Fravelz TTS (anterior)$/Name=Fravelz TTS/' -e "s|^Exec=$legacy_bin\$|Exec=$viejo_bin|" \
      "$legacy_desktop" > "$viejo_desktop"
    rm "$legacy_desktop"
  fi
  refrescar
  echo "Revertido: fravelz-tts vuelve a abrir la app PySide6"
  exit 0
fi

[[ -x "$NUEVO" ]] || { echo "Falta $NUEVO: instala antes el paquete (makepkg -si)" >&2; exit 1; }
[[ -e "$legacy_bin" || -L "$legacy_bin" ]] && { echo "El relevo ya está hecho" >&2; exit 1; }
[[ -e "$viejo_bin" || -L "$viejo_bin" ]] || { echo "No existe $viejo_bin: nada que relevar" >&2; exit 1; }
mkdir -p "$BIN_DIR"
mv "$viejo_bin" "$legacy_bin"
ln -s "$NUEVO" "$viejo_bin"
# El lanzador local ocultaría el del paquete: se queda como «anterior».
if [[ -f "$viejo_desktop" ]]; then
  sed -e 's/^Name=Fravelz TTS$/Name=Fravelz TTS (anterior)/' -e "s|^Exec=$viejo_bin\$|Exec=$legacy_bin|" \
    "$viejo_desktop" > "$legacy_desktop"
  rm "$viejo_desktop"
fi
refrescar
echo "Hecho: fravelz-tts abre la app Tauri; la anterior es fravelz-tts-legacy"
echo "Vuelta atrás: bash $0 --revertir"
