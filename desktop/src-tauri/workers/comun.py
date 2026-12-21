"""Parte común de los workers de voz local. No se ejecuta sola.

Rust pega este archivo delante de cada `*_worker.py` y lo lanza con el Python
del entorno que ya tiene el modelo: `python -I -B -u -X utf8 -c <código> MODO`.
Con `probe` solo dice si el paquete está instalado. Con `run` recibe el trabajo
por stdin (una línea JSON) y avisa del progreso por stdout (una línea por aviso).
Los modelos se abren por su ruta: ningún worker descarga nada.
"""

import json
import os
import sys
import threading
import wave


def pcm16(audio):
    """Tensor o matriz de -1 a 1 en los bytes de un WAV de 16 bits."""
    import torch

    audio = torch.as_tensor(audio).detach().cpu().flatten().float()
    return audio.clamp(-1, 1).mul(32767).short().numpy().tobytes()


def device():
    import torch

    return "cuda" if torch.cuda.is_available() else "cpu"


def watch_parent(out):
    """La app mantiene stdin abierto mientras espera. Si se cierra, la app ha
    muerto: este proceso no debe seguir ocupando memoria."""
    while os.read(0, 4096):
        pass
    try:
        os.unlink(out)
    except OSError:
        pass
    os._exit(1)


def error_kind(error):
    text = str(error).lower()
    if isinstance(error, MemoryError) or "allocate memory" in text or "out of memory" in text:
        return "memory"
    if isinstance(error, ImportError):
        return "module"
    return "other"


def run(load, report):
    job = json.loads(sys.stdin.readline())
    threading.Thread(target=watch_parent, args=(job["out"],), daemon=True).start()
    # El escritorio va primero: el modelo usa todos los núcleos.
    os.nice(10)

    report(stage="loading")
    rate, speak = load(job)
    chunks = job["chunks"]
    spoken = False
    with wave.open(job["out"], "wb") as wav:
        wav.setnchannels(1)
        wav.setsampwidth(2)
        wav.setframerate(rate)
        for index, chunk in enumerate(chunks):
            report(stage="synthesizing", current=index + 1, total=len(chunks))
            for audio in speak(chunk["text"]):
                data = pcm16(audio)
                spoken = spoken or bool(data)
                wav.writeframes(data)
            wav.writeframes(bytes(2 * (rate * chunk["pauseMs"] // 1000)))
        report(stage="saving")
    if not spoken:
        raise ValueError("el guion no tiene texto que se pueda leer")


def main(module, distribution, load):
    if sys.argv[1:] == ["probe"]:
        from importlib import metadata, util

        if util.find_spec(module) is None:
            sys.exit(f"No module named '{module}'")
        print(metadata.version(distribution))
        return

    # Las librerías también escriben en stdout: se manda a stderr y el canal
    # original queda solo para los avisos.
    channel = os.fdopen(os.dup(1), "w", encoding="utf-8")
    os.dup2(2, 1)

    def report(**event):
        channel.write(json.dumps(event, ensure_ascii=False) + "\n")
        channel.flush()

    try:
        run(load, report)
    except Exception as error:
        import traceback

        traceback.print_exc()
        report(error=error_kind(error), message=f"{type(error).__name__}: {error}")
        sys.exit(1)
