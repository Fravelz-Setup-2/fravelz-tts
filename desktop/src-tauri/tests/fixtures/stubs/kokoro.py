from os.path import basename, isfile

import torch


class KModel:
    def __init__(self, repo_id, config, model):
        assert isfile(config) and isfile(model)

    def to(self, device):
        assert device == "cpu"
        return self

    def eval(self):
        return self


class Result:
    def __init__(self, audio):
        self.audio = audio


class KPipeline:
    def __init__(self, lang_code, repo_id, model):
        assert lang_code == "e" and isinstance(model, KModel)

    def __call__(self, text, voice, speed):
        assert self.g2p.language == "es-419"
        assert isfile(voice) and basename(voice) == "em_alex.pt"
        if any(c.isalnum() for c in text):
            yield Result(torch.speech(text, int(24000 / speed)))
        yield Result(None)
