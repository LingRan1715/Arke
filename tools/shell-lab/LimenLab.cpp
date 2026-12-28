// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

// Test-only Win32 host. No shell registration, desktop switch, global hotkeys or hooks.
// Only the controller creates the private desktop. It never connects to it.
#define NOMINMAX
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <objbase.h>
#include <shellapi.h>
#include <algorithm>
#include <array>
#include <filesystem>
#include <iostream>
#include <string>
#include <vector>
#include "SessionSurface.h"

namespace fs = std::filesystem;
using std::wstring;

namespace {
void require(bool ok, const char *step) {
    if (!ok) throw std::runtime_error(step);
}

struct Desktop {
    HDESK handle;
    ~Desktop() { if (handle) CloseDesktop(handle); }
    void close(const char *where) {
        if (!CloseDesktop(handle)) {
            throw std::runtime_error(std::string(where) + "-" + std::to_string(GetLastError()));
        }
        handle = nullptr;
    }
};

wstring nameOf(HDESK handle) {
    std::array<wchar_t, 256> name{};
    DWORD needed = 0;
    require(handle && GetUserObjectInformationW(handle, UOI_NAME, name.data(),
        static_cast<DWORD>(sizeof(name)), &needed), "desktop-identity");
    return name.data();
}

wstring inputName() {
    Desktop input{OpenInputDesktop(0, FALSE, DESKTOP_READOBJECTS)};
    wstring result = nameOf(input.handle);
    input.close("close-input-reference");
    return result;
}

bool ordinaryUser() {
    HANDLE token{};
    if (!OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &token)) return false;
    TOKEN_ELEVATION elevation{};
    DWORD bytes{};
    BOOL ok = GetTokenInformation(token, TokenElevation, &elevation, sizeof(elevation), &bytes);
    CloseHandle(token);
    return ok && !elevation.TokenIsElevated;
}

struct Window {
    HWND hwnd{};
    Window() = default;
    Window(const Window &) = delete;
    Window &operator=(const Window &) = delete;
    ~Window() { if (hwnd && IsWindow(hwnd)) DestroyWindow(hwnd); }
    void close() {
        require(hwnd && DestroyWindow(hwnd), "destroy-window");
        hwnd = nullptr;
    }
    void open(const wchar_t *title, int offset) {
        require(!hwnd, "duplicate-window");
        hwnd = CreateWindowExW(0, L"STATIC", title, WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            offset, offset, 600, 375, nullptr, nullptr, GetModuleHandleW(nullptr), nullptr);
        require(hwnd != nullptr, "create-window");
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
    HWND child(const wchar_t *kind, const wchar_t *text, int y, int height, DWORD flags) const {
        HWND h = CreateWindowExW(0, kind, text, WS_VISIBLE | WS_CHILD | flags,
            20, y, 540, height, hwnd, nullptr, GetModuleHandleW(nullptr), nullptr);
        require(h != nullptr, "create-control");
        SendMessageW(h, WM_SETFONT, reinterpret_cast<WPARAM>(GetStockObject(DEFAULT_GUI_FONT)), FALSE);
        return h;
    }
};

void focusOn(HWND control) {
    SetFocus(control);
    require(GetFocus() == control, "focus");
}
wstring caption(HWND window) {
    std::array<wchar_t, 128> buf{};
    GetWindowTextW(window, buf.data(), static_cast<int>(buf.size()));
    return buf.data();
}

struct Folder {
    Window win;
    HWND list{}, edit{};
    void open(const fs::path &sample) {
        win.open(L"Limen · 文件窗口实验", 85);
        edit = win.child(L"EDIT", L"", 16, 32, WS_BORDER | ES_AUTOHSCROLL | WS_TABSTOP);
        list = win.child(L"LISTBOX", L"", 65, 235, WS_BORDER | LBS_NOTIFY | WS_TABSTOP);
        for (const auto &entry : fs::directory_iterator(sample)) {
            const auto label = entry.path().filename().wstring();
            require(SendMessageW(list, LB_ADDSTRING, 0, reinterpret_cast<LPARAM>(label.c_str())) >= 0,
                    "list-add");
        }
    }
    void verifySelection() const {
        require(SendMessageW(list, LB_GETCOUNT, 0, 0) == 2, "list-count");
        constexpr auto target = L"Limen-测试.txt";
        const auto found = SendMessageW(list, LB_FINDSTRINGEXACT, static_cast<WPARAM>(-1),
                                         reinterpret_cast<LPARAM>(target));
        require(found >= 0 && SendMessageW(list, LB_SETCURSEL, found, 0) == found, "locate");
        focusOn(list);
        require(SendMessageW(list, LB_GETCURSEL, 0, 0) == found, "selection");
        // This tests Unicode controls only. No real IME, input injection or clipboard.
        focusOn(edit);
        require(SetWindowTextW(edit, L"中文路径 · α") && caption(edit) == L"中文路径 · α", "unicode");
    }
};

struct Props {
    int ours = 0, foreign = 0, foreignVisible = 0, inputHelpers = 0;
    std::string visibleClasses;
};
int peakIndicators = 0;
BOOL CALLBACK enumerate(HWND window, LPARAM context) {
    auto &props = *reinterpret_cast<Props *>(context);
    DWORD pid = 0;
    GetWindowThreadProcessId(window, &pid);
    if (pid != GetCurrentProcessId()) {
        ++props.foreign;
        if (IsWindowVisible(window)) ++props.foreignVisible;
    } else if (IsWindowVisible(window)) {
        char kind[80]{};
        GetClassNameA(window, kind, 80);
        // The system creates these input indicators inside a GUI process
        // with a focused EDIT. Keep them in a separate, visible count.
        // The supervisor still rejects ANY other-process HWND after exit.
        if (!strcmp(kind, "UAC_InputIndicatorOverlayWnd") || !strcmp(kind, "UAC Input Indicator")) {
            ++props.inputHelpers;
            return TRUE;
        }
        ++props.ours;
        props.visibleClasses += std::string(" ") + kind;
    }
    return TRUE;
}
void checkWindows(HDESK desktop, int expected) {
    Props props;
    SetLastError(ERROR_SUCCESS);
    BOOL ok = EnumDesktopWindows(desktop, enumerate, reinterpret_cast<LPARAM>(&props));
    const auto error = GetLastError();
    require(ok || (error == ERROR_SUCCESS && expected == 0), "enumerate-desktop");
    peakIndicators = (std::max)(peakIndicators, props.inputHelpers);
    if (props.foreign || props.ours != expected) {
        std::cerr << "expected=" << expected << " visible=" << props.ours << " foreign=" << props.foreign
                  << " other_visible=" << props.foreignVisible << " input_helpers=" << props.inputHelpers
                  << " owned_classes=" << props.visibleClasses << '\n';
        throw std::runtime_error("unexpected-windows");
    }
}

#include "TrayProbe.h"
#include "LossProbe.h"

HDESK verifiedDesktop(const wstring &name) {
    HDESK desktop = GetThreadDesktop(GetCurrentThreadId());
    GUID parsed{};
    require(name.size() == 47 && name.compare(0, 9, L"LimenLab-") == 0
        && SUCCEEDED(CLSIDFromString(name.c_str() + 9, &parsed)), "bad-host-name");
    require(nameOf(desktop) == name && inputName() != name, "verify");
    checkWindows(desktop, 0);
    bool shell = GetShellWindow() != nullptr;
    bool tray = FindWindowW(L"Shell_TrayWnd", nullptr) != nullptr;
    std::cout << "shell_window=" << shell << " tray_window=" << tray << '\n';
    require(!tray && !shell, "shell-present");
    return desktop;
}

// End this private worker without unwinding the UI. Nothing in the failed
// process, including its own recovery window, can help the next process.
constexpr DWORD lostHost = 47;
[[noreturn]] void loseHost(const wstring &name, const fs::path &sample) {
    const auto desktop = verifiedDesktop(name);
    lab_surface::Desktop surface;
    require(surface.start(sample, true) && surface.check(true), "before-host-loss");
    checkWindows(desktop, 1);
    std::cout << "host_before_loss=responsive\n" << std::flush;
    ExitProcess(lostHost);
}

void rescueAfterLoss(const wstring &name) {
    const auto desktop = verifiedDesktop(name);
    lab_surface::Desktop rescue;
    require(rescue.start({}, true) && rescue.check(false), "external-rescue-controls");
    checkWindows(desktop, 1);
    require(rescue.close(), "close-external-rescue");
    checkWindows(desktop, 0);
    std::cout << "external_rescue=focused+clicked+instructions fixture=none\n";
}

void probe(const wstring &name, const fs::path &sample) {
    const auto desktop = verifiedDesktop(name);
    {
        loss_sample::Sibling child(name);
        loss_sample::run(desktop, child);
    }
    checkWindows(desktop, 0);
    tray_sample::run();
    checkWindows(desktop, 0);
    {
        lab_surface::Desktop live;
        require(live.start(sample, true) && live.check(true), "session-surface");
        checkWindows(desktop, 1);
        require(live.close(), "release-live-surface");
    }
    std::cout << "valid_surface=closed\n";
    checkWindows(desktop, 0);
    {
        lab_surface::Desktop missing;
        require(missing.start(sample.parent_path() / L"Absent" / L"Limen-Sample", true)
            && missing.check(false), "session-surface-without-fixture");
        checkWindows(desktop, 1);
        require(missing.close(), "release-missing-surface");
    }
    std::cout << "missing_surface=closed\n";
    checkWindows(desktop, 0);
    std::cout << "guest_controls=open+locate+switch+return fixture_missing=rescue-only\n";
    {
        Window rescue;
        rescue.open(L"Limen · 独立恢复入口", 25);
        HWND back = rescue.child(L"BUTTON", L"返回恢复界面", 32, 44, WS_TABSTOP | BS_PUSHBUTTON);
        Folder folder;
        folder.open(sample);
        checkWindows(desktop, 2);
        folder.verifySelection();
        focusOn(back);
        focusOn(folder.list);
        std::cout << "directory=ok locate=ok focus=ok unicode_control=ok\n";
        // The file window can disappear without taking the recovery UI with it.
        folder.win.close();
        checkWindows(desktop, 1);
        focusOn(back);
        require(IsWindowEnabled(back) && caption(back) == L"返回恢复界面", "rescue");
        folder.open(sample);
        folder.verifySelection();
        folder.win.close();
        rescue.close();
        std::cout << "loss_of_window=ok reopen=ok\n";
    }
    checkWindows(desktop, 0);
    std::cout << "host_app_windows=0 input_indicator_peak=" << peakIndicators << '\n';
}

loss_sample::Handle logHandle(DWORD which) {
    auto source = GetStdHandle(which);
    HANDLE duplicate{};
    require(source && source != INVALID_HANDLE_VALUE && GetFileType(source) == FILE_TYPE_PIPE
        && DuplicateHandle(GetCurrentProcess(), source, GetCurrentProcess(), &duplicate,
            0, TRUE, DUPLICATE_SAME_ACCESS), "test-output-pipe");
    return loss_sample::Handle(duplicate);
}

// Do not attach a thread of the supervisor to the lab. A Win32 subsystem
// can retain a reference even after the last visible window has gone away.
// Give the whole GUI host a clean process boundary.
void supervise(HDESK desktop, wstring name, const fs::path &sample) {
    require(nameOf(desktop) == name && inputName() != name, "private-required");
    checkWindows(desktop, 0);
    std::array<wchar_t, 32768> exe{};
    const auto len = GetModuleFileNameW(nullptr, exe.data(), static_cast<DWORD>(exe.size()));
    require(len > 0 && len < exe.size(), "host-path");
    const auto folder = sample.parent_path();
    auto out = logHandle(STD_OUTPUT_HANDLE);
    auto err = logHandle(STD_ERROR_HANDLE);
    SECURITY_ATTRIBUTES attr{sizeof(SECURITY_ATTRIBUTES), nullptr, TRUE};
    loss_sample::Handle in(CreateFileW(L"NUL", GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE,
        &attr, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr));
    require(in.value && in.value != INVALID_HANDLE_VALUE, "null-input");
    STARTUPINFOW startup{};
    startup.cb = sizeof(startup);
    startup.lpDesktop = name.data();
    startup.dwFlags = STARTF_USESTDHANDLES;
    startup.hStdOutput = out.value;
    startup.hStdError = err.value;
    startup.hStdInput = in.value;
    const auto run = [&](const wchar_t *mode, DWORD timeout) {
        require(inputName() != name, "private-worker-only");
        // Only the worker we create and its test children belong to this job.
        // A timeout or supervisor exit must not leave one holding the desktop.
        loss_sample::Handle job(CreateJobObjectW(nullptr, nullptr));
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION limit{};
        limit.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        require(job.value && SetInformationJobObject(job.value, JobObjectExtendedLimitInformation,
            &limit, sizeof(limit)), "worker-job");
        auto command = L"\"" + wstring(exe.data()) + L"\" " + mode + L" " + name;
        PROCESS_INFORMATION info{};
        require(CreateProcessW(exe.data(), command.data(), nullptr, nullptr, TRUE,
            CREATE_NO_WINDOW | CREATE_SUSPENDED,
            nullptr, folder.c_str(), &startup, &info) != FALSE, "launch-private-host");
        loss_sample::Handle process(info.hProcess), thread(info.hThread);
        if (!AssignProcessToJobObject(job.value, process.value)) {
            TerminateProcess(process.value, 1);
            WaitForSingleObject(process.value, 1000);
            throw std::runtime_error("attach-worker");
        }
        require(ResumeThread(thread.value) == 1, "resume-worker");
        DWORD status{};
        require(WaitForSingleObject(process.value, timeout) == WAIT_OBJECT_0
            && GetExitCodeProcess(process.value, &status), "private-host-exit");
        checkWindows(desktop, 0);
        require(peakIndicators == 0, "leftover-indicator");
        return status;
    };
    require(run(L"--lab-host", 9000) == 0, "normal-probe");
    std::cout << "supervisor=separate host=exited windows_remaining=0\n";
    require(run(L"--lab-drop", 4000) == lostHost, "host-loss-not-observed");
    const auto start = GetTickCount64();
    require(run(L"--lab-rescue", 4000) == 0, "independent-recovery");
    std::cout << "host_lost=47 windows_remaining=0 rescue_process=ok login_restore=untested"
              << " recovery_roundtrip_ms=" << GetTickCount64() - start << '\n';
}
}  // namespace

int wmain(int argc, wchar_t **argv) {
    if (argc != 3) return 2;
    try {
        require(ordinaryUser(), "ordinary-user-required");
        if (wstring(argv[1]) == L"--lab-child") return loss_sample::child(argv[2]);
        if (wstring(argv[1]) == L"--lab-rescue") {
            rescueAfterLoss(argv[2]);
            return 0;
        }
        const bool drop = wstring(argv[1]) == L"--lab-drop";
        const bool host = drop || wstring(argv[1]) == L"--lab-host";
        if (!host && wstring(argv[1]) != L"--self-test") return 2;
        const fs::path sample = host ? fs::current_path() / L"Limen-Sample" : fs::path(argv[2]);
        require(sample.is_absolute() && sample.filename() == L"Limen-Sample" &&
                fs::is_regular_file(sample / L"Limen-测试.txt") && fs::is_directory(sample / L"子目录"),
                "missing-fixture");
        if (drop) loseHost(argv[2], sample);
        if (host) {
            probe(argv[2], sample);
            return 0;
        }
        const auto originalInput = inputName();
        GUID id{};
        wchar_t suffix[40]{};
        require(SUCCEEDED(CoCreateGuid(&id)) && StringFromGUID2(id, suffix, 40), "lab-id");
        wstring name = wstring(L"LimenLab-") + suffix;
        constexpr DWORD access = DESKTOP_READOBJECTS | DESKTOP_WRITEOBJECTS |
            DESKTOP_CREATEWINDOW | DESKTOP_CREATEMENU | DESKTOP_ENUMERATE;
        Desktop lab{CreateDesktopW(name.c_str(), nullptr, nullptr, 0, access, nullptr)};
        require(lab.handle && nameOf(lab.handle) == name, "create-desktop");
        supervise(lab.handle, name, sample);
        lab.close("close-lab");
        require(inputName() == originalInput, "input-desktop-changed");
        std::cout << "ordinary_user=ok private_desktop=closed input_desktop=unchanged\n";
        return 0;
    } catch (const fs::filesystem_error &) {
        std::cerr << "failed=fixture-io\n";
    } catch (const std::exception &e) {
        std::cerr << "failed=" << e.what() << '\n';
    }
    return 1;
}
