// Sound: one mono stream to the default output, fed from a bounded ring buffer.
//
// The owner thread adds samples to the ring and SDL's audio thread takes them out in `feed`. Each
// side writes only its own position, and publishes it after it has touched the samples, so the ring
// needs no lock and a push never waits for the audio thread.
#include "tb_internal.h"
#include <stdatomic.h>
#include <stdlib.h>
#include <string.h>

#define RING_SECONDS 2u     // more than this ahead would be noticeable latency, not safety
#define SILENCE_SAMPLES 512
// What the device takes at once. SDL's own choice is 1024 at 48 kHz, which is 21 ms of delay.
#define BLOCK_SAMPLES "256"

// Touched by the owner thread only, and by `feed` while the stream exists.
static SDL_AudioStream *stream = NULL;
static float *ring = NULL;
static size_t ring_samples = 0;
// Sound was asked for, but there is no device. Samples are dropped, so that the game runs on.
static bool silent = false;

// Samples ever written and ever taken. Their difference is what is queued; the position in the ring
// is the remainder by its size. 64 bits don't wrap within the life of a process.
static _Atomic uint64_t written = 0;
static _Atomic uint64_t taken = 0;
static _Atomic uint64_t underruns = 0;

// Whether the last block played samples to its end. Used by `feed` only.
static bool playing = false;

// Runs on SDL's audio thread, with the stream's lock held, before each block: `needed_bytes` are
// missing for it. Takes them from the ring and fills up with silence. One gap in the sound counts as
// one underrun, however many blocks it lasts; before the first sample there is nothing to interrupt.
static void SDLCALL feed(void *unused, SDL_AudioStream *to, int needed_bytes, int total_bytes) {
    (void)unused;
    (void)total_bytes;
    if (needed_bytes <= 0) return;
    size_t needed = ((size_t)needed_bytes + sizeof(float) - 1) / sizeof(float);
    uint64_t from = atomic_load_explicit(&taken, memory_order_relaxed);
    uint64_t end = atomic_load_explicit(&written, memory_order_acquire);
    size_t play = SDL_min(needed, (size_t)(end - from));

    for (size_t done = 0; done < play;) {
        size_t at = (size_t)((from + done) % ring_samples);
        size_t run = SDL_min(play - done, ring_samples - at);
        // This copies. It fails only if memory runs out, and then the device plays silence.
        SDL_PutAudioStreamData(to, ring + at, (int)(run * sizeof(float)));
        done += run;
    }
    atomic_store_explicit(&taken, from + play, memory_order_release);

    static const float silence[SILENCE_SAMPLES] = { 0 };
    for (size_t left = needed - play; left > 0;) {
        size_t run = SDL_min(left, (size_t)SILENCE_SAMPLES);
        SDL_PutAudioStreamData(to, silence, (int)(run * sizeof(float)));
        left -= run;
    }

    if (play > 0) playing = true;
    if (play < needed && playing) {
        atomic_fetch_add_explicit(&underruns, 1, memory_order_relaxed);
        playing = false;
    }
}

// No device is not an error: a computer without speakers can still run the game.
static int32_t go_on_silently(const char *what) {
    tb_log("no sound, %s: %s", what, SDL_GetError());
    tb_audio_shutdown();
    silent = true;
    return TB_OK;
}

int32_t tb_audio_init(uint32_t rate) {
    ring_samples = (size_t)rate * RING_SECONDS;
    ring = calloc(ring_samples, sizeof *ring);
    if (ring == NULL) {
        tb_log("audio: out of memory");
        return TB_ERR_LIMIT;
    }
    if (!SDL_InitSubSystem(SDL_INIT_AUDIO)) return go_on_silently("starting SDL's audio");
    SDL_SetHint(SDL_HINT_AUDIO_DEVICE_SAMPLE_FRAMES, BLOCK_SAMPLES);
    const SDL_AudioSpec spec = { SDL_AUDIO_F32, 1, (int)rate };
    stream = SDL_OpenAudioDeviceStream(SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK, &spec, feed, NULL);
    if (stream == NULL || !SDL_ResumeAudioStreamDevice(stream)) {
        int32_t result = go_on_silently("opening the audio output");
        SDL_QuitSubSystem(SDL_INIT_AUDIO);
        return result;
    }
    return TB_OK;
}

// Also called when audio was never opened. SDL_Quit in platform.c ends the audio subsystem.
void tb_audio_shutdown(void) {
    // Closes the device as well, after which `feed` is not running and never runs again.
    SDL_DestroyAudioStream(stream);
    stream = NULL;
    free(ring);
    ring = NULL;
    silent = false;
}

// Queues all of `samples` or nothing: TB_ERR_LIMIT if they don't fit in the two seconds of the queue.
// Without a device, takes and drops any number.
int32_t tb_audio_write(const float *samples, size_t count) {
    if (silent) return TB_OK;
    if (stream == NULL) return TB_ERR_STATE;
    uint64_t end = atomic_load_explicit(&written, memory_order_relaxed);
    uint64_t from = atomic_load_explicit(&taken, memory_order_acquire);
    if (count > ring_samples - (size_t)(end - from)) return TB_ERR_LIMIT;
    if (count == 0) return TB_OK;

    size_t at = (size_t)(end % ring_samples);
    for (size_t i = 0; i < count; i++) {
        float sample = samples[i];
        uint32_t bits;
        memcpy(&bits, &sample, sizeof bits); // the bits tell even in a build with -ffast-math
        if ((bits & 0x7f800000u) == 0x7f800000u) sample = 0.0f;
        ring[at] = SDL_clamp(sample, -1.0f, 1.0f);
        at = at + 1 == ring_samples ? 0 : at + 1;
    }
    atomic_store_explicit(&written, end + count, memory_order_release);
    return TB_OK;
}

int32_t tb_audio_pending(void) {
    if (silent) return 0;
    if (stream == NULL) return TB_ERR_STATE;
    uint64_t end = atomic_load_explicit(&written, memory_order_relaxed);
    return (int32_t)(end - atomic_load_explicit(&taken, memory_order_acquire));
}

uint64_t tb_audio_underrun_count(void) {
    return atomic_load_explicit(&underruns, memory_order_relaxed);
}
