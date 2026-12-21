#!/usr/bin/env bash
# Prueba el empaquetado sin compilar en release ni instalar nada: package() con un
# binario falso, el .desktop, install-edge.sh instalado y relevo.sh en un HOME falso.
set -euo pipefail
AQUI="$(cd "$(dirname "$0")" && pwd)"
T="$(mktemp -d /tmp/fravelz-tts-empaquetado.XXXXXX)"
trap 'rm -rf "$T"' EXIT
falla() { echo "FALLO: $*" >&2; exit 1; }

cd "$AQUI"
makepkg --printsrcinfo > /dev/null
mkdir -p "$T/target/release" "$T/pkg" "$T/bin"
printf '#!/bin/sh\necho nuevo\n' > "$T/target/release/fravelz-tts-next"
bash -c "set -e; startdir='$AQUI'; pkgdir='$T/pkg'; CARGO_TARGET_DIR='$T/target'; source PKGBUILD; package"
P="$T/pkg/usr"
for f in bin/fravelz-tts-next share/applications/fravelz-tts-next.desktop \
  share/icons/hicolor/scalable/apps/fravelz-tts-next.svg share/icons/hicolor/128x128/apps/fravelz-tts-next.png \
  share/fravelz-tts-next/scripts/{install-voices.sh,install-edge.sh,requirements-edge.txt}; do
  [[ -f "$P/$f" ]] || falla "falta $f"
done
grep -qx 'StartupWMClass=fravelz-tts-next' "$P/share/applications/fravelz-tts-next.desktop" || falla "StartupWMClass"
command -v desktop-file-validate > /dev/null && desktop-file-validate "$P/share/applications/fravelz-tts-next.desktop"
echo "bien  package()"

# install-edge.sh instalado encuentra sus requisitos (python simulado, sin red).
cat > "$T/bin/python3" <<'C'
#!/bin/sh
mkdir -p "$4/bin"; printf '#!/bin/sh\necho "$@" > "$(dirname "$0")/../args"\n' > "$4/bin/python"
printf '#!/bin/sh\necho edge-tts 7.3.1\n' > "$4/bin/edge-tts"; chmod +x "$4/bin/"*
C
chmod +x "$T/bin/python3"
PATH="$T/bin:$PATH" bash "$P/share/fravelz-tts-next/scripts/install-edge.sh" "$T/venv" > /dev/null
grep -q -- "-r $P/share/fravelz-tts-next/scripts/requirements-edge.txt" "$T/venv/args" || falla "install-edge.sh"
echo "bien  install-edge.sh instalado"

# Relevo y vuelta atrás sobre una instalación vieja hecha como scripts/install.sh.
H="$T/home"
mkdir -p "$H/.local/bin" "$H/.local/share/applications" "$H/repo/scripts"
printf '#!/bin/sh\necho viejo\n' > "$H/repo/scripts/fravelz-tts"; chmod +x "$H/repo/scripts/fravelz-tts"
ln -s "$H/repo/scripts/fravelz-tts" "$H/.local/bin/fravelz-tts"
sed "s|@EXEC@|$H/.local/bin/fravelz-tts|g; s|@ROOT@|$H/repo|g" "$AQUI/../../assets/fravelz-tts.desktop" \
  > "$H/.local/share/applications/fravelz-tts.desktop"
cp "$H/.local/share/applications/fravelz-tts.desktop" "$T/original.desktop"
relevo() { env -u XDG_DATA_HOME HOME="$H" NUEVO="$P/bin/fravelz-tts-next" bash "$AQUI/relevo.sh" "$@"; }
relevo > /dev/null
[[ "$("$H/.local/bin/fravelz-tts")" == nuevo && "$("$H/.local/bin/fravelz-tts-legacy")" == viejo ]] || falla "relevo"
grep -q '^Name=Fravelz TTS (anterior)$' "$H/.local/share/applications/fravelz-tts-legacy.desktop" || falla "lanzador anterior"
[[ ! -e "$H/.local/share/applications/fravelz-tts.desktop" ]] || falla "el lanzador local sigue ocultando al del paquete"
if relevo 2> /dev/null; then falla "repitió el relevo"; fi
relevo --revertir > /dev/null
[[ "$("$H/.local/bin/fravelz-tts")" == viejo && ! -e "$H/.local/bin/fravelz-tts-legacy" ]] || falla "revertir"
cmp -s "$T/original.desktop" "$H/.local/share/applications/fravelz-tts.desktop" || falla "el .desktop no volvió igual"
echo "bien  relevo y vuelta atrás"
