// When the Windows equalizer route looks at the outputs, and what it does
// about what it finds. Nothing here calls Windows, so windows_test.cpp can
// run it against made-up processes, outputs and time (milliseconds).
#pragma once
#include <algorithm>
#include <cstdint>
#include <map>
#include <string>
#include <utility>
#include <vector>
namespace plan {
// A peek asks the known sessions whether they play (0.03 ms each, measured),
// a check asks for the current outputs (3 ms), and a scan lists every process
// and audio session (7 ms or more).
constexpr uint64_t PEEK = 50, CHECK = 250, SCAN_FAST = 250, SCAN_SLOW = 2000;
constexpr uint64_t FAST_FOR = 5000, SINK_EVERY = 5000;

struct Clock {
    uint64_t next_peek = 0, next_check = 0, next_scan = 0, next_sink = 0, fast_until = 0, last_look = 0;
    bool playing = false, heard = false, looked = false;
    std::wstring system, target;
    void force() { next_check = next_scan = 0; }
    void hurry(uint64_t now) { fast_until = now + FAST_FOR; }
    // Whether to ask Soloist's known sessions if one started or stopped.
    bool peek_due(uint64_t now) {
        if (!playing || now < next_peek) return false;
        next_peek = now + PEEK;
        return true;
    }
    // Starting to play, or being heard for the first time, looks at once. So
    // does a session created on an output, though never more often than a
    // fast scan, whatever other programs do and even if the look fails.
    bool check_due(uint64_t now, bool plays, bool sounds, bool created) {
        if (plays && (!playing || (sounds && !heard))) { force(); hurry(now); }
        playing = plays;
        heard = sounds;
        if (plays && created && (!looked || now >= last_look + SCAN_FAST)) {
            force();
            last_look = now;
            looked = true;
        }
        if (now < next_check) return false;
        next_check = now + CHECK;
        return true;
    }
    bool scan_due(uint64_t now, const std::wstring &new_system, const std::wstring &new_target) {
        if (system != new_system || target != new_target) {
            system = new_system;
            target = new_target;
            next_sink = 0;
            hurry(now);
        } else if (now < next_scan) return false;
        last_look = now;
        looked = true;
        return true;
    }
    // Whether to look for a silent output again: listing the outputs and
    // programs is not worth doing at every scan, found or not.
    bool sink_due(uint64_t now, bool lost) {
        if (now < next_sink && !lost) return false;
        next_sink = now + SINK_EVERY;
        return true;
    }
    // `on`: the copy is playing. `silent`: neither it nor Soloist is heard,
    // which the guard below bounds.
    void scanned(uint64_t now, bool on, bool silent) {
        next_scan = now + (!on && (silent || now < fast_until) ? SCAN_FAST : SCAN_SLOW);
    }
};

// Keeps a route that does not work from being tried over and over, and
// Soloist from being left on the silent output while nothing else plays.
struct Guard {
    uint64_t blocked_until = 0, silent_since = 0, last_fault = 0;
    bool silent = false, faulted = false, stalled_before = false;
    bool blocked(uint64_t now) const { return now < blocked_until; }
    // One fault is a device that went away; a second soon after is one that
    // opens and then refuses to play.
    void fault(uint64_t now) {
        if (faulted && now - last_fault < 5000) blocked_until = now + 10000;
        faulted = true;
        last_fault = now;
    }
    void sounding() { silent = false; }
    void routed() { silent = stalled_before = false; }
    // Soloist plays on the silent output without a copy. True when that has
    // lasted too long and it must have its ordinary output back.
    bool stalled(uint64_t now) {
        if (!silent) { silent = true; silent_since = now; }
        if (now - silent_since < 3000) return false;
        blocked_until = now + (stalled_before ? 600000 : 30000);
        stalled_before = true;
        silent = false;
        return true;
    }
};

// Whether Soloist plays on an output that is heard.
enum class Presence { Absent, Playing, Unknown };
inline Presence either(Presence a, Presence b) {
    if (a == Presence::Unknown || b == Presence::Unknown) return Presence::Unknown;
    return a == Presence::Playing || b == Presence::Playing ? Presence::Playing : Presence::Absent;
}

enum class Step {
    Wait,  // Windows only moves a process that has played; nothing to do yet.
    Plain, // Soloist plays by itself on the chosen output.
    Move,  // It goes to the silent output, and is still heard meanwhile.
    Route, // It is on the silent output only, so the copy may play.
};
inline Step step(bool heard, bool sink, bool blocked, Presence audible, bool copy_ready) {
    if (!heard) return Step::Wait;
    if (!sink || blocked || audible == Presence::Unknown || !copy_ready) return Step::Plain;
    return audible == Presence::Playing ? Step::Move : Step::Route;
}

// Which output each process was given, empty for the system default. Windows
// reuses process ids, so an entry counts only for the process born then.
struct Placed { uint64_t born; std::wstring output; };
using Placements = std::map<uint32_t, Placed>;
using Tree = std::map<uint32_t, uint64_t>;
inline bool placed(const Placements &all, uint32_t pid, uint64_t born, const std::wstring &output) {
    auto found = all.find(pid);
    return found != all.end() && found->second.born == born && found->second.output == output;
}

// The root and its descendants with their creation times. A parent id that
// was reused names a younger process, which cannot have started this child.
// Zero is an unknown time.
template <class Born>
Tree grow(uint32_t root, const std::vector<std::pair<uint32_t, uint32_t>> &links, Born born) {
    Tree tree{{root, born(root)}};
    for (bool grew = true; grew;) {
        grew = false;
        for (auto [pid, parent] : links) {
            auto above = tree.find(parent);
            if (above == tree.end() || !above->second || tree.count(pid)) continue;
            uint64_t time = born(pid);
            if (time && time >= above->second) { tree.emplace(pid, time); grew = true; }
        }
    }
    return tree;
}
}
