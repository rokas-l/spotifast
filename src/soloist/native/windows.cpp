// WASAPI process loopback includes only our owned Soloist PID and descendants.
// It never changes a session or endpoint volume.
//
// Custom build: when the computer has a spare virtual output (VB-Audio Cable
// or a Voicemeeter input) and Voicemeeter is not playing it, Soloist's own
// output is moved there with Windows' per-app output choice, the capture is
// passed through Spotifast's equalizer, and the result plays on the default
// output. Spotifast plays its copy only while Windows reports no active
// Soloist session on that output, so the dry sound and the equalized one are
// never heard together. Without a spare output, or when the copy cannot play,
// Soloist itself plays on the chosen output. Every exit gives it its ordinary
// output back. route_plan.h decides when to look and what to do.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include "audio.h"
#include "route_plan.h"
#include <windows.h>
#include <mmdeviceapi.h>
#include <audioclient.h>
#include <audiopolicy.h>
#include <audioclientactivationparams.h>
#include <inspectable.h>
#include <tlhelp32.h>
#include <winstring.h>
#include <wrl.h>
#include <wrl/implements.h>
#include <algorithm>
#include <atomic>
#include <cwchar>
#include <deque>
#include <memory>
#include <mutex>
#include <set>
#include <string>
#include <vector>
using namespace Microsoft::WRL;
namespace {
void check(HRESULT result) { if (FAILED(result)) throw result; }
struct Handle {
    HANDLE value = CreateEvent(nullptr, FALSE, FALSE, nullptr);
    ~Handle() { if (value) CloseHandle(value); }
    Handle(const Handle &) = delete;
    Handle() = default;
};
struct Activation : RuntimeClass<RuntimeClassFlags<ClassicCom>, IActivateAudioInterfaceCompletionHandler, FtmBase> {
    Handle done;
    HRESULT result = E_PENDING;
    ComPtr<IAudioClient> client;
    STDMETHODIMP ActivateCompleted(IActivateAudioInterfaceAsyncOperation *operation) override {
        ComPtr<IUnknown> object;
        HRESULT activated = E_FAIL;
        result = operation->GetActivateResult(&activated, &object);
        if (SUCCEEDED(result)) result = activated;
        if (SUCCEEDED(result)) result = object.As(&client);
        SetEvent(done.value);
        return S_OK;
    }
};
struct Capture {
    ComPtr<IAudioClient> client;
    ComPtr<IAudioCaptureClient> packets;
    Handle ready;
    ~Capture() { if (client) client->Stop(); }
};

constexpr uint32_t RATE = 48000;
constexpr uint32_t ROUTE_ON = 4, ROUTE_OFF = 5;

// Windows' per-app output choice, the one Settings > Sound > Volume mixer
// writes. It has no public header: this is the Windows 10 21H2 and Windows 11
// layout of Windows.Media.Internal.AudioPolicyConfig's factory, as EarTrumpet
// and SoundSwitch use it. Native capture already needs build 20348 or newer.
struct __declspec(uuid("ab3d4648-e242-459f-b02f-541c70306324")) IAudioPolicyConfigFactory : IInspectable {
    virtual HRESULT STDMETHODCALLTYPE unused01() = 0; virtual HRESULT STDMETHODCALLTYPE unused02() = 0;
    virtual HRESULT STDMETHODCALLTYPE unused03() = 0; virtual HRESULT STDMETHODCALLTYPE unused04() = 0;
    virtual HRESULT STDMETHODCALLTYPE unused05() = 0; virtual HRESULT STDMETHODCALLTYPE unused06() = 0;
    virtual HRESULT STDMETHODCALLTYPE unused07() = 0; virtual HRESULT STDMETHODCALLTYPE unused08() = 0;
    virtual HRESULT STDMETHODCALLTYPE unused09() = 0; virtual HRESULT STDMETHODCALLTYPE unused10() = 0;
    virtual HRESULT STDMETHODCALLTYPE unused11() = 0; virtual HRESULT STDMETHODCALLTYPE unused12() = 0;
    virtual HRESULT STDMETHODCALLTYPE unused13() = 0; virtual HRESULT STDMETHODCALLTYPE unused14() = 0;
    virtual HRESULT STDMETHODCALLTYPE unused15() = 0; virtual HRESULT STDMETHODCALLTYPE unused16() = 0;
    virtual HRESULT STDMETHODCALLTYPE unused17() = 0; virtual HRESULT STDMETHODCALLTYPE unused18() = 0;
    virtual HRESULT STDMETHODCALLTYPE unused19() = 0;
    virtual HRESULT STDMETHODCALLTYPE SetPersistedDefaultAudioEndpoint(UINT32 pid, EDataFlow flow, ERole role, HSTRING device) = 0;
};

class AppOutput {
    using GetFactory = HRESULT(WINAPI *)(HSTRING, REFIID, void **);
    using Create = HRESULT(WINAPI *)(PCNZWCH, UINT32, HSTRING *);
    using Delete = HRESULT(WINAPI *)(HSTRING);
    HMODULE combase = LoadLibraryW(L"combase.dll");
    Create create = nullptr;
    Delete remove = nullptr;
    ComPtr<IAudioPolicyConfigFactory> factory;
public:
    AppOutput() {
        if (!combase) return;
        auto get = reinterpret_cast<GetFactory>(GetProcAddress(combase, "RoGetActivationFactory"));
        create = reinterpret_cast<Create>(GetProcAddress(combase, "WindowsCreateString"));
        remove = reinterpret_cast<Delete>(GetProcAddress(combase, "WindowsDeleteString"));
        if (!get || !create || !remove) return;
        static const wchar_t name[] = L"Windows.Media.Internal.AudioPolicyConfig";
        HSTRING id = nullptr;
        if (FAILED(create(name, static_cast<UINT32>(wcslen(name)), &id))) return;
        get(id, __uuidof(IAudioPolicyConfigFactory), reinterpret_cast<void **>(factory.GetAddressOf()));
        remove(id);
    }
    ~AppOutput() { factory.Reset(); if (combase) FreeLibrary(combase); }
    AppOutput(const AppOutput &) = delete;
    bool available() const { return factory != nullptr; }
    // An empty endpoint gives the process back the system's default output.
    // Windows refuses a process that has no audio session yet.
    HRESULT set(DWORD pid, const std::wstring &endpoint) {
        if (!factory) return E_NOTIMPL;
        HSTRING device = nullptr;
        if (!endpoint.empty()) {
            std::wstring path = L"\\\\?\\SWD#MMDEVAPI#" + endpoint + L"#{e6327cad-dcec-4949-ae8a-991e976a79d2}";
            HRESULT made = create(path.c_str(), static_cast<UINT32>(path.size()), &device);
            if (FAILED(made)) return made;
        }
        HRESULT console = factory->SetPersistedDefaultAudioEndpoint(pid, eRender, eConsole, device);
        HRESULT multimedia = factory->SetPersistedDefaultAudioEndpoint(pid, eRender, eMultimedia, device);
        if (device) remove(device);
        return FAILED(console) ? console : multimedia;
    }
};

std::wstring device_id(IMMDevice *device) {
    LPWSTR id = nullptr;
    std::wstring result;
    if (device && SUCCEEDED(device->GetId(&id)) && id) { result = id; CoTaskMemFree(id); }
    return result;
}
std::wstring device_name(IMMDevice *device) {
    ComPtr<IPropertyStore> store;
    std::wstring result;
    if (FAILED(device->OpenPropertyStore(STGM_READ, &store))) return result;
    PROPVARIANT value;
    PropVariantInit(&value);
    // PKEY_Device_FriendlyName, spelled out to need no extra library.
    static const PROPERTYKEY friendly = {{0xa45c254e, 0xdf1c, 0x4efd, {0x80, 0x20, 0x67, 0xd1, 0x46, 0xa8, 0x50, 0xe0}}, 14};
    if (SUCCEEDED(store->GetValue(friendly, &value)) && value.vt == VT_LPWSTR) result = value.pwszVal;
    PropVariantClear(&value);
    return result;
}
bool contains(const std::wstring &text, const std::wstring &part) {
    auto lower = [](std::wstring value) { CharLowerBuffW(value.data(), static_cast<DWORD>(value.size())); return value; };
    return lower(text).find(lower(part)) != std::wstring::npos;
}
bool voicemeeter_running() {
    HANDLE snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
    if (snapshot == INVALID_HANDLE_VALUE) return false;
    PROCESSENTRY32W entry{sizeof entry};
    bool found = false;
    for (BOOL more = Process32FirstW(snapshot, &entry); more && !found; more = Process32NextW(snapshot, &entry))
        found = contains(entry.szExeFile, L"voicemeeter");
    CloseHandle(snapshot);
    return found;
}
// A spare output nobody hears: VB-Audio Cable, or a Voicemeeter input while
// Voicemeeter itself is closed. SPOTIFAST_SOLOIST_SINK names another output
// by part of its name, or "off" keeps Soloist's ordinary output.
std::wstring find_sink(IMMDeviceEnumerator *devices, const std::set<std::wstring> &skip) {
    wchar_t wanted[256] = {};
    DWORD named = GetEnvironmentVariableW(L"SPOTIFAST_SOLOIST_SINK", wanted, 256);
    if (named && contains(wanted, L"off") && wcslen(wanted) == 3) return {};
    ComPtr<IMMDeviceCollection> list;
    if (FAILED(devices->EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE, &list))) return {};
    UINT count = 0;
    list->GetCount(&count);
    std::vector<std::pair<std::wstring, std::wstring>> outputs;
    for (UINT i = 0; i < count; i++) {
        ComPtr<IMMDevice> device;
        if (SUCCEEDED(list->Item(i, &device))) outputs.emplace_back(device_name(device.Get()), device_id(device.Get()));
    }
    std::vector<std::wstring> preferred;
    if (named && named < 256) preferred.emplace_back(wanted);
    else {
        preferred = {L"CABLE Input"};
        if (!voicemeeter_running())
            preferred.insert(preferred.end(), {L"Voicemeeter In 5", L"Voicemeeter In 4", L"Voicemeeter In 3",
                L"Voicemeeter VAIO3 Input", L"Voicemeeter AUX Input", L"Voicemeeter Input"});
    }
    for (auto &part : preferred)
        for (auto &[name, id] : outputs)
            if (!skip.count(id) && contains(name, part)) return id;
    return {};
}
// The output chosen in Spotifast's devices menu, by its endpoint id; empty
// for the system default. Set from Rust whenever the choice changes.
std::mutex chosen_lock;
std::wstring chosen_id;
ComPtr<IMMDevice> chosen_device(IMMDeviceEnumerator *devices) {
    std::wstring id;
    { std::lock_guard<std::mutex> hold(chosen_lock); id = chosen_id; }
    ComPtr<IMMDevice> device;
    DWORD state = 0;
    if (id.empty() || FAILED(devices->GetDevice(id.c_str(), &device))
        || FAILED(device->GetState(&state)) || state != DEVICE_STATE_ACTIVE) return nullptr;
    return device;
}
// When a process started, or zero if Windows does not say.
uint64_t process_born(DWORD pid) {
    HANDLE process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid);
    if (!process) return 0;
    FILETIME created{}, exited{}, kernel{}, user{};
    BOOL known = GetProcessTimes(process, &created, &exited, &kernel, &user);
    CloseHandle(process);
    return known ? (static_cast<uint64_t>(created.dwHighDateTime) << 32) | created.dwLowDateTime : 0;
}
plan::Tree process_tree(DWORD root) {
    std::vector<std::pair<uint32_t, uint32_t>> links;
    HANDLE snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
    if (snapshot != INVALID_HANDLE_VALUE) {
        links.reserve(512);
        PROCESSENTRY32W entry{sizeof entry};
        for (BOOL more = Process32FirstW(snapshot, &entry); more; more = Process32NextW(snapshot, &entry))
            links.emplace_back(entry.th32ProcessID, entry.th32ParentProcessID);
        CloseHandle(snapshot);
    }
    return plan::grow(root, links, process_born);
}

// Told by Windows, on a thread of its own, that a program started an audio
// session on an output. It only raises a flag, which it shares, so a call
// that arrives while the route ends touches nothing that is gone.
struct SessionWatch : RuntimeClass<RuntimeClassFlags<ClassicCom>, IAudioSessionNotification, FtmBase> {
    std::shared_ptr<std::atomic<bool>> created;
    explicit SessionWatch(std::shared_ptr<std::atomic<bool>> flag) : created(std::move(flag)) {}
    STDMETHODIMP OnSessionCreated(IAudioSessionControl *session) override {
        ComPtr<IAudioSessionControl2> owner;
        DWORD pid = 0;
        // Spotifast's own copy starts sessions too.
        if (session && SUCCEEDED(session->QueryInterface(IID_PPV_ARGS(&owner)))
            && SUCCEEDED(owner->GetProcessId(&pid)) && pid == GetCurrentProcessId()) return S_OK;
        created->store(true, std::memory_order_release);
        return S_OK;
    }
};
// A session of Soloist's on an output that is heard, as the last scan saw it.
struct Session {
    ComPtr<IAudioSessionControl> control;
    bool active;
    bool changed() const {
        AudioSessionState state = AudioSessionStateExpired;
        return FAILED(control->GetState(&state)) ? active : (state == AudioSessionStateActive) != active;
    }
};
// An output's sessions, and word of new ones while it is held.
struct Outlet {
    std::wstring id;
    ComPtr<IAudioSessionManager2> manager;
    ComPtr<SessionWatch> watch;
    Outlet() = default;
    Outlet(const Outlet &) = delete;
    ~Outlet() { close(); }
    void close() {
        if (manager && watch) manager->UnregisterSessionNotification(watch.Get());
        watch.Reset(); manager.Reset(); id.clear();
    }
    bool open(IMMDevice *device, const std::wstring &name, const std::shared_ptr<std::atomic<bool>> &created) {
        if (manager && id == name) return true;
        close();
        if (FAILED(device->Activate(__uuidof(IAudioSessionManager2), CLSCTX_ALL, nullptr, &manager))) { manager.Reset(); return false; }
        id = name;
        // Without notifications the scan every two seconds still sees it.
        // Windows sends them only once the sessions have been listed, which
        // `presence` does next.
        if (created) {
            watch = Make<SessionWatch>(created);
            if (watch && FAILED(manager->RegisterSessionNotification(watch.Get()))) watch.Reset();
        }
        return true;
    }
    // Whether any process in the tree is playing here right now.
    plan::Presence presence(const plan::Tree &tree, std::vector<Session> *sessions) {
        using plan::Presence;
        ComPtr<IAudioSessionEnumerator> list;
        int count = 0;
        if (!manager) return Presence::Unknown;
        if (FAILED(manager->GetSessionEnumerator(&list)) || FAILED(list->GetCount(&count))) {
            close(); // Opened afresh by the next scan.
            return Presence::Unknown;
        }
        Presence found = Presence::Absent;
        for (int i = 0; i < count; i++) {
            ComPtr<IAudioSessionControl> session;
            ComPtr<IAudioSessionControl2> owner;
            if (FAILED(list->GetSession(i, &session)) || FAILED(session.As(&owner))) continue;
            DWORD pid = 0;
            owner->GetProcessId(&pid);
            if (!tree.count(pid)) continue;
            AudioSessionState state = AudioSessionStateInactive;
            session->GetState(&state);
            bool active = state == AudioSessionStateActive;
            if (active) found = Presence::Playing;
            if (sessions && state != AudioSessionStateExpired) sessions->push_back({session, active});
        }
        return found;
    }
};

// The window being covered puts all of Spotifast in Windows' efficiency mode,
// which would slow the copy that is heard. This thread alone is kept out of
// it and registered as audio, until it ends. It only waits less for the CPU:
// it does no more work.
class AudioThread {
    using Join = HANDLE(WINAPI *)(LPCWSTR, LPDWORD);
    using Leave = BOOL(WINAPI *)(HANDLE);
    HMODULE avrt = LoadLibraryExW(L"avrt.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
    HANDLE task = nullptr;
    bool unthrottled = false;
    static bool throttling(ULONG control) {
        THREAD_POWER_THROTTLING_STATE state{};
        state.Version = THREAD_POWER_THROTTLING_CURRENT_VERSION;
        state.ControlMask = control; // Zero leaves the choice to Windows again.
        return SetThreadInformation(GetCurrentThread(), ThreadPowerThrottling, &state, sizeof state) != 0;
    }
public:
    AudioThread() {
        unthrottled = throttling(THREAD_POWER_THROTTLING_EXECUTION_SPEED);
        if (!avrt) return;
        DWORD index = 0;
        auto join = reinterpret_cast<Join>(GetProcAddress(avrt, "AvSetMmThreadCharacteristicsW"));
        if (join) task = join(L"Audio", &index);
    }
    ~AudioThread() {
        if (task) {
            auto leave = reinterpret_cast<Leave>(GetProcAddress(avrt, "AvRevertMmThreadCharacteristics"));
            if (leave) leave(task);
        }
        if (unthrottled) throttling(0);
        if (avrt) FreeLibrary(avrt);
    }
    AudioThread(const AudioThread &) = delete;
    bool registered() const { return task != nullptr; }
    bool exempt() const { return unthrottled; }
};

// The equalized copy on the chosen output, behind a small jitter margin.
struct Render {
    ComPtr<IMMDevice> device;
    std::wstring id;
    ComPtr<IAudioClient> client;
    ComPtr<IAudioRenderClient> out;
    UINT32 frames = 0;
    bool started = false;
    std::deque<float> queue;
    ~Render() { close(); }
    void close() {
        if (client) client->Stop();
        out.Reset(); client.Reset(); device.Reset();
        id.clear(); frames = 0; started = false; queue.clear();
    }
    bool open(IMMDevice *output, const WAVEFORMATEX &format) {
        close();
        device = output;
        id = device_id(device.Get());
        if (FAILED(device->Activate(__uuidof(IAudioClient), CLSCTX_ALL, nullptr, &client))
            || FAILED(client->Initialize(AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
                4000000, 0, &format, nullptr))
            || FAILED(client->GetBufferSize(&frames))
            || FAILED(client->GetService(IID_PPV_ARGS(&out)))) {
            close();
            return false;
        }
        return true;
    }
    void stop() {
        if (client && started) { client->Stop(); client->Reset(); }
        started = false;
        queue.clear();
    }
    // Writes what fits. Two devices keep slightly different clocks, so a
    // margin that grows past 250 ms is cut back to 120 ms. The margin is
    // generous so a game holding the CPU cannot drain the output.
    HRESULT pump() {
        if (!client) return E_UNEXPECTED;
        UINT32 padding = 0;
        HRESULT result = client->GetCurrentPadding(&padding);
        if (FAILED(result)) return result;
        size_t queued = queue.size() / 2;
        constexpr size_t high = RATE / 4, target = RATE * 12 / 100, start = RATE * 8 / 100;
        // An output that ran dry plays on the edge of the next one; let it
        // build its margin again rather than crackle.
        if (started && padding == 0) {
            client->Stop();
            client->Reset();
            started = false;
        }
        if (padding + queued > high) {
            size_t drop = std::min(queued, padding + queued - target);
            queue.erase(queue.begin(), queue.begin() + drop * 2);
            queued -= drop;
        }
        if (!started && padding + queued < start) return S_OK;
        UINT32 count = static_cast<UINT32>(std::min<size_t>(frames - padding, queued));
        if (count) {
            BYTE *data = nullptr;
            result = out->GetBuffer(count, &data);
            if (FAILED(result)) return result;
            std::copy_n(queue.begin(), count * 2, reinterpret_cast<float *>(data));
            queue.erase(queue.begin(), queue.begin() + count * 2);
            result = out->ReleaseBuffer(count, 0);
            if (FAILED(result)) return result;
        }
        if (!started) {
            result = client->Start();
            if (FAILED(result)) return result;
            started = true;
        }
        return S_OK;
    }
};

// Moves Soloist to the spare output and back, and decides when Spotifast's
// copy is the one to hear.
struct Route {
    DWORD root;
    void *context;
    Event event;
    WAVEFORMATEX format;
    AppOutput policy;
    ComPtr<IMMDeviceEnumerator> devices;
    std::wstring sink;
    plan::Placements placements;
    plan::Clock clock;
    plan::Guard guard;
    Render render;
    bool on = false;
    // Raised by Windows when a session starts on one of the outlets.
    std::shared_ptr<std::atomic<bool>> created = std::make_shared<std::atomic<bool>>(false);
    Outlet system_outlet, target_outlet;
    std::vector<Session> sessions;
    Route(DWORD pid, void *context, Event event, const WAVEFORMATEX &format)
        : root(pid), context(context), event(event), format(format) {
        CoCreateInstance(__uuidof(MMDeviceEnumerator), nullptr, CLSCTX_ALL, IID_PPV_ARGS(&devices));
    }
    ~Route() { give_back(); }
    void off() {
        if (on) { on = false; event(context, ROUTE_OFF); }
        render.stop();
    }
    void give_back() {
        off();
        for (auto &[pid, placed] : placements)
            if (!placed.output.empty() && process_born(pid) == placed.born && SUCCEEDED(policy.set(pid, {})))
                placed.output.clear();
    }
    // Gives every process of Soloist's this output, once each. Windows keeps
    // the choice for the program, so the first time also undoes one left by
    // a Spotifast that could not. True if any was moved.
    bool place(const plan::Tree &tree, const std::wstring &output) {
        bool moved = false;
        for (auto [pid, time] : tree) {
            if (plan::placed(placements, pid, time, output) || FAILED(policy.set(pid, output))) continue;
            placements[pid] = {time, output};
            moved = true;
        }
        return moved;
    }
    bool sink_works() {
        ComPtr<IMMDevice> device;
        DWORD state = 0;
        return SUCCEEDED(devices->GetDevice(sink.c_str(), &device)) && SUCCEEDED(device->GetState(&state))
            && state == DEVICE_STATE_ACTIVE;
    }
    bool plays_on_sink(const plan::Tree &tree) {
        ComPtr<IMMDevice> device;
        Outlet outlet;
        return SUCCEEDED(devices->GetDevice(sink.c_str(), &device)) && outlet.open(device.Get(), sink, nullptr)
            && outlet.presence(tree, nullptr) == plan::Presence::Playing;
    }
    // Called often from the capture loop; plan::Clock says when to look.
    void tend(bool playing, bool heard) {
        if (!devices || !policy.available()) return;
        uint64_t now = GetTickCount64();
        if (clock.peek_due(now)
            && std::any_of(sessions.begin(), sessions.end(), [](const Session &s) { return s.changed(); })) clock.force();
        if (!clock.check_due(now, playing, heard, created->load(std::memory_order_acquire))) return;
        if (!playing) {
            off();
            guard.sounding();
            // Nothing to watch for, and an output may go and come back
            // before the next song: everything is opened afresh then.
            forget_outputs();
            return;
        }
        // The system default, and the output chosen in Spotifast if it is
        // plugged in; Spotifast's copy plays on the chosen one.
        ComPtr<IMMDevice> system, target;
        if (FAILED(devices->GetDefaultAudioEndpoint(eRender, eMultimedia, &system))) {
            give_back();
            forget_outputs();
            clock.system.clear(); // The next one is looked at at once.
            return;
        }
        target = chosen_device(devices.Get());
        if (!target) target = system;
        std::wstring system_id = device_id(system.Get()), target_id = device_id(target.Get());
        if (!clock.scan_due(now, system_id, target_id)) return;
        scan(now, system.Get(), system_id, target.Get(), target_id, heard);
    }
    void scan(uint64_t now, IMMDevice *system, const std::wstring &system_id,
              IMMDevice *target, const std::wstring &target_id, bool heard) {
        // Lowered before looking: a session started meanwhile is seen now or
        // raises it again.
        created->store(false, std::memory_order_release);
        bool lost = !sink.empty() && (sink == system_id || sink == target_id || !sink_works());
        if (clock.sink_due(now, lost)) sink = find_sink(devices.Get(), {system_id, target_id});
        plan::Tree tree = process_tree(root);
        sessions.clear();
        auto audible = plan::Presence::Unknown;
        if (system_outlet.open(system, system_id, created)) audible = system_outlet.presence(tree, &sessions);
        if (target_id == system_id) target_outlet.close();
        else audible = plan::either(audible, target_outlet.open(target, target_id, created)
            ? target_outlet.presence(tree, &sessions) : plan::Presence::Unknown);
        // The copy's output is opened before Soloist leaves its own, so a
        // failure there never leaves nothing to hear.
        bool possible = plan::step(heard, !sink.empty(), guard.blocked(now), audible, true) >= plan::Step::Move;
        bool ready = possible && (render.id == target_id || render.open(target, format));
        auto step = plan::step(heard, !sink.empty(), guard.blocked(now), audible, ready);
        bool pinned = false, silent = false;
        if (step >= plan::Step::Move) {
            if (place(tree, sink)) clock.hurry(now);
            for (auto [pid, time] : tree) pinned |= plan::placed(placements, pid, time, sink);
        }
        // Windows may have put it there by itself, remembering an earlier run.
        if (step == plan::Step::Route && !pinned) pinned = plays_on_sink(tree);
        if (step == plan::Step::Route && pinned) {
            guard.routed();
            if (!on) {
                on = true;
                render.stop();
                event(context, ROUTE_ON);
            }
        } else {
            off();
            // Still heard on its old output, or partly on the silent one?
            silent = pinned && plays_on_sink(tree);
            if (!silent) guard.sounding();
            else if (guard.stalled(now)) { step = plan::Step::Plain; pinned = silent = false; }
            if (step == plan::Step::Plain) {
                render.close();
                // Soloist itself plays on the output chosen in Spotifast.
                if (place(tree, target_id == system_id ? std::wstring() : target_id)) clock.hurry(now);
            }
        }
        clock.scanned(now, on, silent);
    }
    void forget_outputs() {
        sessions.clear();
        system_outlet.close();
        target_outlet.close();
        created->store(false, std::memory_order_release);
    }
    void play(const float *samples, size_t count) {
        if (!on) return;
        render.queue.insert(render.queue.end(), samples, samples + count);
        if (SUCCEEDED(render.pump())) return;
        // Looks again at once, with nothing kept from a device that may have
        // gone and come back.
        render.close();
        off();
        forget_outputs();
        guard.fault(GetTickCount64());
        clock.force();
    }
};
}
#ifndef SPOTIFAST_SOLOIST_SELFTEST
extern "C" void spotifast_soloist_output(const uint16_t *id, size_t length) {
    // Nothing may be thrown into Rust; the previous choice then stays.
    try {
        std::wstring chosen(reinterpret_cast<const wchar_t *>(id), length);
        std::lock_guard<std::mutex> hold(chosen_lock);
        chosen_id.swap(chosen);
    } catch (...) {}
}
extern "C" bool spotifast_soloist_release(uint32_t pid) {
    if (FAILED(CoInitializeEx(nullptr, COINIT_MULTITHREADED))) return true;
    bool done = false;
    try {
        AppOutput policy;
        done = !policy.available();
        if (!done) for (auto [process, time] : process_tree(pid)) done |= SUCCEEDED(policy.set(process, {}));
    } catch (...) {}
    CoUninitialize();
    return done;
}
extern "C" int spotifast_soloist_audio(uint32_t pid, void *context, Control control, Process process, Event event) {
    HRESULT com = CoInitializeEx(nullptr, COINIT_MULTITHREADED);
    if (FAILED(com)) return static_cast<int>(com);
    int result = 0;
    try {
        AudioThread realtime;
        Capture capture;
        auto activation = Make<Activation>();
        if (!activation || !activation->done.value || !capture.ready.value) throw E_OUTOFMEMORY;
        AUDIOCLIENT_ACTIVATION_PARAMS parameters{};
        parameters.ActivationType = AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK;
        parameters.ProcessLoopbackParams.TargetProcessId = pid;
        parameters.ProcessLoopbackParams.ProcessLoopbackMode = PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE;
        PROPVARIANT property{};
        property.vt = VT_BLOB;
        property.blob.cbSize = sizeof parameters;
        property.blob.pBlobData = reinterpret_cast<BYTE *>(&parameters);
        ComPtr<IActivateAudioInterfaceAsyncOperation> operation;
        check(ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, __uuidof(IAudioClient), &property, activation.Get(), &operation));
        const auto deadline = GetTickCount64() + 10000;
        while (WaitForSingleObject(activation->done.value, 50) != WAIT_OBJECT_0) {
            if ((control(context) & 1) || GetTickCount64() >= deadline) throw HRESULT_FROM_WIN32(ERROR_TIMEOUT);
        }
        check(activation->result);
        capture.client = activation->client;
        WAVEFORMATEX format{};
        format.wFormatTag = WAVE_FORMAT_IEEE_FLOAT;
        format.nChannels = 2;
        format.nSamplesPerSec = RATE;
        format.wBitsPerSample = 32;
        format.nBlockAlign = 8;
        format.nAvgBytesPerSec = RATE * 8;
        check(capture.client->Initialize(AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
            0, 0, &format, nullptr));
        check(capture.client->GetService(IID_PPV_ARGS(&capture.packets)));
        check(capture.client->SetEventHandle(capture.ready.value));
        // Declared after the capture so it gives Soloist back first on exit.
        Route route(pid, context, event, format);
        bool playing = false, routed = false;
        std::vector<float> samples;
        samples.reserve(4800);
        while (!(control(context) & 1)) {
            bool wanted = (control(context) & 2) != 0;
            if (wanted != playing) {
                if (wanted) check(capture.client->Start());
                else {
                    check(capture.client->Stop());
                    // Reset can succeed yet leave process loopback silent after
                    // Start on Windows. Drain pending packets without resetting
                    // the WASAPI client; event 2 still clears the Rust DSP/tap.
                    UINT32 pending = 0;
                    check(capture.packets->GetNextPacketSize(&pending));
                    while (pending) {
                        BYTE *data = nullptr;
                        UINT32 frames = 0;
                        DWORD flags = 0;
                        check(capture.packets->GetBuffer(&data, &frames, &flags, nullptr, nullptr));
                        check(capture.packets->ReleaseBuffer(frames));
                        check(capture.packets->GetNextPacketSize(&pending));
                    }
                    event(context, 2);
                }
                playing = wanted;
            }
            route.tend(playing, routed);
            if (!playing) { Sleep(25); continue; }
            WaitForSingleObject(capture.ready.value, 50);
            UINT32 next = 0;
            check(capture.packets->GetNextPacketSize(&next));
            while (next && !(control(context) & 1)) {
                BYTE *data = nullptr;
                UINT32 frames = 0;
                DWORD flags = 0;
                check(capture.packets->GetBuffer(&data, &frames, &flags, nullptr, nullptr));
                // Bound allocations even if a driver reports an invalid packet.
                if (frames > 24000) { capture.packets->ReleaseBuffer(frames); throw E_UNEXPECTED; }
                samples.resize(static_cast<size_t>(frames) * 2);
                if ((flags & AUDCLNT_BUFFERFLAGS_SILENT) || !data) std::fill(samples.begin(), samples.end(), 0.f);
                else std::copy_n(reinterpret_cast<float *>(data), samples.size(), samples.begin());
                check(capture.packets->ReleaseBuffer(frames));
                if (flags & AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY) event(context, 2);
                if (!routed && std::any_of(samples.begin(), samples.end(), [](float x) { return x != 0.f; })) {
                    routed = true; event(context, 1);
                }
                if (control(context) & 2) {
                    process(context, samples.data(), samples.size(), RATE);
                    route.play(samples.data(), samples.size());
                }
                check(capture.packets->GetNextPacketSize(&next));
            }
            route.tend(playing, routed);
        }
    } catch (HRESULT error) { result = static_cast<int>(error); }
      catch (...) { result = static_cast<int>(E_FAIL); }
    CoUninitialize();
    return result;
}
#endif
