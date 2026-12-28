// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

// Standalone process observer for the approved disposable Hyper-V guest only.
// No ETL file. No command lines, paths, real account names or SIDs in output.
// It cannot configure or switch shells. --self-test starts no tracing.
#define NOMINMAX
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <evntrace.h>
#include <evntcons.h>
#include <tdh.h>
#include <tlhelp32.h>
#include "GuestGuard.h"
#include <algorithm>
#include <atomic>
#include <array>
#include <iostream>
#include <map>
#include <mutex>
#include <string>
#include <thread>
#include <vector>

namespace {
using std::wstring;
using Tick = unsigned long long;
constexpr GUID processProvider{0x22fb2cd6,0x0e7b,0x422b,{0xa0,0xc7,0x2f,0xad,0x1f,0xd0,0xe7,0x16}};
constexpr wchar_t traceName[] = L"Limen-Guest-Process-Lab";
constexpr DWORD keywordProcess = 16;
constexpr size_t maxRecords = 100000;
using lab_guest::sessionField;

Tick now() {
    FILETIME value{};
    GetSystemTimePreciseAsFileTime(&value);
    return (static_cast<Tick>(value.dwHighDateTime) << 32) | value.dwLowDateTime;
}

enum class Role { Shell, Host, Lab, Pulse, Other, Unknown };
Role classify(const wstring &image) {
    const auto start = image.find_last_of(L"\\/");
    const auto *file = image.c_str() + (start == wstring::npos ? 0 : start + 1);
    if (!_wcsicmp(file, L"explorer.exe")) return Role::Shell;
    if (!_wcsicmp(file, L"limen-session.exe")) return Role::Host;
    if (!_wcsicmp(file, L"LimenLab.exe")) return Role::Lab;
    if (!_wcsicmp(file, L"LimenPulse.exe")) return Role::Pulse;
    return *file ? Role::Other : Role::Unknown;
}
const char *alias(Role role) {
    switch (role) {
    case Role::Shell: return "explorer.exe";
    case Role::Host: return "limen-session.exe";
    case Role::Lab: return "LimenLab.exe";
    case Role::Pulse: return "LimenPulse.exe";
    default: return "other.exe";
    }
}

struct Row {
    const char *kind;
    Tick tick, created;
    DWORD pid, parent;
    Role role;
};

struct Ledger {
    explicit Ledger(DWORD session) : target(session) {}
    const DWORD target;
    std::vector<Row> events;
    std::map<DWORD, Row> live;
    bool healthy = true;
    bool snapshot = true;

    void add(const Row &r) {
        if (events.size() >= maxRecords) {
            healthy = false;
            return;
        }
        events.push_back(r);
    }
    void start(DWORD session, const Row &r, bool existing = false) {
        if (session != target) return;
        if (existing) snapshot = false; // A clean trial begins before this logon exists.
        if (!r.pid || !r.created || r.created > r.tick || r.role == Role::Unknown) healthy = false;
        add(r);
        if (live.size() >= maxRecords || !live.emplace(r.pid, r).second) healthy = false;
    }
    void stop(Tick tick, DWORD pid, Tick created, Role role) {
        // The stop schema has no SessionID. Never attribute a reused PID to
        // the previous session, even if the two processes have the same name.
        const auto it = live.find(pid);
        if (it == live.end()) return;
        const Row row = it->second;
        if (row.created != created || row.role != role || row.tick > tick) {
            healthy = false;
            return;
        }
        add({"stop", tick, created, pid, row.parent, role});
        live.erase(it);
    }
    bool paired() const { return healthy && live.empty(); }
};

struct Observation {
    DWORD observer{};
    Tick begin{}, end{};
    bool identity = false;
    bool healthy = false;
    ULONG eventsLost{};
    Tick buffersLost{};

    void write(const Ledger &ledger, std::ostream &out) const {
        out << std::boolalpha << "{\"session\":" << ledger.target
            << ",\"owner\":\"subject-" << ledger.target << "\",\"observerSession\":" << observer
            << ",\"begin\":" << begin << ",\"end\":" << end
            << ",\"eventsLost\":" << eventsLost << ",\"buffersLost\":" << buffersLost
            << ",\"snapshotComplete\":" << ledger.snapshot
            << ",\"observerHealthy\":" << (healthy && identity && ledger.paired())
            << ",\"sessionOwnerObserved\":" << identity << ",\"events\":[";
        bool comma = false;
        for (const auto &r : ledger.events) {
            if (comma) out << ',';
            comma = true;
            out << "{\"kind\":\"" << r.kind << "\",\"tick\":" << r.tick
                << ",\"pid\":" << r.pid << ",\"parent\":" << r.parent
                << ",\"created\":" << r.created << ",\"image\":\"" << alias(r.role)
                << "\",\"verified\":" << (r.role != Role::Unknown)
                << ",\"session\":" << ledger.target << ",\"owner\":\"subject-" << ledger.target << "\"}";
        }
        out << "]}\n";
    }
};

PROPERTY_DATA_DESCRIPTOR field(const wchar_t *name) {
    PROPERTY_DATA_DESCRIPTOR spec{};
    spec.PropertyName = reinterpret_cast<ULONGLONG>(name);
    spec.ArrayIndex = ULONG_MAX;
    return spec;
}
template <typename T>
bool number(EVENT_RECORD *event, const wchar_t *name, T &value) {
    auto descriptor = field(name);
    ULONG bytes{};
    return TdhGetPropertySize(event, 0, nullptr, 1, &descriptor, &bytes) == ERROR_SUCCESS
        && bytes == sizeof(value)
        && TdhGetProperty(event, 0, nullptr, 1, &descriptor, bytes,
                          reinterpret_cast<PBYTE>(&value)) == ERROR_SUCCESS;
}
// Microsoft-Windows-Kernel-Process reports a full Unicode path at start,
// but a short ANSI image name at exit. Build 26300.9457 gave us 14 bytes
// plus the terminator. A prefix must never establish a process identity.
Role exitRole(const char *name, Role started) {
    if (!*name) return Role::Unknown;
    if (started == Role::Host && (!_stricmp(name, "limen-session.")
        || !_stricmp(name, "limen-session.e"))) return started;
    const int count = MultiByteToWideChar(CP_ACP, 0, name, -1, nullptr, 0);
    if (count <= 1) return Role::Unknown;
    wstring decoded(count, L'\0');
    if (MultiByteToWideChar(CP_ACP, 0, name, -1, decoded.data(), count) != count)
        return Role::Unknown;
    decoded.pop_back();
    return classify(decoded);
}
Role readRole(EVENT_RECORD *event, Role started = Role::Unknown) {
    auto descriptor = field(L"ImageName");
    ULONG bytes{};
    if (TdhGetPropertySize(event, 0, nullptr, 1, &descriptor, &bytes) != ERROR_SUCCESS ||
        !bytes || bytes > 65536) return Role::Unknown;
    if (event->EventHeader.EventDescriptor.Id == 2) {
        std::vector<char> buf(bytes + 1);
        if (TdhGetProperty(event, 0, nullptr, 1, &descriptor, bytes,
            reinterpret_cast<PBYTE>(buf.data())) != ERROR_SUCCESS) return Role::Unknown;
        return exitRole(buf.data(), started);
    }
    if (bytes % sizeof(wchar_t)) return Role::Unknown;
    std::vector<wchar_t> buf(bytes / sizeof(wchar_t) + 1);
    if (TdhGetProperty(event, 0, nullptr, 1, &descriptor, bytes,
        reinterpret_cast<PBYTE>(buf.data())) != ERROR_SUCCESS) return Role::Unknown;
    return classify(buf.data());
}
struct Consumer {
    Ledger ledger;
    std::mutex lock;
    std::atomic<bool> bad{false};
    explicit Consumer(DWORD target) : ledger(target) {}
    static VOID WINAPI onEvent(EVENT_RECORD *event) noexcept {
        const auto &header = event->EventHeader;
        auto *self = static_cast<Consumer *>(event->UserContext);
        if (!self || !IsEqualGUID(header.ProviderId, processProvider)) return;
        const auto kind = header.EventDescriptor.Id;
        if (kind != 1 && kind != 2) return;
        try {
            DWORD session{}, pid{}, parent{};
            Tick created{};
            if (kind == 1) {
                if (!number(event, L"SessionID", session)) {
                    self->bad = true;
                    return;
                }
                if (session != self->ledger.target) return;
            }
            if (!number(event, L"ProcessID", pid)
                || !number(event, L"CreateTime", created)
                || (kind == 1 && !number(event, L"ParentProcessID", parent))) {
                self->bad = true;
                return;
            }
            const auto at = static_cast<Tick>(header.TimeStamp.QuadPart);
            const std::lock_guard<std::mutex> guard(self->lock);
            if (kind == 1) {
                self->ledger.start(session, {"start", at, created, pid, parent, readRole(event)});
            } else if (const auto it = self->ledger.live.find(pid); it != self->ledger.live.end()) {
                self->ledger.stop(at, pid, created, readRole(event, it->second.role));
            }
        } catch (...) {
            self->bad = true;
        }
    }
    // The observer must be running before the test logon. Any existing
    // process there means a late start, even if it is not the shell.
    void initial(Tick at) {
        const auto snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        const std::lock_guard<std::mutex> guard(lock);
        if (snapshot == INVALID_HANDLE_VALUE) {
            ledger.snapshot = false;
            return;
        }
        PROCESSENTRY32W row{};
        row.dwSize = sizeof(row);
        if (!Process32FirstW(snapshot, &row)) ledger.snapshot = false;
        else {
            do {
                if (!row.th32ProcessID) continue;
                DWORD session{};
                if (ProcessIdToSessionId(row.th32ProcessID, &session)) {
                    if (session == ledger.target) {
                        ledger.start(session, {"snapshot", at, 0, row.th32ProcessID,
                            row.th32ParentProcessID, classify(row.szExeFile)}, true);
                    }
                } else if (GetLastError() != ERROR_INVALID_PARAMETER) {
                    ledger.snapshot = false;
                }
            } while (Process32NextW(snapshot, &row));
            if (GetLastError() != ERROR_NO_MORE_FILES) ledger.snapshot = false;
        }
        CloseHandle(snapshot);
    }
};

struct Properties {
    EVENT_TRACE_PROPERTIES p{};
    wchar_t room[1024]{};
    Properties() {
        p.Wnode.BufferSize = sizeof(*this);
        p.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
        p.Wnode.ClientContext = 1;
        p.LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
        p.LoggerNameOffset = sizeof(p);
        p.FlushTimer = 1;
        p.BufferSize = 64;
    }
};
struct Controller {
    Properties data;
    TRACEHANDLE trace{};
    bool owned = false;
    ULONG stop() {
        if (!owned) return ERROR_INVALID_HANDLE;
        const auto result = ControlTraceW(trace, nullptr, &data.p, EVENT_TRACE_CONTROL_STOP);
        if (result == ERROR_SUCCESS || result == ERROR_WMI_INSTANCE_NOT_FOUND) owned = false;
        return result;
    }
    ~Controller() { if (owned) stop(); }
};
std::atomic<bool> cancel{false};
BOOL WINAPI cancelled(DWORD event) {
    if (event != CTRL_C_EVENT && event != CTRL_BREAK_EVENT) return FALSE;
    cancel = true;
    return TRUE;
}

int observe(DWORD session, DWORD seconds) {
    Observation record;
    if (!lab_guest::hyperV() || !ProcessIdToSessionId(GetCurrentProcessId(), &record.observer)
        || !session || session == record.observer || seconds < 30 || seconds > 1800) {
        std::cerr << "A separate approved Hyper-V guest session and a 30 to 1800 second limit are required.\n";
        return 2;
    }
    wchar_t machine[MAX_COMPUTERNAME_LENGTH + 1]{};
    DWORD size = static_cast<DWORD>(std::size(machine));
    if (!GetComputerNameW(machine, &size) || !SetConsoleCtrlHandler(cancelled, TRUE)) return 3;
    Controller owner;
    Consumer feed(session);
    EVENT_TRACE_LOGFILEW stream{};
    wchar_t label[std::size(traceName)]{};
    wcscpy_s(label, traceName);
    stream.LoggerName = label;
    stream.ProcessTraceMode = PROCESS_TRACE_MODE_EVENT_RECORD | PROCESS_TRACE_MODE_REAL_TIME;
    stream.EventRecordCallback = Consumer::onEvent;
    stream.Context = &feed;
    const auto started = StartTraceW(&owner.trace, traceName, &owner.data.p);
    if (started != ERROR_SUCCESS) {
        std::cerr << "No session started. Status " << started << '\n';
        return 4;
    }
    owner.owned = true;
    TRACEHANDLE source = OpenTraceW(&stream);
    if (source == INVALID_PROCESSTRACE_HANDLE) return 5;
    const auto enabled = EnableTraceEx2(owner.trace, &processProvider, EVENT_CONTROL_CODE_ENABLE_PROVIDER,
        TRACE_LEVEL_INFORMATION, keywordProcess, 0, 5000, nullptr);
    if (enabled != ERROR_SUCCESS) {
        owner.stop();
        CloseTrace(source);
        return 6;
    }
    std::atomic<bool> ended{false};
    ULONG consumed = ERROR_INVALID_FUNCTION;
    std::thread reader([&] {
        consumed = ProcessTrace(&source, 1, nullptr, nullptr);
        ended = true;
    });
    bool wrongAccount = false;
    bool firstAccount = false;
    bool signedOut = false;
    try {
        record.begin = now();
        feed.initial(record.begin);
        std::cerr << "Observer active. Do not close the console. Ctrl+C cancels.\n";
        for (DWORD n = 0; n < seconds && !cancel && !ended; ++n) {
            const auto user = sessionField(session, WTSUserName);
            if (!user.empty()) {
                if (_wcsicmp(user.c_str(), lab_guest::account) ||
                    _wcsicmp(sessionField(session, WTSDomainName).c_str(), machine) || signedOut) {
                    wrongAccount = true;
                    break;
                }
                firstAccount = true;
            } else if (firstAccount) {
                signedOut = true;
            }
            Sleep(1000);
        }
    } catch (...) {
        feed.bad = true;
    }
    const bool cut = cancel || ended;
    record.end = now();
    const auto stopped = owner.stop();
    if (stopped != ERROR_SUCCESS) CloseTrace(source);
    reader.join();
    if (stopped == ERROR_SUCCESS) CloseTrace(source);
    record.identity = firstAccount && signedOut && !wrongAccount;
    record.healthy = !cut && !feed.bad && stopped == ERROR_SUCCESS && consumed == ERROR_SUCCESS;
    record.eventsLost = owner.data.p.EventsLost;
    record.buffersLost = static_cast<Tick>(owner.data.p.LogBuffersLost) + owner.data.p.RealTimeBuffersLost;
    record.write(feed.ledger, std::cout);
    if (stopped != ERROR_SUCCESS) {
        std::cerr << "Check cleanup of Limen-Guest-Process-Lab in this guest. Status " << stopped << '\n';
        return 7;
    }
    return record.identity && record.healthy && feed.ledger.snapshot && feed.ledger.paired()
        && !record.eventsLost && !record.buffersLost ? 0 : 8;
}

int selfTest() {
    if (exitRole("EXPLORER.EXE", Role::Shell) != Role::Shell
        || exitRole("LimenPulse.exe", Role::Pulse) != Role::Pulse
        || exitRole("limen-session.", Role::Host) != Role::Host
        || exitRole("limen-session.", Role::Other) != Role::Other
        || exitRole("limen-session", Role::Host) == Role::Host
        || exitRole("limen-session.x", Role::Host) == Role::Host
        || exitRole("limen-session.e", Role::Host) != Role::Host
        || exitRole("limen-session.e", Role::Other) != Role::Other
        || exitRole("limen-session.exe", Role::Host) != Role::Host
        || exitRole("explorer.exe.bak", Role::Shell) != Role::Other
        || exitRole("", Role::Other) != Role::Unknown) return 18;
    Ledger shortExit(5);
    shortExit.start(5, {"start", 30, 29, 33, 1, classify(L"limen-session.exe")});
    shortExit.stop(31, 33, 29, exitRole("limen-session.", shortExit.live.at(33).role));
    if (!shortExit.paired() || shortExit.events.size() != 2) return 19;
    shortExit.start(5, {"start", 32, 32, 33, 1, Role::Host});
    shortExit.stop(33, 33, 29, exitRole("limen-session.", Role::Host));
    if (shortExit.paired() || shortExit.healthy) return 20;
    Ledger l(7);
    const auto role = classify(L"C:\\Windows\\EXPLORER.EXE");
    if (role != Role::Shell || classify(L"D:\\documents\\private.exe") != Role::Other
        || classify(L"explorer.exe.bak") == Role::Shell) return 11;
    l.start(2, {"start", 10, 9, 101, 5, role});
    if (!l.events.empty()) return 12;
    l.start(7, {"start", 14, 13, 101, 5, Role::Lab});
    l.stop(15, 101, 13, Role::Lab);
    l.start(7, {"start", 16, 16, 101, 7, Role::Other});
    l.stop(16, 101, 16, Role::Other);
    if (!l.paired() || l.events.size() != 4 || l.events[3].parent != 7) return 13;
    Observation test{1, 0, 100, true, true};
    test.write(l, std::cout);
    l.start(7, {"start", 17, 17, 201, 7, role});
    l.stop(17, 201, 17, role);
    if (!l.paired()) return 14;
    test.write(l, std::cout);
    l.events.resize(4);
    l.start(7, {"start", 25, 24, 101, 7, Role::Lab});
    l.stop(27, 101, 26, Role::Lab);
    if (l.paired() || l.healthy || l.live.empty()) return 15;
    test.write(l, std::cout);
    Ledger early(7);
    early.start(7, {"snapshot", 0, 0, 205, 7, role}, true);
    if (early.snapshot || early.paired()) return 16;
    test.write(early, std::cout);
    Ledger duplicate(7);
    duplicate.start(7, {"start", 20, 20, 44, 7, Role::Other});
    duplicate.start(7, {"start", 20, 20, 44, 7, Role::Other});
    if (duplicate.healthy) return 17;
    return 0;
}

bool parse(const wchar_t *text, DWORD &value) {
    if (!*text || wcsspn(text, L"0123456789") != wcslen(text)) return false;
    errno = 0;
    const auto number = wcstoul(text, nullptr, 10);
    if (errno || !number) return false;
    value = number;
    return true;
}
}  // namespace

int wmain(int argc, wchar_t **argv) {
    if (argc == 2 && wstring(argv[1]) == L"--self-test") return selfTest();
    DWORD session{}, seconds{};
    if (argc != 4 || wstring(argv[1]) != L"--hyper-v-session"
        || !parse(argv[2], session) || !parse(argv[3], seconds)) return 2;
    return observe(session, seconds);
}
