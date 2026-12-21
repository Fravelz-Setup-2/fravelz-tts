#!/usr/bin/env bash
# Maneja el binario real con teclas reales, en un Sway sin pantalla, con carpetas
# temporales y la salida de audio anulada: no toca el escritorio, no suena y no usa la red.
# Antes: npx tauri build --debug --no-bundle. Necesita sway, wtype, grim y Piper instalado.
#   [OSCURO=1] [TEMA=oscuro] [GTK_THEME=Adwaita:dark] tests/humo/humo.sh [CARPETA_DE_CAPTURAS]
set -euo pipefail
AQUI="$(cd "$(dirname "$0")" && pwd)"
BIN="${BIN:-${CARGO_TARGET_DIR:-$AQUI/../../src-tauri/target}/debug/fravelz-tts-next}"
PIPER="${PIPER:-$HOME/.local/share/fravelz-tts/piper}"
BASE="$(mktemp -d /tmp/fravelz-tts-humo.XXXXXX)"
CAPTURAS="$(realpath -m "${1:-$BASE/capturas}")"
mkdir -p "$CAPTURAS" "$BASE"/{home,config,data/fravelz-tts/edge-venv/bin,cache,state,run}
chmod 700 "$BASE/run"
printf 'pcm.!default { type null }\nctl.!default { type null }\n' > "$BASE/home/.asoundrc"
if [[ "${OSCURO:-}" ]]; then # el escritorio pide tema oscuro
  mkdir -p "$BASE/config/gtk-3.0"
  printf '[Settings]\ngtk-application-prefer-dark-theme=1\n' > "$BASE/config/gtk-3.0/settings.ini"
fi
if [[ "${TEMA:-}" ]]; then # tema elegido en la app: sistema, claro u oscuro
  mkdir -p "$BASE/data/com.fravelz.tts"
  printf '{"settings":{"theme":"%s"}}\n' "$TEMA" > "$BASE/data/com.fravelz.tts/settings.json"
fi
ln -s "$PIPER" "$BASE/data/fravelz-tts/piper"
# edge-tts falso: responde a --version y falla como si no hubiera red.
cat > "$BASE/data/fravelz-tts/edge-venv/bin/edge-tts" <<C
#!/usr/bin/env bash
if [[ "\$*" == *--version* ]]; then echo "edge-tts 7.3.1"; exit 0; fi
cat > /dev/null; sleep 1; cat "$AQUI/../../src-tauri/tests/fixtures/edge-stderr/sin-red.txt" >&2; exit 1
C
chmod +x "$BASE/data/fravelz-tts/edge-venv/bin/edge-tts"

cat > "$BASE/orden.sh" <<C
#!/usr/bin/env bash
salidas="$BASE/home/Videos/recursos/tts"
teclas() { wtype -s 200 "\$@" -s 100; sleep 0.6; }
ctrl() { teclas -M ctrl -k "\$1" -m ctrl; }
foto() { grim "$CAPTURAS/\$1.png"; }
ajuste() { grep -q "\$1" "$BASE/data/com.fravelz.tts/settings.json"; }
bien() { if eval "\$2"; then echo "bien  \$1"; else echo "FALLO \$1"; fi; }
"$BIN" > "$BASE/app.log" 2>&1 &
app=\$!
sleep 4
swaymsg -t get_tree > "$BASE/arbol.json"
bien "la ventana se ve con app_id fravelz-tts-next" 'grep -q "\"app_id\": \"fravelz-tts-next\"" "$BASE/arbol.json"'
foto 1-inicio
ctrl p; foto 1b-ctrl-p-sin-audio
sleep 0.5; wtype "Hola desde la prueba de humo. Esto es Piper."; sleep 0.5
ctrl Return; sleep 0.3; foto 2-en-linea-generando
sleep 2; foto 3-sin-red
bien "sin red no queda ningún archivo" '[ -z "\$(ls -A "\$salidas" 2>/dev/null)" ]'
# Del guion a «Generar con el motor local»: motor, voz, velocidad, rutas y el botón.
teclas -k Tab; teclas -k Tab; teclas -k Tab; teclas -k Tab; teclas -k Tab; foto 4-foco
teclas -k Return; sleep 4; foto 5-audio
# wtype puede perder las primeras teclas al cambiar el mapa de teclado: basta el final.
bien "Piper deja un WAV en la carpeta" 'ls "\$salidas"/*la-desde-la-prueba-de-humo*.wav'
bien "el motor local queda guardado" 'ajuste "\"engine\": \"offline\""'
ctrl s; sleep 2; foto 6-guardar-como
# El selector abre en la carpeta de salida con el nombre (sin extensión) seleccionado.
# Escribir una ruta no sirve en GTK: «/» abre otra vista y autocompleta. Se guarda
# con otro nombre en la misma carpeta, en una sola orden de wtype: cada orden nueva
# cambia el mapa de teclado y el diálogo pierde las primeras teclas.
wtype -k Shift_L -s 400 -k Shift_L -s 400 copia -s 600 -k Return; sleep 1.5; foto 6b-guardado
# En el Sway sin pantalla el selector GTK no acepta el Entrar de wtype; si no se
# guardó, se cierra y queda como comprobación manual (la copia la prueba storage.rs).
if ls "\$salidas"/*copia.wav > /dev/null 2>&1; then
  bien "guardar como deja una copia idéntica" 'cmp "\$salidas"/2*.wav "\$salidas"/*copia.wav'
else
  echo "manual guardar como: el diálogo abre en la carpeta de salida con el nombre; confirmar a mano"
  swaymsg kill > /dev/null; sleep 1  # cierra el diálogo, que tiene el foco
fi
ctrl plus; sleep 0.3; foto 7-zoom; ctrl minus
kill -TERM \$app; wait \$app; echo "salida de la app: \$?"
C
chmod +x "$BASE/orden.sh"
cat > "$BASE/sway.conf" <<C
xwayland disable
output HEADLESS-1 resolution 960x680
default_border none
exec "dbus-run-session -- $BASE/orden.sh > $BASE/salida.txt 2> $BASE/errores.txt; swaymsg exit"
C
env -u WAYLAND_DISPLAY -u DISPLAY -u SWAYSOCK -u DBUS_SESSION_BUS_ADDRESS -u PULSE_SERVER \
  WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman \
  HOME="$BASE/home" XDG_CONFIG_HOME="$BASE/config" XDG_DATA_HOME="$BASE/data" XDG_CACHE_HOME="$BASE/cache" \
  XDG_STATE_HOME="$BASE/state" XDG_RUNTIME_DIR="$BASE/run" ${GTK_THEME:+GTK_THEME="$GTK_THEME"} GDK_BACKEND=wayland LIBGL_ALWAYS_SOFTWARE=1 \
  timeout 90 sway -c "$BASE/sway.conf" > "$BASE/sway.log" 2>&1 || true
cat "$BASE/salida.txt"
sed 's/^/app: /' "$BASE/app.log"
echo "Capturas en $CAPTURAS"
! grep -q FALLO "$BASE/salida.txt" && grep -q '^bien' "$BASE/salida.txt"
