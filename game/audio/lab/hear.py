"""What the ear would make of a recording, as numbers."""
import subprocess
import wave

import numpy as np

# The lowest power that `level` tells from silence.
FLOOR = 1e-12


def read(path):
    """The samples of any recording as one channel, and their rate. WAV needs nothing, and the rest needs ffmpeg."""
    if str(path).endswith(".wav"):
        with wave.open(str(path)) as file:
            rate, width, channels = file.getframerate(), file.getsampwidth(), file.getnchannels()
            data = file.readframes(file.getnframes())
        if width == 2:
            return np.frombuffer(data, "<i2").reshape(-1, channels).mean(1) / 32768, rate
    rate = 48000
    command = ["ffmpeg", "-v", "error", "-i", str(path), "-f", "f32le", "-ac", "1", "-ar", str(rate), "-"]
    data = subprocess.run(command, check=True, capture_output=True, stdin=subprocess.DEVNULL).stdout
    return np.frombuffer(data, "<f4").astype(float), rate


def frames(sound, size, step):
    count = max(0, (len(sound) - size) // step + 1)
    return np.lib.stride_tricks.sliding_window_view(sound, size)[::step][:count]


def spectrogram(sound, rate, size=4096, step=1024):
    """Times, frequencies, and the power in each bin, so that a sine of amplitude 1 has 0.5 around its peak."""
    window = np.hanning(size)
    cut = frames(sound, size, step)
    power = np.abs(np.fft.rfft(cut * window, axis=1)) ** 2 * 2 / (window.sum() ** 2)
    return (np.arange(len(cut)) * step + size / 2) / rate, np.fft.rfftfreq(size, 1 / rate), power


def density(sound, rate, size=8192):
    """Mean power per Hz, by Welch's method."""
    window = np.hanning(size)
    cut = frames(sound, size, size // 2)
    power = (np.abs(np.fft.rfft(cut * window, axis=1)) ** 2).mean(0) * 2 / (rate * (window**2).sum())
    return np.fft.rfftfreq(size, 1 / rate), power


def a_weight(frequency):
    """The A curve of IEC 61672 as a factor on power."""
    f2 = np.asarray(frequency, float) ** 2
    gain = 12194.0**2 * f2**2 / (
        (f2 + 20.6**2) * np.sqrt((f2 + 107.7**2) * (f2 + 737.9**2)) * (f2 + 12194.0**2) + 1e-9)
    return (gain * 10 ** (2.0 / 20)) ** 2


def level(power):
    return 10 * np.log10(np.maximum(power, FLOOR))


def loudness(sound, rate, seconds=0.1):
    """Times, plain and A-weighted level in dB, for each stretch of the given length. A full square wave has 0 dB."""
    size = int(rate * seconds)
    cut = frames(sound, size, size // 2)
    spectrum = np.abs(np.fft.rfft(cut * np.hanning(size), axis=1)) ** 2
    share = (spectrum * a_weight(np.fft.rfftfreq(size, 1 / rate))).sum(1) / np.maximum(spectrum.sum(1), 1e-30)
    plain = (cut**2).mean(1)
    return (np.arange(len(cut)) * size / 2 + size / 2) / rate, level(plain), level(plain * share)


THIRDS = 1000 * 2.0 ** (np.arange(-15, 13) / 3)


def thirds(sound, rate):
    """The level in each third of an octave from 31 Hz to 16 kHz."""
    frequency, power = density(sound, rate, 16384)
    width = frequency[1]
    return np.array([level(power[(frequency >= f * 2 ** (-1 / 6)) & (frequency < f * 2 ** (1 / 6))].sum() * width) for f in THIRDS])
