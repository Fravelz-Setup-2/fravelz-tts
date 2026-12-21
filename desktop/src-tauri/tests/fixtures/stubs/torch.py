"""Lo poco de torch que usan los workers, sin cargar ningún modelo."""

import array


class Tensor(list):
    def _same(self):
        return self

    detach = cpu = flatten = float = numpy = _same

    def clamp(self, low, high):
        return Tensor(min(max(x, low), high) for x in self)

    def mul(self, factor):
        return Tensor(x * factor for x in self)

    def short(self):
        return Tensor(int(x) for x in self)

    def tobytes(self):
        return array.array("h", self).tobytes()


as_tensor = Tensor


class cuda:
    @staticmethod
    def is_available():
        return False


def speech(text, rate):
    """Una décima de segundo por palabra, a un volumen que se sale de rango."""
    if "MEMORIA" in text:
        raise RuntimeError("DefaultCPUAllocator: can't allocate memory: you tried to allocate 9 bytes")
    if "COLGADO" in text:
        import time

        time.sleep(300)
    print("ruido de una librería en stdout")
    return Tensor([0.5, -2.0] * (rate // 20 * len(text.split())))
