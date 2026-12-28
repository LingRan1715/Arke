// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

#define NOMINMAX
#define WIN32_LEAN_AND_MEAN
#include "GuestGuard.h"
#include "SessionSurface.h"
#include <msctf.h>
#include <objbase.h>

namespace {
// The first edit can appear before text services have been started in a
// shell-less session. Activate them on the same thread before showing the UI.
class InputSession {
    const HRESULT com = CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
    ITfThreadMgr *manager{};
    bool active{};
public:
    InputSession() {
        TfClientId client{};
        if (SUCCEEDED(com) && SUCCEEDED(CoCreateInstance(CLSID_TF_ThreadMgr, nullptr,
                CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&manager))))
            active = SUCCEEDED(manager->Activate(&client));
    }
    InputSession(const InputSession &) = delete;
    InputSession &operator=(const InputSession &) = delete;
    ~InputSession() {
        if (active) manager->Deactivate();
        if (manager) manager->Release();
        if (SUCCEEDED(com)) CoUninitialize();
    }
    bool ready() const { return active; }
};
}

// Lab-only. The installed file manager has no entry point for this image.
// This does not register a shell, change policy, exit Windows or restart Explorer.
int WINAPI wWinMain(HINSTANCE, HINSTANCE, PWSTR commandLine, int) {
    if ((commandLine && *commandLine) || !lab_guest::ordinaryTestSubject()) return 2;
    if (GetShellWindow() || FindWindowW(L"Shell_TrayWnd", nullptr)) return 3;
    SetProcessDPIAware();
    std::array<wchar_t, 32768> image{};
    const auto len = GetModuleFileNameW(nullptr, image.data(), static_cast<DWORD>(image.size()));
    if (!len || len >= image.size()) return 4;
    const auto fixture = std::filesystem::path(image.data()).parent_path() / L"Limen-Sample";
    InputSession input;
    lab_surface::Desktop ui;
    if (!ui.start(fixture, false)) {
        MessageBoxW(nullptr, L"实验面板未能创建。请通过虚拟机连接注销并使用备用账户或检查点恢复。",
            L"Limen · 实验中止", MB_OK | MB_ICONERROR);
        return 5;
    }
    return ui.dispatch(input.ready());
}
