# Estado de la migración de fravelz-tts a Tauri

Plan: `planes-migracion-tauri/02-fravelz-tts.md` (y `00-INDICE.md`). Rama `migracion-tauri`, sin commits. Última sesión: 2026-12-21 (s18a, motores locales).

| Fase | Estado |
|---|---|
| 0. Pruebas técnicas | Hecha, salvo oír el audio y abrir la ventana en la sesión real (**manual**, puntos 1 y 2 de la auditoría) |
| 1. Esqueleto | **Hecha**, salvo ver «Sistema» con el tema oscuro en la sesión real (**manual**, punto 1): Vue 3, Vite, Tailwind 4, tokens del kit, CSP, `check:types` y pruebas |
| 2. Corte local | **Hecha** (backend + interfaz). Sin red se genera un WAV en el binario real |
| 3. Corte en línea | Hecha con servidor simulado. Las 8 voces contra Microsoft: **manual** (punto 3) |
| 4. Audio y acciones | Hecha. Oír el audio, cambiar de auriculares, confirmar «Guardar como» y «Abrir carpeta» en el escritorio: **manual** (puntos 2 y 4) |
| 5. Diseño y accesibilidad | **Hecha**, salvo la revisión humana de las capturas (5.0) y la prueba con Orca (**manual**, puntos 5 y 6): lista 5.6 cubierta por pruebas, ambos temas, capturas antes/después |
| 6. Paquete y relevo | **Preparada y probada sin instalar**: `PKGBUILD`, `.desktop`, icono, sumas SHA-256, `relevo.sh` con vuelta atrás, documentación. Instalar, relevar y la semana de uso: **manual** (punto 7) |

La app PySide6 no se ha tocado y sigue siendo la principal. No se ha instalado nada ni se ha cambiado ningún lanzador del usuario.

## Motores locales de voz y clonación (s18a, 2026-12-21)

Pedido de Francisco: ofrecer en la app todos los motores de voz y clonación que ya tiene en el equipo. Donde esta sección contradiga a las de abajo, que son del 17 de diciembre, manda esta.

### Lista de comprobación del encargo

| Punto | Estado | Evidencia |
|---|---|---|
| A. Motores con el trait `Engine`, `process.rs` y worker propio | Hecho | `engines/python.rs`, `src-tauri/workers/`; `los_workers_escriben_un_wav_y_cuentan_su_avance` |
| B. Selector con los cinco motores, disponibilidad, velocidad, red y voces | Hecho | `EngineSelector.vue`, `VoiceSelect.vue`; Playwright › «motores locales» |
| C. Referencia, otro archivo, parámetros, idioma y aviso de permiso | Hecho; el diálogo nativo es **manual** | `CloneControls.vue`; `chatterbox_recibe_la_referencia…`; Playwright › «Chatterbox…» |
| D. Rutas configurables y validadas | Hecho; el diálogo nativo es **manual** | `local.rs`, `EnginePaths.vue`; `solo_vale_el_python_de_un_entorno_virtual`; `tests/ipc.rs` |
| E. Sin red, progreso, cancelación, límites y errores claros | Hecho | `tests/locales.rs`, `cada_fallo_del_modelo_tiene_su_explicacion` |
| E. Sin procesos huérfanos ni dos modelos a la vez | Hecho | `el_worker_no_queda_huerfano`, `cancelar_no_deja_procesos_ni_parciales` y binario real con Kokoro |
| E. Barra de reproducción e historial | Hecho la barra. **No hay historial**: la app nunca lo tuvo y no se ha añadido | Binario real con Kokoro |
| F. Sin descargas, instalaciones ni copias | Hecho | Workers reales medidos con `unshare -rn`; `kokoro_recibe_voz_y_velocidad_y_trabaja_sin_red` |
| G. Pruebas con inferencia simulada | Hecho | 50 vitest, 74 cargo; todas con carpeta personal temporal |
| H. Verificación completa | Hecho, salvo release | «Comandos y resultados» |
| I. Documentación | Hecho | Esta sección, `README.md` y `desktop/README.md` |
| MeloTTS funcionando | **Pendiente manual** | Falta el paquete `melo` |

### Estado de cada motor

| Motor (`EngineKind`) | Estado | Voces | Evidencia |
|---|---|---|---|
| edge-tts (`online`) | Igual que antes | 8 | Pruebas anteriores en verde |
| Piper (`offline`) | Igual que antes | 2 | Pruebas anteriores en verde; humo con el binario real; `cancelar_piper_de_verdad` |
| Kokoro-82M (`kokoro`) | **Integrado y probado con el modelo real** | `em_alex`. `ef_dora` y `em_santa` salen desactivadas: su `.pt` no está en la caché | `kokoro_de_verdad` y binario real en un Sway sin pantalla |
| Chatterbox (`chatterbox`) | **Integrado y probado con el modelo real** (una frase corta) | Clona la referencia elegida | `chatterbox_de_verdad` |
| MeloTTS (`melo`) | **No disponible**: ningún entorno del equipo tiene el paquete `melo` | ES | Búsqueda de `melo*` en toda la carpeta personal, sin resultados. Los pesos y el BERT español sí están en caché |

El worker de MeloTTS está escrito según la API publicada de `melo.api` y probado solo con un paquete de mentira. **No se ha ejecutado nunca con MeloTTS real.**

### Rutas

Son los valores por defecto. Se cambian en «Rutas de los motores…» y se guardan en `enginePaths` de `settings.json`.

| Clave | Por defecto |
|---|---|
| `kokoroPython` | `~/Documentos/programacion/herramientas/palitos-studio/voice/.venv-kokoro/bin/python` (kokoro 0.9.4) |
| `chatterboxPython` | `~/Documentos/programacion/herramientas/Chatterbox/.venv/bin/python` (chatterbox-tts 0.1.7) |
| `meloPython` | `~/Documentos/programacion/herramientas/MeloTTS/.venv/bin/python` (no existe: es donde se espera) |
| `referencesDir` | `~/Documentos/programacion/herramientas/Chatterbox/refs` (`ref_clean.wav` por defecto) |
| `hfCache` | `~/.cache/huggingface/hub` |

### Medidas en este equipo (CPU, sin red)

| Motor | Texto | Audio | Tiempo total | Pico de memoria |
|---|---|---|---|---|
| Kokoro | 2 × 149 caracteres | 17,9 s | 10,6 s (4 s de carga) | 1,7 GB |
| Chatterbox | 31 caracteres | 2,3 s | 42 s (22 s de carga) | 6,9 GB |

Se midieron con los workers en un espacio de red vacío (`unshare -rn`), así que no descargan nada. Los tiempos de Chatterbox con un guion largo **no están medidos**.

### Cómo funciona

- `src/engines/python.rs` es un solo motor para los tres modelos. Lanza el Python del entorno existente con un worker de `src-tauri/workers/` (`comun.py` más el de cada modelo) que va **dentro del binario**: no hay archivos que instalar.
- El trabajo entra por stdin en una línea JSON. El progreso sale por stdout, una línea por aviso: cargando, parte N de M, guardando.
- `process.rs` tiene `run_watched`, con la misma cancelación por grupo que edge y Piper. Mantiene stdin abierto: si la app muere de golpe, el worker lo nota, borra su parcial y termina.
- `src/chunks.rs` parte el guion en fragmentos de 280 caracteres como máximo. Sin eso, Chatterbox corta a los 40 s y Kokoro a los 510 fonemas, sin avisar.
- `src/local.rs` resuelve y valida rutas, modelos y referencias.

### Decisiones

| Decisión | Motivo |
|---|---|
| `online` y `offline` siguen siendo edge-tts y Piper | Los ajustes guardados valen sin convertirlos (`unos_ajustes_antiguos_siguen_valiendo`) |
| Los modelos se abren por su ruta y no por su nombre, además de `HF_HUB_OFFLINE=1` y `TRANSFORMERS_OFFLINE=1` | Así las librerías ni siquiera consultan el Hub |
| La ventana no puede enviar rutas: pide cambiar una y Rust abre el diálogo | Mismo criterio que `edgeCliPath`. Lo que llegue en `settings_set` se ignora |
| Un Python solo vale si se llama `python*`, es ejecutable y está en un entorno con `pyvenv.cfg` | Ningún otro programa sirve como motor, ni escribiéndolo a mano en `settings.json` |
| Una referencia es un WAV de la carpeta configurada o el archivo elegido en el diálogo | La ventana no puede hacer que se lea otro archivo |
| Límite de tiempo: Kokoro 5 min + 0,2 s por carácter; Chatterbox 15 min + 3 s; MeloTTS 10 min + 0,5 s | Unas cinco veces lo medido o más; siempre se puede cancelar |
| Antes de cargar se exige memoria libre: 2, 6 y 3 GB | Evita que el sistema se quede sin memoria. La de MeloTTS es una estimación |
| Un solo trabajo a la vez y el proceso termina al acabar | Nunca hay dos modelos cargados desde la app. A cambio, cada audio paga la carga del modelo |
| El worker baja su prioridad (`nice` 10) | El escritorio sigue respondiendo |
| Rangos: `exaggeration` 0,25–1,5; `cfg_weight` 0–1; `temperature` 0,3–1,5 | Por defecto, los de `clonar.py`: 0,55, 0,4, 0,75 y `es` |
| 14 idiomas de los 23 de Chatterbox | Los demás piden paquetes adicionales o no están comprobados |
| Kokoro usa `es-419` | Igual que el worker de palitos-studio: es la voz publicada |
| La columna de ajustes pasa de 280/320 a 340 px y se desplaza por su cuenta | Con cinco motores ya no cabía; «Generar» queda siempre a la vista |
| No hay historial de audios | La app no lo tenía: solo conserva el último audio en la barra. No se ha añadido |

### Cambios en el contrato

- `EngineKind` añade `kokoro`, `chatterbox` y `melo`. `Voice` añade `kokoroVoice`. `voices_list` devuelve 15 voces.
- `engines_status` añade un `EngineStatus` por motor nuevo, `missingVoices` (voz → error) y `paths` (`{ key, path, custom, error }[]`).
- `synth_start` admite `input.clone`: `{ reference, exaggeration, cfgWeight, temperature, language }`.
- Evento nuevo: `{ type: "progress", stage: "loading"|"synthesizing"|"saving", current, total }`.
- `Settings` añade `kokoroVoice`, `clone`, y los de solo lectura `enginePaths` y `customReference`.
- Comandos nuevos: `references_list`, `reference_choose`, `engine_path_choose` y `engine_path_reset` (`{ key }`).
- Códigos de error nuevos: `REFERENCE_MISSING`, `OUT_OF_MEMORY` y `PATH_INVALID`.

### Comandos y resultados (2026-12-21)

| Comando | Resultado |
|---|---|
| `npm run check:types`, `npm run build` | Pasan |
| `npm test` | 50 pasan |
| `CAPTURAS=1 npx playwright test` | 50 pasan (34 funcionales y 16 de capturas), con axe en ambos temas |
| `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` | Sin avisos |
| `cargo test` | 74 pasan, 7 ignoradas |
| `cargo test --features custom-protocol --test ipc` | Pasa |
| `cargo test --test reales -- --ignored _de_verdad` | 3 pasan: Kokoro (8 s), Chatterbox (34 s) y cancelar Piper. Salida en carpeta temporal |
| `npx tauri build --debug --no-bundle` | Pasa |
| `tests/humo/humo.sh` | 4 «bien»; «Guardar como» sigue siendo manual |
| Binario real con Kokoro real (variante temporal del humo) | Genera el WAV y muestra «Cargando Kokoro-82M…». Siguiendo el PID del worker: desaparece al terminar, con `Esc`, al cerrar la app (SIGTERM) y si la app muere de golpe (SIGKILL). No quedan parciales. Una primera versión de esta prueba dio dos «FALLO» falsos porque `pgrep` se encontraba a sí mismo |
| `empaquetado/probar.sh` | 3 «bien» |
| Build en release, `makepkg` | **No ejecutado**: quedan unos 6 GB libres en `/` |

`cargo test` no carga modelos: usa un Python falso o los workers de verdad con los paquetes de mentira de `tests/fixtures/stubs/`, siempre con una carpeta personal temporal.

Copias de esta sesión, ignoradas por git: `*.s18a.bak` junto a `build.rs`, `capabilities/default.json`, `Cargo.toml`, `PKGBUILD`, `desktop/README.md` y este archivo.

### Verificación manual pendiente (s18a)

1. **Oír** Kokoro y Chatterbox: `cd desktop && npx tauri build --debug --no-bundle && "$CARGO_TARGET_DIR/debug/fravelz-tts-next"`. Comparar Chatterbox con `Chatterbox/outputs/hola_como_estas.wav`.
2. **Chatterbox con un guion de varios párrafos**: tiempo real, memoria, y si se notan las uniones entre fragmentos.
3. **Diálogos nativos**: «Elegir otro archivo…» y «Rutas de los motores… › Cambiar…». Los entornos `.venv` son carpetas ocultas; en el selector GTK se muestran con `Ctrl+H`.
4. **Aspecto** en la sesión real: capturas nuevas `desktop/capturas/{kokoro,chatterbox,rutas}-*.png`.
5. **MeloTTS**, si se quiere: crear un entorno con el paquete `melo` (instalarlo pide red y disco), elegirlo en «Rutas de los motores…» y probar una frase.
6. **Más voces de Kokoro**, si se quieren: descargar `voices/ef_dora.pt` o `voices/em_santa.pt` a la caché. La app las activa sola.

## Auditoría final (2026-12-17)

**Veredicto: FALTA, solo en verificación manual.** Todo lo que se puede ejecutar sin una persona en el escritorio, sin instalar paquetes y sin enviar texto a Microsoft está hecho y vuelve a pasar en esta auditoría. No queda código ni prueba automatizable pendiente. Para cerrar el plan faltan exactamente estos puntos (detalle y órdenes en «Verificación manual pendiente»):

1. Fase 0 y riesgo WebKitGTK: abrir la ventana en la sesión real de Sway con GPU, comprobar el foco y que «Sistema» siga al tema oscuro.
2. Fase 0 y 4: **oír** un MP3 y un WAV con salto (`se_oye_mp3_y_wav_con_salto`) y cambiar de auriculares mientras suena.
3. Fase 3: las 8 voces al 50, 100 y 200 % contra el servicio real (`edge_real_ocho_voces_a_tres_velocidades`). Contra el servidor local pasan las 24.
4. Fase 4: confirmar «Guardar como» en el diálogo GTK y comprobar «Abrir carpeta».
5. Fase 5.0: revisión humana de las capturas antes y después.
6. Fase 5.6: comprobar con Orca los anuncios de estado y error.
7. Fase 6: `makepkg -f` en release, instalar, desinstalar y una semana de uso; después `relevo.sh` (pasos 7 y 8 de la lista manual). No se ejecutó por la regla de disco (quedan 15 GB libres en `/`) y porque instalar exige `sudo`.

Recorrido del plan 02 punto por punto: fases 0 a 6 (4.2), contratos 1.4, defectos 1.5, comandos y errores 2.2, eventos 2.3, motores 2.4, audio 2.5, plugins 2.6, pruebas 4.3, scripts de npm, mejoras 5.0 a 5.6, riesgos 6.1 y empaquetado 6.3. Todo coincide con las tablas de abajo. Comprobado además en esta auditoría:

| Punto | Evidencia nueva |
|---|---|
| Códigos de error 2.2 | `error.rs` tiene los diez del plan y los tres añadidos |
| Dependencias del paquete (6.3, **[verificar]**) | `ldd` del binario debug: `libwebkit2gtk-4.1`, `libgtk-3`, `libsoup-3.0` (viene con webkit2gtk) y `libasound`; coinciden con `depends` del `PKGBUILD` |
| Regresión de párrafos (6.1) | `cargo test --test reales -- --ignored piper_lee_los_tres_parrafos` pasa con Piper real, salida en carpeta temporal |
| Cancelar Piper real | `cancelar_piper_de_verdad` pasa |
| CLI real de edge contra servidor local | `EDGE_PYTHON=desktop/.edge-venv/bin/python cargo test --test reales -- --ignored edge_contra_un_servidor_local` pasa (24 combinaciones y 3 fallos sin archivo). Sin `EDGE_PYTHON` la prueba se detiene a propósito |
| Scripts de npm (4.3) | `start`, `test`, `check:types`, `test:ui` y `package:linux` existen |
| Movimiento reducido (5.3) | Lo aplica `estilos.css` del kit (`prefers-reduced-motion`) |
| «Sistema» con escritorio oscuro | `GTK_THEME=Adwaita:dark tests/humo/humo.sh`: la ventana sale **oscura** con «Sistema» y los cuatro «bien». Con `OSCURO=1` (solo `settings.ini`, sin portal) sale clara, así que es un efecto del Sway sin portal y no un defecto del tema sin destello. Falta confirmarlo en la sesión real |
| Contraste de controles (5.2 y 5.6) | Calculado con la fórmula WCAG sobre `tokens.json`: todos los pares ≥ 3:1 (cifras en 5.6) |
| `tests/humo/humo.sh` | Pasa (4 «bien», «Guardar como» manual, salida 0). Ojo: `cargo test` recompila el binario sin `custom-protocol` y entonces carga `localhost` («Could not connect»); antes del humo hay que repetir `npx tauri build --debug --no-bundle` |

No hizo falta arreglar código en esta auditoría; solo se corrigió este archivo.

## Fase 0: resultados

| Punto del plan | Estado | Evidencia |
|---|---|---|
| `rodio` decodifica MP3 y WAV | Hecho | `tests/audio.rs`. El MP3 tiene el formato de edge (24 kHz, mono, 48 kbps) y sale de Piper con ffmpeg |
| `rodio` permite saltar | Hecho | Se compara lo que suena tras saltar con el audio completo: 0,0 ms de desfase en MP3 y WAV, a 0,5, 1,7 y 3 s |
| MP3 y WAV **suenan** | Manual | Todo se probó con una salida muda |
| Opciones de la CLI de edge | Hecho | Ver abajo |
| Piper con tres párrafos | Hecho | Salen completos con las dos voces |
| Ventana en Wayland | Parcial | Abre en un sway anidado sin pantalla, con `app_id` `fravelz-tts-next`. Falta la sesión real con GPU |
| Muestras de referencia | Hecho | `desktop/f0/` |

**Puerta de decisión: se puede seguir.** `rodio` sirve y Piper no pierde párrafos, así que no hacen falta `<audio>` ni unir líneas. Queda una condición: abrir la ventana en la sesión habitual antes de invertir en la interfaz.

**Piper**

- La sospecha del plan no se cumple. Con `--output_file`, Piper lee todo stdin antes de sintetizar. El guion completo dura lo mismo que la suma de sus párrafos: 11,8 s frente a 11,7 s con Dave y 24,7 s frente a 24,6 s con MLS.
- Las líneas sin puntuación final, como un título, se leen seguidas con la siguiente, sin pausa. También pasa en la app actual y no se ha cambiado.
- Admite `--length_scale`, así que la velocidad para Piper es posible. Es un trabajo opcional del plan y no se ha hecho.
- Con un modelo dañado aborta con la señal 6.

**edge-tts 7.3.1**

- Se usa `--file -` (stdin), `--voice`, `--rate=-20%`, `--write-media` y `--no-progress`.
- Crea el archivo antes de conectar: un fallo deja 0 bytes. Con texto vacío sale con código 0.
- Si la conexión se corta con el audio empezado, **sale con código 0 y el MP3 queda incompleto**. Ni la CLI ni la app pueden distinguirlo. La app actual tiene el mismo límite.

## Backend de las fases 2 a 4 (sesión anterior, comprobado en esta)

Rutas relativas a `desktop/src-tauri/`.

### Fase 2: corte local

| Punto | Estado | Evidencia |
|---|---|---|
| Catálogo de voces, con los mismos ID | Hecho | `voices.rs`; una prueba lo compara con `voices.py` |
| Rutas: mismas carpetas, `XDG_DATA_HOME` con respaldo, sin crear nada al consultar | Hecho | `paths.rs` |
| Nombre y slug iguales a Python | Hecho | `naming.rs`; valores esperados generados con el `_slug` original |
| Colisiones: sufijo `-2`, `-3`…, sin pisar | Hecho | `dos_audios_en_el_mismo_segundo_no_se_pisan` |
| `PiperEngine`: stdin, `LD_LIBRARY_PATH` solo en su proceso, `--espeak_data`, stderr drenado | Hecho | `piper_genera_un_wav…`, `llenar_stderr…` |
| Límite de 120 s, ampliado según la longitud | Hecho | `pasado_el_limite…`, `el_limite_crece…` |
| Sin red se genera un WAV | Hecho | Piper real ejecutado sin interfaz de red. La prueba escribe en una carpeta temporal, no en la habitual |
| Cancelar no deja procesos ni parciales | Hecho | Con ejecutables falsos, con uno que ignora SIGTERM y con Piper real (unos 40 ms) |
| Cerrar la app tampoco los deja | Hecho | Binario real: SIGTERM durante una síntesis, motor muerto y carpeta limpia |
| Interfaz mínima | Hecho | Ver «Interfaz de las fases 2 a 4» |

### Fase 3: corte en línea

| Punto | Estado | Evidencia |
|---|---|---|
| `EdgeCliEngine`, con búsqueda en ajustes, entorno propio y `PATH` | Hecho | `la_cli_se_busca_en…` |
| El guion no aparece en argumentos ni registros | Hecho | Entra por stdin; las pruebas revisan los argumentos |
| Entorno propio con versión fijada | Hecho | `scripts/install-edge.sh` y `desktop/requirements-edge.txt`; creado en `desktop/.edge-venv` (ignorado por git) y en `/tmp` |
| Clasificación de errores | Hecho | Con salidas reales de la CLI en `tests/fixtures/edge-stderr/` |
| Sin red aparece una salida hacia Piper | Hecho | `sin_red_ofrece_piper…`; usa el motor del trabajo, no el seleccionado |
| Entorno roto tras actualizar Python | Hecho | `un_entorno_python_roto_se_detecta` |
| 8 voces al 50, 100 y 200 % | **Manual** | Las 24 combinaciones pasan con la CLI real contra un servidor local. No se usó el servicio de Microsoft |

### Fase 4: audio y acciones

| Punto | Estado | Evidencia |
|---|---|---|
| Reproducir, pausar, reanudar, parar y saltar | Hecho | `tests/audio.rs` |
| Posición unas cinco veces por segundo | Hecho | Igual |
| Reabrir el dispositivo al reproducir y recuperarse si falla | Hecho con salida simulada | `si_el_dispositivo_falla…` |
| Reproducción automática al terminar | Hecho | `tests/ipc.rs` y binario real con salida nula |
| Guardar como: copia completa, conserva la fecha, no se vacía sobre sí misma | Hecho | `storage.rs` |
| Diálogo de guardar y abrir carpeta | Parcial / **manual** | Playwright comprueba que la interfaz llama a `output_save_as` y `output_open_folder` con el `outputId`. En el binario real (humo) el diálogo GTK abre en la carpeta de salida con el nombre propuesto; confirmarlo y «Abrir carpeta» quedan para el escritorio |
| Preferencias | Hecho | `settings.rs`, `tests/ipc.rs`; un archivo dañado equivale a los valores por defecto |
| La ventana solo puede usar los comandos propios | Hecho | `tests/ipc.rs` comprueba que se niegan `opener`, `dialog` y `store` |

### Contratos de la app actual (1.4)

| Contrato | Estado | Evidencia o diferencia |
|---|---|---|
| Salida en `~/Videos/recursos/tts/` | Hecho | `conserva_las_rutas_de_la_app_anterior` |
| Piper en `~/.local/share/fravelz-tts/piper/` | Hecho | Igual. Solo lectura |
| Fecha, hora y slug de hasta 40 caracteres, con respaldo `tts` | Hecho | `slug_igual_que_en_python`. Nuevo: sufijo si el nombre ya existe |
| MP3 en línea, WAV en local | Hecho | `tests/motores.rs` |
| Velocidad 50–200 % en pasos de 5, solo en edge | Hecho | `velocidad_en_el_formato_de_edge`. Con Piper se acepta y se ignora, como antes |
| `LD_LIBRARY_PATH` y `--espeak_data` de Piper | Hecho | `piper_genera_un_wav…` |
| Límite de 120 s en Piper | **Cambia** | 120 s es el mínimo; a partir de 1.200 caracteres crece. edge usa el mismo límite y antes no tenía |
| Reproduce al terminar | Hecho | `tests/ipc.rs` |

### Pruebas Rust que pide el plan (4.3)

| Nivel | Dónde |
|---|---|
| Unitario: velocidad, slug, colisiones, voces, rutas y errores | `engines/edge_cli.rs`, `service.rs`, `naming.rs`, `voices.rs`, `paths.rs` |
| Integración: ejecutables que terminan bien, fallan, tardan o llenan stderr | `tests/motores.rs` |

### Defectos del plan (1.5) que no se portaron

Cancelación, parciales, pista de red según el motor usado, `XDG_DATA_HOME` y código sin uso: resueltos. El aviso de Piper ya no se queda en pantalla: se deriva del motor elegido y de `engines_status` (`componentes.test.ts` › «cambiar a Local…» y Playwright › «sin Piper…»).

## Contrato para la interfaz

| Comando | Argumentos | Devuelve |
|---|---|---|
| `voices_list` | — | `{ id, label, gender, engine: "online"\|"offline", piperModel }[]` |
| `engines_status` | — | `{ online, offline: { available, version, error }, models: { [modelo]: boolean } }` |
| `synth_start` | `{ input: { text, voiceId, ratePercent }, events: Channel }` | `jobId` |
| `synth_cancel` | `{ jobId }` | — |
| `audio_play` | `{ outputId }` | — |
| `audio_pause`, `audio_resume`, `audio_stop` | — | — |
| `audio_seek` | `{ positionMs }` | — |
| `output_save_as` | `{ outputId }` | ruta o `null` |
| `output_open_folder` | — | — |
| `settings_get`, `settings_set` | —, `{ settings }` | `{ theme: "sistema"\|"claro"\|"oscuro", engine, ratePercent, onlineVoice, offlineVoice, edgeCliPath }` |

- El `Channel` recibe `{ type: "started", jobId }` y después uno de estos: `{ type: "finished", outputId, name, durationMs }`, `{ type: "failed", error }` o `{ type: "cancelled" }`.
- `audio://state` lleva `"playing"`, `"paused"`, `"stopped"` o `"ended"`. `audio://position` lleva `{ positionMs, durationMs }`. `audio://error` lleva un error.
- Los errores son `{ code, message, hint }`.
- Rust ya reproduce al terminar: **la interfaz no debe llamar a `audio_play` tras `finished`**.
- Saltar en pausa no reanuda. Reanudar un audio terminado lo repite.

## Fase 1: esqueleto

| Criterio (4.2) | Estado | Evidencia |
|---|---|---|
| Tauri + Vue 3 + TypeScript + Vite + Tailwind | Hecho | `desktop/package.json`, `vite.config.ts`, `src/main.ts`; Tailwind 4 vía `@tailwindcss/vite` |
| Tokens compartidos | Hecho | `src/styles/main.css` importa `@fravelz/vue/estilos.css` (tokens, fuentes Noto Sans / JetBrains Mono / Orbitron empaquetadas y tema de Tailwind del kit). Ningún hexadecimal en componentes (`grep -rn '#[0-9a-f]\{6\}' desktop/src` vacío) |
| Tema sin destello | Hecho | Plugin `temaSinDestello()` del kit (guion en `index.html` antes de montar) y ventana `visible: false` hasta estar lista |
| CSP sin orígenes remotos | Hecho | `tauri.conf.json`; `cargo test --features custom-protocol --test ipc` comprueba que el binario final sirve `script-src` con `sha256-` y sin `unsafe-inline` |
| `npm run check:types` pasa | Hecho | `vue-tsc --noEmit` sin errores (incluye `tests/`) |
| `npm test` pasa | Hecho | vitest: 37 pruebas en 3 archivos |
| La ventana abre en claro y oscuro | Hecho en navegador; WebKitGTK parcial | Playwright con `data-theme` claro y oscuro (axe en ambos). Binario real en Sway sin pantalla: abre con `app_id` `fravelz-tts-next`. Con «Sistema» y escritorio oscuro simulado (`OSCURO=1`, sin portal) WebKitGTK pinta claro: **verificar en la sesión real** |

## Interfaz de las fases 2 a 4

| Punto | Estado | Evidencia |
|---|---|---|
| Guion en el centro, ajustes agrupados a la derecha (≥ 840 px) | Hecho | `App.vue`; Playwright › «en ancho, guion a la izquierda…»; `capturas/inicio-*-960.png` |
| Barra de reproducción persistente | Hecho | `PlayerBar.vue` + `ui/BarraReproduccion.vue`; visible y desactivada sin audio (Playwright › «al terminar se activa el reproductor») |
| «Generar» pasa a «Cancelar» mientras trabaja | Hecho | `GenerateButton.vue`; vitest › GenerateButton; Playwright › «generar, ver el tiempo, cancelar» |
| Progreso indeterminado y tiempo transcurrido, sin cifra inventada | Hecho | `StatusMessage.vue` (`role="timer"` fuera del `role="status"`) |
| Cancelar no deja nada | Hecho | Backend (ver fase 2) + interfaz: cancelar antes de tener `jobId` se envía al llegar (vitest) |
| Guardar como / abrir carpeta | Hecho (interfaz) | Playwright comprueba los comandos y el aviso «Copia guardada · ruta»; un segundo `Ctrl+S` no abre otro diálogo (vitest) |
| Preferencias: tema, motor, velocidad y última voz de cada motor | Hecho | `stores/settings.ts`; vitest › settings; Playwright › «preferencias…» comprueba `settings_set`; humo comprueba `settings.json` real |
| Aviso de Piper ausente junto al motor, con la orden | Hecho | `InstallNotice.vue`; desaparece al volver a «En línea»; «Comprobar de nuevo» y recomprobación al recuperar el foco |
| El motor en línea indica que el texto va a Microsoft | Hecho | `EngineSelector.vue` |
| Sin red: salida hacia Piper | Hecho | Alerta con «Generar con el motor local»; usa el motor del trabajo; no se ofrece si Piper también falta (vitest y Playwright) |
| La interfaz no llama a `audio_play` tras `finished` | Hecho | vitest y Playwright lo comprueban |
| Interfaz sobre el binario real | Hecho | `tests/humo/humo.sh`: teclas reales en WebKitGTK; sin red no queda archivo, Piper deja el WAV, motor guardado, zoom |

## Fase 5: diseño y accesibilidad

### 5.0 Mejora frente a la app PySide6

Comparativa lado a lado: `desktop/capturas/comparativa-antes-despues-960.png` (antes: `antes-pyside-960.png`, capturada con la app actual en un Sway sin pantalla y HOME temporal; después: `audio-oscuro-960.png`).

| Área | Antes (PySide6) | Después | Estado |
|---|---|---|---|
| Espaciado | Márgenes sueltos de QSS | Escala 4/8/12/16/24/32 del kit; 8 entre etiqueta y control, 16 entre controles, 24 entre zonas | Hecho |
| Tokens | Paleta en `theme.py` | Solo tokens `--fondo`, `--superficie`, `--acento`… del kit, compartidos con las demás apps | Hecho |
| Tipografía | Sin escala | 12/14/16/20 px, pesos 400/500/600, Noto Sans + JetBrains Mono en tiempos y cifras tabulares; Orbitron solo en la marca | Hecho |
| Jerarquía | Cinco botones iguales en una fila; Play y Guardar activos sin audio | Un único botón principal; acciones del audio en la barra y desactivadas hasta tener audio | Hecho |
| Hover / focus / active / disabled | Parcial | Estados del kit en todos los controles; `cursor: not-allowed` con motivo visible (Generar, Velocidad con Piper) | Hecho |
| Responsive | Ventana fija 720 × 640 | 960 × 680, mínimo 420 × 520; tres disposiciones; sin desbordes de 420 a 1440 px | Hecho |
| Tema claro | No existía | Sistema / Claro / Oscuro | Hecho |
| Revisión humana de las capturas antes de retirar la app vieja | — | — | **Manual** |

### 5.5 Diseño adaptable

| Ancho | Plan | Hecho | Evidencia |
|---|---|---|---|
| ≥ 840 px | Guion a la izquierda, ajustes de 280 px | Igual; 320 px desde 1100 px | `capturas/*-960.png`, `*-1440.png` |
| 640–839 px | Una columna, ajustes en dos columnas | Igual | `capturas/*-720.png` |
| 420–639 px | Una columna, acciones secundarias en menú | Igual; «Generar» pegado abajo mientras quede alto | `capturas/*-420.png`; Playwright › «Esc con el menú abierto…» |

### 5.6 Accesibilidad

| Punto | Estado | Evidencia |
|---|---|---|
| Contraste ≥ 4,5:1 en texto y ≥ 3:1 en controles | Hecho | axe (`color-contrast`) sin fallos en claro y oscuro, con audio, con error y con motor local (Playwright › «axe sin fallos…» y «sin Piper también pasa axe»). Bordes de control, calculados en la auditoría final con la fórmula WCAG sobre `tokens.json` del kit: `--borde-control` frente a fondo, superficie, superficie hundida y elevada da 4,05 / 3,56 / 3,83 / 3,33 en oscuro y 3,49 / 3,72 / 3,24 / 3,39 en claro; `--acento` da 9,2–11,2 en oscuro y 5,0–5,8 en claro. Todos ≥ 3:1 |
| Todo el flujo sin ratón, en orden lógico | Hecho | Playwright › «Tab recorre el flujo en orden visual» (Guion → Motor → Voz → Velocidad → Generar → Pausar → Detener → Posición → Guardar como → Abrir carpeta) y atajos; humo con teclas reales llega a «Generar con el motor local» con Tab |
| Motor con radios nativos en `fieldset` y `legend` | Hecho | `GrupoOpciones` del kit; vitest › EngineSelector y Playwright comprueban `FIELDSET` y dos `radio` |
| Etiqueta visible en cada campo y `aria-label` en cada botón de icono | Hecho | `BotonIcono` exige `etiqueta`; vitest › BarraReproduccion; Playwright › «cada botón de icono tiene nombre…» |
| Estados con `role="status"` y errores con `role="alert"` | Hecho | `StatusMessage.vue` / `AvisoEstado`; Playwright › flujo y «un error de audio se muestra como alerta» |
| La posición del audio no se anuncia | Hecho | Playwright › «la posición del audio no se anuncia»; vitest comprueba que la barra no tiene `aria-live` |
| Barra de audio como rango con `aria-valuetext` legible | Hecho | «12 segundos de 1 minuto y 38 segundos» (vitest y Playwright); flechas ±5 s, Re/Av Pág ±15 s |
| Usable con zoom del 200 % | Hecho | Playwright a 480 × 340 (960 × 680 al 200 %) sin scroll horizontal y con todo alcanzable; humo: `Ctrl +` en WebKitGTK (`zoomHotkeysEnabled`) |

| Atajo (plan) | Implementado | Evidencia |
|---|---|---|
| `Ctrl+Enter` generar | Igual | Playwright › teclado |
| `Esc` cancelar | Igual; con el menú abierto solo cierra el menú | Playwright › teclado |
| `Ctrl+Espacio` reproducir/pausar | **`Ctrl+P`** (ver decisiones) | Playwright › teclado |
| `Ctrl+S` guardar como | Igual | Playwright › teclado |

## Fase 6: paquete y relevo (preparada, sin ejecutar)

| Punto | Estado | Evidencia |
|---|---|---|
| `PKGBUILD` | Hecho | `desktop/empaquetado/PKGBUILD` (plantilla del kit adaptada; respeta `CARGO_TARGET_DIR`). `makepkg --printsrcinfo` correcto |
| Contenido del paquete | Hecho (simulado) | `desktop/empaquetado/probar.sh` ejecuta `package()` con un binario falso: `/usr/bin/fravelz-tts-next`, `.desktop`, icono SVG y PNG, scripts de voces en `/usr/share/fravelz-tts-next/scripts/` (las pistas de la app ya apuntan ahí, `paths.rs`) |
| `.desktop` | Hecho | `fravelz-tts-next.desktop.in`: «Fravelz TTS (beta)», `StartupWMClass=fravelz-tts-next` (el `app_id` medido en el humo); `desktop-file-validate` sin errores |
| Icono | Hecho | `assets/fravelz-tts.svg` (navy y cian) y `src-tauri/icons/*.png` generados de él |
| Comando `fravelz-tts-next` | Hecho | `mainBinaryName` en `tauri.conf.json`; el paquete lo instala en `/usr/bin` |
| Sumas SHA-256 en `install-voices.sh` | Hecho | Calculadas sobre la instalación actual de Piper (solo lectura). Probado: coincide → sigue; no coincide → borra el archivo y sale con 1 |
| `install-edge.sh` instalado encuentra sus requisitos | Hecho | `probar.sh` (python simulado, sin red) |
| Relevo y vuelta atrás | Hecho (en HOME falso) | `desktop/empaquetado/relevo.sh` y `--revertir`; `probar.sh` comprueba que el `.desktop` vuelve idéntico |
| Documentación | Hecho | `desktop/README.md`; sección «App nueva (beta)» en `README.md` |
| Compilar el paquete (`makepkg -f`, release) | **Pendiente manual** | No se hizo por la regla de disco (release + bundle). La compilación debug con `npx tauri build --debug --no-bundle` sí pasa |
| Instalar, desinstalar, relevo y una semana de uso | **Manual** | Pasos exactos abajo |

## Decisiones

| Decisión | Motivo |
|---|---|
| Proyecto en `desktop/`, dentro del mismo repositorio | Es la propuesta del plan (2.7) |
| Versiones 2.x de Tauri y sus plugins | crates.io ya ofrece la 3.0 en alfa |
| Identificador `com.fravelz.tts` desde el principio | Cambiarlo en la fase 6 perdería las preferencias. El binario sí se llama `fravelz-tts-next` |
| Tres códigos de error nuevos: `ENGINE_FAILED`, `BUSY` y `OUTPUT_UNKNOWN` | Los del plan no cubrían un motor que falla por sí mismo, un segundo trabajo ni un audio borrado |
| El salto reabre el archivo en vez de usar `Player::try_seek` | Esa función espera al dispositivo y bloquearía el reproductor si deja de responder |
| `edgeCliPath` solo se cambia editando `settings.json` | Si no, la ventana podría elegir qué programa se ejecuta |
| La velocidad se ajusta en Rust a 50–200, en pasos de 5 | Es el contrato actual |
| Un audio que no se puede decodificar cuenta como fallo | Un motor puede salir con código 0 sin escribir nada útil |
| Errores `{ code, message, hint }`, en inglés | Es el contrato del plan 02. El índice (3.8) propone `{ codigo, mensaje, pista }` para el crate común; cambiarlo solo afecta a `error.rs` y a quien lo lea |
| Límite de tiempo según la longitud, también en edge | Un guion largo pasaba de 120 s en Piper, y una conexión colgada no debe esperar sin fin |
| **Kit `fravelz-ui` consumido por ruta** (`file:../../fravelz-ui/paquetes/{tokens,vue}`) | Regla de la sesión y tabla 1.4 de `KIT-ESTADO.md`. `resolve.dedupe` evita una segunda copia de Vue. No se ejecuta `npm ci`/`build` en el kit desde la app. Al etiquetar el kit, pasar a `.tgz` en `desktop/vendor/` |
| `fravelz-base` (crate) no se usa | `process.rs` sigue siendo propio; es candidato a moverse al módulo `proceso` del crate cuando exista |
| **Componentes locales pendientes de pasar al kit**: `ui/ControlRango.vue`, `ui/BarraReproduccion.vue`, `ui/MenuAcciones.vue`, e iconos `IconStop`, `IconSave`, `IconMore`, `IconWave` (`src/icons.ts`) | El kit 0.1 no los tiene (son de la «segunda ola», índice 3.6). Tienen las props del índice y nombres en español para sustituirlos sin tocar quien los usa |
| **`Ctrl+P` en lugar de `Ctrl+Espacio`** | `Ctrl+Espacio` es el interruptor de fcitx5 en este equipo; el plan permite cambiarlo en la fase 5 |
| **Cortes 640 / 840 / 1100 px** en vez de 560 / 840 | 640 y 1100 son los del kit (índice 3.1); 840 se añade como `--breakpoint-lateral` porque el guion y los ajustes no caben juntos antes |
| Mínimo de ventana 420 × 520, abre a 960 × 680 | Propuesta del plan (5.5) |
| Radios 8/12/16 y escala 12–28 del kit, no 6/10/14 del plan 02 | Unificación del índice (3.1) |
| Tokens con los nombres del kit (`--fondo`, `--superficie`, `--texto-suave`, `--borde-control`, `--acento`, `--sobre-acento`…), no los de 5.2 (`--bg`, `--surface`…); valores casi iguales (p. ej. `--borde-control` oscuro `#5a7390` frente a `#5b7a9c`, acento claro `#006f8a` frente a `#006a85`) | Unificación del índice (3.1): tokens compartidos por todas las apps. Contrastes comprobados en la auditoría final (ver 5.6) |
| Feature `custom-protocol` en `Cargo.toml` | La activa la CLI de Tauri; permite probar la CSP del binario final con `cargo test` |
| `PKGBUILD` (no `install.sh`) | Recomendación del índice (decisión 7) para TTS |
| El relevo deja la app vieja como `fravelz-tts-legacy` y `fravelz-tts` apunta a `/usr/bin/fravelz-tts-next` | Plan 4.2 (fase 6) y 6.3: el enlace y el `.desktop` locales ocultarían los del paquete. Renombrar el binario del paquete a `fravelz-tts` queda para la retirada final |
| Sin `composables/useSynthesis`, `usePlayer` ni `useShortcuts` (2.7, 2.8): su papel lo cumplen `stores/synthesis.ts`, `stores/player.ts` y `useAtajos` del kit (en `App.vue`) | La estructura de 2.7 es una propuesta; separar los stores en composables solo duplicaría estado. Registrado en la auditoría final |
| Sumas SHA-256 de las voces tomadas de la instalación actual | Son los archivos que ya funcionan; si Hugging Face cambia un modelo en `main`, el script se detiene en vez de instalar otro distinto |

## Comandos y resultados (2026-12-17)

Desde `desktop/` salvo que se indique. `CARGO_TARGET_DIR=~/Documentos/programacion/planes-migracion-tauri/.cargo-target-shared`.

| Comando | Resultado |
|---|---|
| `npm run check:types` (`vue-tsc --noEmit`) | Pasa, sin errores |
| `npm test` (vitest) | 37 pasan (3 archivos: `lib`, `stores`, `componentes`) |
| `npm run build` | Pasa |
| `CAPTURAS=1 npx playwright test` (`npm run test:ui` + capturas) | 37 pasan (25 funcionales en `app.spec.ts` + 12 de capturas) con `google-chrome-stable` |
| `npx playwright test` (auditoría final, sin capturas) | 25 pasan, 12 omitidas (las de capturas) |
| `cargo build` (en `src-tauri/`) | Pasa |
| `cargo test` | 51 pasan, 5 ignoradas (motores reales y sonido) |
| `cargo test --features custom-protocol --test ipc` | Pasa (CSP del binario final) |
| `cargo clippy --all-targets -- -D warnings` | Sin avisos |
| `cargo fmt --check` | Pasa |
| `npx tauri build --debug --no-bundle` | Pasa (binario debug en `$CARGO_TARGET_DIR/debug/fravelz-tts-next`) |
| `tests/humo/humo.sh`, `OSCURO=1 …` y `GTK_THEME=Adwaita:dark …` (este último en la auditoría final) | 4 «bien» y «Guardar como» manual (ver abajo). Salida de la app 0 |
| `desktop/empaquetado/probar.sh` | 3 «bien»: `package()`, `install-edge.sh` instalado, relevo y vuelta atrás |
| `cargo test --test reales -- --ignored` (Piper de tres párrafos, cancelar Piper, edge contra servidor local) | 3 pasan (auditoría final) |
| `npx tauri build` en release / `makepkg -f` | **No ejecutado** (regla de disco: quedan unos 15 GB libres en `/` al final de la sesión) |

Arreglos de esta sesión en lo heredado: `tests/ipc.rs` fallaba desde que la fase 1 puso `devUrl` (en debug Tauri lee `dist/` sin CSP); ahora comprueba la CSP con `custom-protocol` y acepta su ausencia solo en desarrollo. `humo.sh` buscaba el binario en `src-tauri/target` en vez de `$CARGO_TARGET_DIR`, y su paso de «Guardar como» no podía confirmar el selector GTK con wtype.

## Verificación manual pendiente

Los comandos parten de la raíz del worktree.

1. **Ventana en la sesión real** (Sway con GPU): sin parpadeo ni ventana en blanco; si falla, `WEBKIT_DISABLE_DMABUF_RENDERER=1`. Comprobar el foco al abrir (el cursor en el guion) y que **«Sistema» sigue al tema oscuro del escritorio**; en el Sway sin pantalla y sin portal no lo hace, pero con `GTK_THEME=Adwaita:dark` sí (auditoría final). Si tampoco en la real, elegir «Oscuro» (se guarda) y anotarlo para el kit.
   ```bash
   (cd desktop && npx tauri build --debug --no-bundle)
   PATH="$PWD/desktop/.edge-venv/bin:$PATH" "$CARGO_TARGET_DIR/debug/fravelz-tts-next"
   ```
2. **Sonido**: un MP3 y un WAV, cada uno con un salto atrás. `(cd desktop/src-tauri && cargo test --test reales -- --ignored --nocapture se_oye)`
3. **Voces en línea reales** (envía 24 frases a Microsoft): `(export PATH="$PWD/desktop/.edge-venv/bin:$PATH"; cd desktop/src-tauri && cargo test --test reales -- --ignored --nocapture edge_real)`
4. **Diálogo «Guardar como»** (confirmar y comprobar la copia), **«Abrir carpeta»** y **cambio de auriculares mientras suena**.
5. **Aspecto**: revisar `desktop/capturas/comparativa-antes-despues-960.png` y las capturas de 420–1440 px en ambos temas; la fase 5.0 se cierra con esa revisión humana.
6. **Lector de pantalla** (Orca): que anuncie «Generando…», «Audio listo» y los errores, y no la posición.
7. **Paquete** (fase 6):
   ```bash
   cd desktop/empaquetado && ./probar.sh && makepkg -f      # release; necesita disco
   sudo pacman -U fravelz-tts-next-0.1.0-1-x86_64.pkg.tar.zst
   bash /usr/share/fravelz-tts-next/scripts/install-edge.sh   # entorno definitivo de edge-tts
   fravelz-tts-next                                          # y desde el menú: «Fravelz TTS (beta)»
   swaymsg -t get_tree | grep '"app_id": "fravelz-tts-next"'
   sudo pacman -R fravelz-tts-next                           # desinstala limpio; conserva datos
   ```
8. **Relevo, tras una semana de uso sin abrir la app anterior**: `bash desktop/empaquetado/relevo.sh`. Vuelta atrás: `bash desktop/empaquetado/relevo.sh --revertir`.

## Para después

- Pasar `ControlRango`, `BarraReproduccion`, `MenuAcciones` y los cuatro iconos al kit cuando Jarvis los necesite (regla de las dos apps) y sustituirlos aquí.
- Retirada final: renombrar paquete y binario a `fravelz-tts`, quitar `scripts/install.sh`, `scripts/fravelz-tts`, `.venv` y el código Python, y la prueba que compara `voices.rs` y `slugs.json` con Python.
- Velocidad para Piper con `--length_scale` (trabajo opcional del plan).
- Copias `.bak` de esta sesión junto a: `.gitignore`, `README.md`, `scripts/install-voices.sh`, `scripts/install-edge.sh`, `desktop/package.json`, `desktop/package-lock.json`, `desktop/src-tauri/Cargo.toml` (ignoradas por git).
