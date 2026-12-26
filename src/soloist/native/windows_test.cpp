// Checks the Windows route's decisions on made-up outputs, processes and
// time. Only Rust's tests call it, so the linker leaves this out of the app.
// It moves no process, opens no stream and changes no setting.
#define SPOTIFAST_SOLOIST_SELFTEST
#include "windows.cpp"
#define EXPECT(what) do { if (!(what)) return __LINE__; } while (0)
namespace {
using plan::Presence;
using plan::Step;
const std::wstring SPEAKERS = L"speakers", HEADPHONES = L"headphones", CABLE = L"cable", INPUT = L"input";

// Runs the clock as the capture loop does, every 10 ms, and counts scans.
struct Loop {
    plan::Clock clock;
    uint64_t now = 1000000;
    bool on = false, silent = false, heard = true;
    std::wstring target = SPEAKERS;
    int peeks = 0, checks = 0, scans = 0;
    bool pass(bool playing = true, bool created = false, bool changed = false) {
        now += 10;
        if (clock.peek_due(now)) { peeks++; if (changed) clock.force(); }
        if (!clock.check_due(now, playing, heard, created) || !playing) return false;
        checks++;
        if (!clock.scan_due(now, SPEAKERS, target)) return false;
        scans++;
        clock.scanned(now, on, silent);
        return true;
    }
    int run(uint64_t ms) {
        int before = scans;
        for (uint64_t end = now + ms; now < end;) pass();
        return scans - before;
    }
};

int when_to_scan() {
    { // No route ever comes on: four scans a second for five seconds, then
      // one every two.
        Loop loop;
        int first = loop.run(5000), later = loop.run(60000);
        EXPECT(first >= 19 && first <= 21);
        EXPECT(later >= 28 && later <= 31);
        // Being heard, or another output, looks closely again, at once.
        loop.heard = false; loop.pass();
        loop.heard = true;
        EXPECT(loop.pass());
        loop.run(10000);
        loop.target = HEADPHONES;
        int before = loop.scans;
        loop.run(plan::CHECK);
        EXPECT(loop.scans > before);
        int fast = loop.run(4000);
        EXPECT(fast >= 15);
    }
    { // The copy is playing: slow from its first scan on.
        Loop loop;
        loop.on = true;
        int scans = loop.run(60000);
        EXPECT(scans >= 29 && scans <= 32);
        // A new session is looked at on the next pass, not two seconds later.
        loop.run(1000);
        EXPECT(loop.pass(true, true));
        // A program that starts sessions all the time costs four a second.
        int before = loop.scans;
        for (int i = 0; i < 500; i++) loop.pass(true, true);
        EXPECT(loop.scans - before <= 21);
        // A known session that starts or stops is seen within 50 ms, however
        // long ago it was listed.
        loop.run(1000);
        int late = 0;
        while (late < 100 && !loop.pass(true, false, true)) late++;
        EXPECT(late < 5);
        // Sessions reported while no output can be read ask four times a
        // second, not at every pass.
        int asked = 0;
        for (int i = 0; i < 100; i++) {
            loop.now += 10;
            asked += loop.clock.check_due(loop.now, true, true, true);
        }
        EXPECT(asked >= 3 && asked <= 9);
    }
    { // Paused: nothing is listed. Resumed: looked at on the first pass, even
      // right after a check.
        Loop loop;
        loop.on = true;
        loop.run(3000);
        int before = loop.scans;
        for (int i = 0; i < 1000; i++) loop.pass(false, true);
        EXPECT(loop.scans == before);
        EXPECT(loop.pass());
        loop.pass(false);
        EXPECT(loop.pass());
    }
    { // Neither the copy nor Soloist is heard: looked at closely until the guard
      // ends it, however long ago the route began.
        Loop loop;
        loop.run(10000);
        loop.silent = true;
        loop.run(2000);
        EXPECT(loop.run(1000) == 4);
        // Peeks stay at 20 a second, and stop with the music.
        loop.peeks = 0;
        loop.run(1000);
        EXPECT(loop.peeks == 20);
        for (int i = 0; i < 100; i++) loop.pass(false);
        EXPECT(loop.peeks == 20);
    }
    { // A silent output is looked for every five seconds, found or not.
        plan::Clock clock;
        EXPECT(clock.sink_due(1000, false));
        EXPECT(!clock.sink_due(3000, false));
        EXPECT(clock.sink_due(3000, true));
        EXPECT(!clock.sink_due(7999, false));
        EXPECT(clock.sink_due(8000, false));
        // Another default output may free or take one.
        clock.scan_due(8100, SPEAKERS, SPEAKERS);
        EXPECT(clock.sink_due(8100, false));
    }
    return 0;
}

int when_to_give_up() {
    plan::Guard guard;
    uint64_t now = 1000;
    // A device that goes away faults once, and the next one is used at once.
    guard.fault(now);
    EXPECT(!guard.blocked(now));
    guard.fault(now + 60000);
    EXPECT(!guard.blocked(now + 60000));
    // One that opens and never plays is given up for a while.
    guard.fault(now + 60010);
    EXPECT(guard.blocked(now + 60010));
    EXPECT(guard.blocked(now + 70000));
    EXPECT(!guard.blocked(now + 70010));

    guard = {};
    // On the silent output without a copy: three seconds, then never quickly
    // again.
    EXPECT(!guard.stalled(now));
    EXPECT(!guard.stalled(now + 2999));
    EXPECT(guard.stalled(now + 3000));
    EXPECT(guard.blocked(now + 32999) && !guard.blocked(now + 33000));
    EXPECT(!guard.stalled(now + 33000));
    EXPECT(guard.stalled(now + 36000));
    EXPECT(guard.blocked(now + 600000));
    // Time it was heard, or paused, does not count.
    guard = {};
    EXPECT(!guard.stalled(now));
    guard.sounding();
    EXPECT(!guard.stalled(now + 5000));
    EXPECT(!guard.stalled(now + 7999));
    EXPECT(guard.stalled(now + 8000));
    return 0;
}

int what_to_do() {
    auto no = Presence::Absent, yes = Presence::Playing, unknown = Presence::Unknown;
    EXPECT(plan::step(false, true, false, no, true) == Step::Wait);
    EXPECT(plan::step(true, true, false, yes, true) == Step::Move);
    EXPECT(plan::step(true, true, false, no, true) == Step::Route);
    // Whatever is missing, Soloist plays by itself.
    EXPECT(plan::step(true, false, false, no, true) == Step::Plain);
    EXPECT(plan::step(true, true, true, no, true) == Step::Plain);
    EXPECT(plan::step(true, true, false, unknown, true) == Step::Plain);
    EXPECT(plan::step(true, true, false, no, false) == Step::Plain);
    EXPECT(plan::either(no, no) == no && plan::either(no, yes) == yes && plan::either(yes, unknown) == unknown);

    plan::Placements all;
    // Nothing recorded: the default output is given too, once, since an
    // earlier run may have left the program on the silent one.
    EXPECT(!plan::placed(all, 7, 100, L""));
    all[7] = {100, L""};
    EXPECT(plan::placed(all, 7, 100, L""));
    EXPECT(!plan::placed(all, 7, 100, CABLE));
    all[7] = {100, CABLE};
    EXPECT(plan::placed(all, 7, 100, CABLE));
    // Another silent output, or another process with the same id.
    EXPECT(!plan::placed(all, 7, 100, INPUT));
    EXPECT(!plan::placed(all, 7, 101, CABLE));
    return 0;
}

int whose_children() {
    const std::map<uint32_t, uint64_t> times{{10, 500}, {11, 500}, {12, 600}, {13, 700}, {20, 400}, {21, 450}, {30, 0}, {31, 900}};
    auto born = [&](uint32_t pid) { auto it = times.find(pid); return it == times.end() ? uint64_t(0) : it->second; };
    // 13 is a grandchild, listed before its parent. 20 is older than the
    // process that now has its parent's id, and its child 21 goes with it.
    // Windows says nothing about 30, or 40 any more.
    std::vector<std::pair<uint32_t, uint32_t>> links{{13, 12}, {11, 10}, {12, 11}, {20, 10}, {21, 20}, {30, 10}, {31, 30}, {40, 10}, {10, 4}, {0, 0}};
    auto tree = plan::grow(10, links, born);
    EXPECT(tree.size() == 4 && tree.count(10) && tree.count(11) && tree.count(12) && tree.count(13));
    // A loop of reused ids ends, and a root that is gone has no children.
    EXPECT(plan::grow(10, {{10, 11}, {11, 10}}, born).size() == 2);
    EXPECT(plan::grow(99, {{11, 99}}, born).size() == 1);
    // The real list, with this test's own process.
    DWORD self = GetCurrentProcessId();
    auto mine = process_tree(self);
    EXPECT(mine.count(self) && mine[self] && process_born(self) == mine[self]);
    return 0;
}

int audio_thread() {
    int before = GetThreadPriority(GetCurrentThread());
    {
        AudioThread realtime;
        EXPECT(realtime.exempt());
        // The multimedia scheduler can be switched off; the rest still works.
        if (!realtime.registered()) OutputDebugStringW(L"no multimedia scheduler");
        THREAD_POWER_THROTTLING_STATE state{THREAD_POWER_THROTTLING_CURRENT_VERSION, 0, 0};
        EXPECT(GetThreadInformation(GetCurrentThread(), ThreadPowerThrottling, &state, sizeof state));
        EXPECT((state.ControlMask & THREAD_POWER_THROTTLING_EXECUTION_SPEED) && !state.StateMask);
    }
    THREAD_POWER_THROTTLING_STATE state{THREAD_POWER_THROTTLING_CURRENT_VERSION, 0, 0};
    EXPECT(GetThreadInformation(GetCurrentThread(), ThreadPowerThrottling, &state, sizeof state));
    EXPECT(!(state.ControlMask & THREAD_POWER_THROTTLING_EXECUTION_SPEED));
    EXPECT(GetThreadPriority(GetCurrentThread()) == before);
    return 0;
}

// Only lists what is there. A computer with no output passes.
int real_sessions() {
    EXPECT(SUCCEEDED(CoInitializeEx(nullptr, COINIT_MULTITHREADED)));
    int failed = [] {
        ComPtr<IMMDeviceEnumerator> devices;
        ComPtr<IMMDevice> device;
        if (FAILED(CoCreateInstance(__uuidof(MMDeviceEnumerator), nullptr, CLSCTX_ALL, IID_PPV_ARGS(&devices)))
            || FAILED(devices->GetDefaultAudioEndpoint(eRender, eMultimedia, &device))) return 0;
        auto created = std::make_shared<std::atomic<bool>>(false);
        auto tree = process_tree(GetCurrentProcessId());
        auto id = device_id(device.Get());
        for (int i = 0; i < 20; i++) {
            Outlet outlet;
            std::vector<Session> sessions;
            EXPECT(outlet.presence(tree, &sessions) == Presence::Unknown);
            EXPECT(outlet.open(device.Get(), id, created));
            EXPECT(outlet.watch);
            EXPECT(outlet.presence(tree, &sessions) == Presence::Absent);
            for (auto &session : sessions) EXPECT(!session.changed());
            EXPECT(created.use_count() >= 2);
            outlet.close();
            // The watch is gone, and with it its share of the flag.
            EXPECT(created.use_count() == 1);
        }
        return 0;
    }();
    CoUninitialize();
    return failed;
}
}
// Zero, or the line that failed.
extern "C" int spotifast_soloist_selftest(uint32_t which) {
    try {
        switch (which) {
            case 0: return when_to_scan();
            case 1: return when_to_give_up();
            case 2: return what_to_do();
            case 3: return whose_children();
            case 4: return audio_thread();
            case 5: return real_sessions();
        }
    } catch (...) {}
    return -1;
}
