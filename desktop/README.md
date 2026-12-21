# Fravelz TTS (beta) · app Tauri

Versión Tauri 2 + Vue 3 + TypeScript + Vite + Tailwind de fravelz-tts. Plan: `planes-migracion-tauri/02-fravelz-tts.md`. Estado y evidencias: [../MIGRACION-ESTADO.md](../MIGRACION-ESTADO.md).

| Dato | Valor |
|---|---|
| Comando | `fravelz-tts-next` (convive con `fravelz-tts`, la app PySide6) |
| Identificador | `com.fravelz.tts`; preferencias en `~/.local/share/com.fravelz.tts/settings.json` |
| Salida | `~/Videos/recursos/tts/`, la misma que la app anterior |
| Piper | `${XDG_DATA_HOME:-~/.local/share}/fravelz-tts/piper/`, solo lectura |
| edge-tts | `${XDG_DATA_HOME:-~/.local/share}/fravelz-tts/edge-venv/`, o el `PATH` |
| Kokoro, Chatterbox y MeloTTS | Entornos de Python y modelos que ya están en el equipo, solo lectura. Ver «Motores» |
| Kit visual | `@fravelz/tokens` y `@fravelz/vue` por ruta: `../../fravelz-ui` |

## Requisitos

`nodejs>=22.12`, `npm`, `cargo` (Rust ≥ 1.90), `webkit2gtk-4.1`, `gtk3` y `alsa-lib`. El kit `fravelz-ui` debe estar compilado al lado (`../../fravelz-ui/paquetes/vue/dist`).

Voces: `bash scripts/install-voices.sh` (Piper, con sumas SHA-256) y `bash scripts/install-edge.sh` (entorno de edge-tts 7.3.1), desde la raíz del repositorio.

## Motores

| Motor | Red | Velocidad | Para qué |
|---|---|---|---|
| edge-tts | Sí: el guion va a Microsoft | Rápido | Borradores |
| Piper | No | Muy rápido | Borradores |
| Kokoro-82M | No | Rápido: 18 s de audio en 10 s | Voces fijas; ahora solo está `em_alex` |
| Chatterbox | No | Lento: 2 s de audio en 42 s, contando 22 s de carga. Pide unos 7 GB de memoria | Clonar la voz de un WAV |
| MeloTTS | No | Sin medir | No disponible: falta el paquete `melo` |

La app no instala ni descarga nada: usa los entornos y la caché de Hugging Face que encuentre, y si falta algo dice qué. Las rutas se cambian en «Rutas de los motores…». Para una carpeta oculta como `.venv`, `Ctrl+H` en el selector.

Clona solo tu voz o la de alguien que te haya dado permiso.

Los workers están en `src-tauri/workers/` y van dentro del binario. Detalles, rutas y decisiones: [../MIGRACION-ESTADO.md](../MIGRACION-ESTADO.md).

## Desarrollo

```bash
cd desktop
npm ci
npm start                 # tauri dev
npm run check:types       # vue-tsc
npm test                  # vitest: stores, componentes y utilidades
npm run test:ui           # Playwright con IPC simulado (usa google-chrome-stable)
CAPTURAS=1 npx playwright test capturas   # rehace capturas/
(cd src-tauri && cargo test && cargo clippy --all-targets -- -D warnings)
(cd src-tauri && cargo test --features custom-protocol --test ipc)   # CSP del binario final
(cd src-tauri && cargo test --test reales -- --ignored --nocapture _de_verdad)   # Kokoro, Chatterbox y Piper reales
npx tauri build --debug --no-bundle && tests/humo/humo.sh   # binario real en un Sway sin pantalla
```

Las compilaciones de cargo van a `$CARGO_TARGET_DIR` si está definido; si no, a `src-tauri/target/`.

## Atajos

| Atajo | Acción |
|---|---|
| `Ctrl+Enter` | Generar |
| `Esc` | Cancelar la síntesis (o cerrar el menú abierto) |
| `Ctrl+P` | Reproducir o pausar (`Ctrl+Espacio` lo usa fcitx5) |
| `Ctrl+S` | Guardar como |
| Flechas / `Re Pág` `Av Pág` en la barra | Saltar 5 s / 15 s |
| `Ctrl` `+` / `Ctrl` `-` | Zoom |

## Paquete (fase 6)

```bash
cd desktop/empaquetado
./probar.sh                 # comprueba package(), el .desktop y el relevo sin instalar nada
makepkg -f                  # compila en release y crea fravelz-tts-next-0.1.0-1-x86_64.pkg.tar.zst
sudo pacman -U fravelz-tts-next-*.pkg.tar.zst
```

Con cargo de rustup fuera de pacman: `makepkg -f --nodeps`. El paquete instala `/usr/bin/fravelz-tts-next`, su `.desktop` («Fravelz TTS (beta)», `StartupWMClass=fravelz-tts-next`), el icono y los scripts de voces en `/usr/share/fravelz-tts-next/scripts/`. No instala Piper ni edge-tts: son por usuario.

Tras instalar, una sola vez: `bash /usr/share/fravelz-tts-next/scripts/install-edge.sh`. Piper ya está si se usaba la app anterior.

Desinstalar: `sudo pacman -R fravelz-tts-next`. No borra audios, voces ni preferencias (`~/.local/share/com.fravelz.tts/`).

## Relevo y vuelta atrás

Después de una semana usando la beta sin recurrir a la app anterior:

```bash
bash desktop/empaquetado/relevo.sh             # fravelz-tts abre la app nueva; la vieja pasa a fravelz-tts-legacy
bash desktop/empaquetado/relevo.sh --revertir  # deja los dos lanzadores como estaban
```

`relevo.sh` solo toca `~/.local/bin/fravelz-tts` (el enlace que creó `scripts/install.sh`) y `~/.local/share/applications/fravelz-tts.desktop`, que ocultaría al del paquete. La retirada definitiva de la app PySide6 (borrar `.venv`, `scripts/install.sh` y el código Python) es un paso posterior y aparte.
