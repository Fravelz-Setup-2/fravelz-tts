

def load(job):
    """Chatterbox Multilingual: clona la voz del audio de referencia."""
    from chatterbox.mtl_tts import ChatterboxMultilingualTTS

    # `from_local` y no `from_pretrained`: así no consulta el Hub.
    model = ChatterboxMultilingualTTS.from_local(job["model"], device())
    # La voz se analiza una vez y sirve para todos los fragmentos.
    model.prepare_conditionals(job["reference"], exaggeration=job["exaggeration"])

    def speak(text):
        yield model.generate(
            text,
            language_id=job["language"],
            exaggeration=job["exaggeration"],
            cfg_weight=job["cfgWeight"],
            temperature=job["temperature"],
        )

    return model.sr, speak


main("chatterbox", "chatterbox-tts", load)
