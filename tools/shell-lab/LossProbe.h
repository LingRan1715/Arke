// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

// One throwaway sibling process on this lab's non-input desktop. No process
// enumeration by image name and no method for shutting down arbitrary apps.
namespace loss_sample {
constexpr DWORD simulatedLoss = 37;
constexpr DWORD limit = 3500;
struct Handle {
    HANDLE value;
    explicit Handle(HANDLE h) : value(h) {}
    Handle(const Handle &) = delete;
    Handle &operator=(const Handle &) = delete;
    ~Handle() { if (value) CloseHandle(value); }
};

struct Gate {
    Handle handle;
    Gate(const wstring &name, const wchar_t *stage, bool create)
        : handle(get(L"Local\\" + name + stage, create)) {}
    static HANDLE get(const wstring &key, bool create) {
        if (!create) return OpenEventW(EVENT_MODIFY_STATE | SYNCHRONIZE, FALSE, key.c_str());
        HANDLE gate = CreateEventW(nullptr, TRUE, FALSE, key.c_str());
        if (gate && GetLastError() == ERROR_ALREADY_EXISTS) {
            CloseHandle(gate);
            return nullptr;
        }
        return gate;
    }
    void notify() const { require(SetEvent(handle.value) != FALSE, "signal-sibling"); }
    void wait() const {
        require(WaitForSingleObject(handle.value, limit) == WAIT_OBJECT_0, "wait-sibling");
    }
};

struct Rendezvous {
    Gate blank, draw, visible, stop;
    Rendezvous(const wstring &name, bool create) :
        blank(name, L"-blank", create), draw(name, L"-draw", create),
        visible(name, L"-visible", create), stop(name, L"-stop", create) {
        require(blank.handle.value && draw.handle.value && visible.handle.value && stop.handle.value,
            "sibling-events");
    }
};

int child(const wstring &name) {
    GUID parsed{};
    require(name.size() == 47 && name.compare(0, 9, L"LimenLab-") == 0
            && SUCCEEDED(CLSIDFromString(name.c_str() + 9, &parsed)), "bad-child-name");
    const auto desktop = GetThreadDesktop(GetCurrentThreadId());
    require(desktop && nameOf(desktop) == name && inputName() != name && !GetShellWindow()
        && !FindWindowW(L"Shell_TrayWnd", nullptr), "child-isolation");
    Rendezvous state(name, false);
    state.blank.notify();
    state.draw.wait();
    Window win;
    win.open(L"Limen · 隔离故障样本", 140);
    state.visible.notify();
    // Deliberately stop pumping only this test process's messages for a
    // bounded wait. An absent parent cannot leave an indefinite hang.
    state.stop.wait();
    // Use ordinary process exit without a successful handoff. USER32
    // disposes of its windows, including this one.
    win.hwnd = nullptr;
    return static_cast<int>(simulatedLoss);
}

struct ClientWindow {
    DWORD pid;
    HWND found{};
    unsigned count = 0;
    static BOOL CALLBACK visit(HWND hwnd, LPARAM param) {
        auto &context = *reinterpret_cast<ClientWindow *>(param);
        DWORD owner{};
        GetWindowThreadProcessId(hwnd, &owner);
        if (owner == context.pid && IsWindowVisible(hwnd)) {
            context.found = hwnd;
            ++context.count;
        }
        return TRUE;
    }
    void check(HDESK desktop, unsigned expected) {
        count = 0;
        found = nullptr;
        require(EnumDesktopWindows(desktop, visit, reinterpret_cast<LPARAM>(this)) && count == expected,
                "sibling-window-count");
    }
};

void rescue(HWND button, HWND panel) {
    require(IsWindowEnabled(button) && IsWindowVisible(button), "recovery-button");
    focusOn(button);
    ShowWindow(panel, SW_HIDE);
    SendMessageW(button, BM_CLICK, 0, 0);
    require(IsWindowVisible(panel) && !caption(panel).empty(), "recovery-panel");
}

LRESULT CALLBACK recoveryProc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    if (msg == WM_COMMAND && HIWORD(wp) == BN_CLICKED && lp != 0) {
        if (auto info = GetDlgItem(hwnd, 9)) ShowWindow(info, SW_SHOWNA);
        return 0;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}

// The sibling shares the lab host's desktop. The outer supervisor never
// connects its own threads to this desktop.
struct Sibling {
    Rendezvous state;
    PROCESS_INFORMATION info{};
    explicit Sibling(wstring name) : state(name, true) {
        std::array<wchar_t, 32768> file{};
        const auto len = GetModuleFileNameW(nullptr, file.data(), static_cast<DWORD>(file.size()));
        require(len > 0 && len < file.size(), "sibling-path");
        auto command = L"\"" + wstring(file.data()) + L"\" --lab-child " + name;
        STARTUPINFOW startup{};
        startup.cb = sizeof(startup);
        startup.lpDesktop = name.data();
        require(CreateProcessW(file.data(), command.data(), nullptr, nullptr, FALSE, CREATE_NO_WINDOW,
            nullptr, nullptr, &startup, &info) != FALSE, "launch-sibling");
        CloseHandle(info.hThread);
    }
    Sibling(const Sibling &) = delete;
    Sibling &operator=(const Sibling &) = delete;
    ~Sibling() {
        SetEvent(state.draw.handle.value);
        SetEvent(state.stop.handle.value);
        WaitForSingleObject(info.hProcess, limit);
        CloseHandle(info.hProcess);
    }
};

void run(HDESK desktop, Sibling &other) {
    const auto module = GetModuleHandleW(nullptr);
    WNDCLASSW cls{};
    cls.lpfnWndProc = recoveryProc;
    cls.hInstance = module;
    cls.lpszClassName = L"LimenLabRescue";
    require(RegisterClassW(&cls) != 0, "recovery-class");
    Window win;
    win.hwnd = CreateWindowExW(0, cls.lpszClassName, L"Limen · 救援实验", WS_OVERLAPPEDWINDOW,
        25, 25, 600, 375, nullptr, nullptr, module, nullptr);
    require(win.hwnd != nullptr, "recovery-window");
    const auto back = win.child(L"BUTTON", L"返回恢复界面", 24, 42, WS_TABSTOP | BS_PUSHBUTTON);
    const auto panel = win.child(L"STATIC",
        L"仅供隔离实验。测试宿主尚未就绪或已退出，可从此处查看恢复说明。", 90, 92, SS_LEFT);
    SetWindowLongPtrW(panel, GWLP_ID, 9);
    ShowWindow(win.hwnd, SW_SHOWNOACTIVATE);

    auto &state = other.state;
    ClientWindow app{other.info.dwProcessId};
    const auto process = other.info.hProcess;
    state.blank.wait();
    app.check(desktop, 0);
    rescue(back, panel);
    state.draw.notify();
    state.visible.wait();
    app.check(desktop, 1);
    DWORD_PTR result{};
    SetLastError(ERROR_SUCCESS);
    const auto delivered = SendMessageTimeoutW(app.found, WM_APP + 118, 0, 0,
        SMTO_ABORTIFHUNG | SMTO_BLOCK, 75, &result);
    const auto error = GetLastError();
    require(!delivered && (error == ERROR_TIMEOUT || error == ERROR_SUCCESS)
        && WaitForSingleObject(process, 0) == WAIT_TIMEOUT, "client-timeout");
    rescue(back, panel);
    state.stop.notify();
    DWORD status = 0;
    require(WaitForSingleObject(process, limit) == WAIT_OBJECT_0
        && GetExitCodeProcess(process, &status) && status == simulatedLoss, "sibling-exit");
    app.check(desktop, 0);
    rescue(back, panel);
    win.close();
    require(UnregisterClassW(cls.lpszClassName, module) != 0, "recovery-unregister");
    std::cout << "private_child=exited blank=detected hung=timed-out process_loss=detected "
                 "rescue_panel=3/3 login_restore=untested\n";
}
} // namespace loss_sample
