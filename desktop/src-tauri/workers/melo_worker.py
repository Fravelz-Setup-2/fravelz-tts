

def load(job):
    """MeloTTS-Spanish. Escrito según la API publicada de `melo.api`: en este
    equipo no hay ningún entorno con ese paquete para probarlo de verdad."""
    from melo.api import TTS

    model = TTS(
        language="ES",
        device=device(),
        config_path=os.path.join(job["model"], "config.json"),
        ckpt_path=os.path.join(job["model"], "checkpoint.pth"),
    )
    speaker = model.hps.data.spk2id["ES"]

    def speak(text):
        # Sin ruta de salida devuelve las muestras.
        yield model.tts_to_file(text, speaker, None, speed=job["speed"], quiet=True)

    return model.hps.data.sampling_rate, speak


main("melo", "melotts", load)
