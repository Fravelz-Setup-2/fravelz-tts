

def load(job):
    """Kokoro-82M: voces fijas en español a 24 kHz."""
    from kokoro import KModel, KPipeline
    from misaki import espeak

    repo = "hexgrad/Kokoro-82M"
    model = KModel(
        repo_id=repo,
        config=os.path.join(job["model"], "config.json"),
        model=os.path.join(job["model"], "kokoro-v1_0.pth"),
    )
    pipeline = KPipeline(lang_code="e", repo_id=repo, model=model.to(device()).eval())
    # Kokoro trae el español de España; con es-419 la voz sesea, como la de los canales.
    pipeline.g2p = espeak.EspeakG2P(language="es-419")

    def speak(text):
        # Con la ruta del `.pt`, y no el nombre de la voz, no consulta el Hub.
        for result in pipeline(text, voice=job["voice"], speed=job["speed"]):
            if result.audio is not None:
                yield result.audio

    return 24000, speak


main("kokoro", "kokoro", load)
