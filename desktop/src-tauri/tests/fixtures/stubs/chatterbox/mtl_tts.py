import torch
from os.path import isfile


class ChatterboxMultilingualTTS:
    sr = 24000

    @classmethod
    def from_local(cls, directory, device):
        assert isfile(f"{directory}/s3gen.pt") and device == "cpu"
        return cls()

    def prepare_conditionals(self, path, exaggeration):
        assert isfile(path)
        self.exaggeration = exaggeration

    def generate(self, text, language_id, exaggeration, cfg_weight, temperature):
        assert (language_id, exaggeration, cfg_weight, temperature) == ("es", 0.55, 0.4, 0.75)
        assert self.exaggeration == exaggeration
        return torch.speech(text, self.sr)
