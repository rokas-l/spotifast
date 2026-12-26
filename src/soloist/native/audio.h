// The native adapters own the OS objects. Rust owns DSP and visualizer state.
// No callback retains its buffer. Only control() runs on audio callbacks;
// process() and event() run on the dedicated worker, never on the UI thread.
#pragma once
#include <cstddef>
#include <cstdint>
using Control = uint32_t (*)(void *); // bit 0: stop; bit 1: playing
using Process = void (*)(void *, float *, size_t, uint32_t);
// 1: routed, 2: reset, 3: failure, 4 and 5: Windows equalizer route on, off
using Event = void (*)(void *, uint32_t);
extern "C" int spotifast_soloist_audio(uint32_t, void *, Control, Process, Event);
// Windows only. The endpoint id Soloist is heard on, as UTF-16; empty for the
// system default. Copied before returning, from any thread.
extern "C" void spotifast_soloist_output(const uint16_t *, size_t);
// Windows only. Gives this Soloist the system default output, which an
// earlier run may have left on the silent one. False: it has not played yet,
// so Windows would not have it; ask again later.
extern "C" bool spotifast_soloist_release(uint32_t);
