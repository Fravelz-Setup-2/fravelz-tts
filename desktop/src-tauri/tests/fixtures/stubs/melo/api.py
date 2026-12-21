import torch
from os.path import isfile


class HParams:
    sampling_rate = 44100
    spk2id = {"ES": 0}


class TTS:
    def __init__(self, language, device, config_path, ckpt_path):
        assert language == "ES" and isfile(config_path) and isfile(ckpt_path)
        self.hps = type("Hps", (), {"data": HParams})

    def tts_to_file(self, text, speaker_id, output_path=None, speed=1.0, quiet=False):
        assert speaker_id == 0 and output_path is None and quiet
        return torch.speech(text, 44100)
