//! The marquee is disabled and transparent to hit testing. Its creating thread also
//! destroys it, even if the mouse leaves Explorer or the hook is uninstalled.
use super::{Click, Position, accessible, hit};
use crate::platform::{desktop::on_sta, spawn_thread};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, POINT, WPARAM},
        System::{SystemServices::SS_GRAYRECT, Threading::GetCurrentThreadId},
        UI::{
            Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE},
            WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, DispatchMessageW, GetCursorPos, HWND_TOPMOST,
                LWA_ALPHA, MSG, PM_REMOVE, PeekMessageW, PostThreadMessageW, SWP_NOACTIVATE,
                SWP_SHOWWINDOW, SetLayeredWindowAttributes, SetWindowPos, WINDOW_STYLE,
                WS_DISABLED, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
                WS_POPUP,
            },
        },
    },
    core::w,
};

pub(super) struct Preview {
    stopped: Arc<AtomicBool>,
    cancelled: Arc<AtomicBool>,
    icon: Arc<AtomicBool>,
}

fn escape() -> bool {
    // SAFETY: read only the current Escape key state.
    (unsafe { GetAsyncKeyState(i32::from(VK_ESCAPE.0)) }) < 0
}

impl Preview {
    pub(super) fn start(click: Click) -> Self {
        let stopped = Arc::new(AtomicBool::new(false));
        let cancelled = Arc::new(AtomicBool::new(false));
        let stop = Arc::clone(&stopped);
        let cancel = Arc::clone(&cancelled);
        let icon = Arc::new(AtomicBool::new(false));
        let confirmed = Arc::clone(&icon);
        // SAFETY: the hook thread already has a message queue.
        let hook = unsafe { GetCurrentThreadId() };
        spawn_thread("desktop-marquee", move || {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            let origin = on_sta(|| hit(&accessible(HWND(click.list as *mut _))?, click.at));
            if stop.load(Ordering::Relaxed) {
                return;
            }
            let background = match origin {
                Ok(0) => true,
                Ok(_) => {
                    confirmed.store(true, Ordering::Release);
                    // The pointer may have crossed the boundary before the hit test finished.
                    // SAFETY: no pointers. The hook rechecks its current press and cursor.
                    let _ = unsafe {
                        PostThreadMessageW(hook, super::super::ICON_READY, WPARAM(0), LPARAM(0))
                    };
                    false
                }
                Err(_) => {
                    log::info!("desktop menu: drag origin unavailable");
                    false
                }
            };
            let overlay = if background && !stop.load(Ordering::Relaxed) {
                overlay_window()
            } else {
                None
            };
            let mut last = click.at;
            while !stop.load(Ordering::Relaxed) {
                if escape() {
                    cancel.store(true, Ordering::Relaxed);
                    break;
                }
                if let Some(hwnd) = overlay {
                    update(hwnd, click.at, &mut last);
                }
                std::thread::sleep(Duration::from_millis(12));
            }
            if let Some(hwnd) = overlay {
                // SAFETY: this thread created and exclusively owns the preview.
                let _ = unsafe { DestroyWindow(hwnd) };
            }
        });
        Self {
            stopped,
            cancelled,
            icon,
        }
    }

    pub(super) fn icon(&self) -> bool {
        self.icon.load(Ordering::Acquire)
    }

    pub(super) fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed) || escape()
    }
}

impl Drop for Preview {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Relaxed);
    }
}

fn overlay_window() -> Option<HWND> {
    // SAFETY: use a predefined class, with no user data or borrowed window name.
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
            w!("STATIC"),
            None,
            WS_POPUP | WS_DISABLED | WINDOW_STYLE(SS_GRAYRECT.0),
            0,
            0,
            0,
            0,
            None,
            None,
            None,
            None,
        )
    }
    .ok()?;
    // SAFETY: this live window has the layered style.
    if unsafe { SetLayeredWindowAttributes(hwnd, COLORREF::default(), 68, LWA_ALPHA) }.is_err() {
        // SAFETY: never expose an opaque preview if setting transparency failed.
        let _ = unsafe { DestroyWindow(hwnd) };
        return None;
    }
    Some(hwnd)
}

fn update(hwnd: HWND, from: Position, last: &mut Position) {
    let mut cursor = POINT::default();
    // SAFETY: cursor is writable and valid for this call.
    if unsafe { GetCursorPos(&raw mut cursor) }.is_ok() && *last != (cursor.x, cursor.y) {
        *last = (cursor.x, cursor.y);
        // SAFETY: only position the worker's disabled window, without changing focus.
        let _ = unsafe {
            SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                from.0.min(cursor.x),
                from.1.min(cursor.y),
                from.0.saturating_sub(cursor.x).saturating_abs(),
                from.1.saturating_sub(cursor.y).saturating_abs(),
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            )
        };
    }
    let mut message = MSG::default();
    // SAFETY: dispatch only initialized messages for this window on its creating thread.
    while unsafe { PeekMessageW(&raw mut message, Some(hwnd), 0, 0, PM_REMOVE) }.as_bool() {
        // SAFETY: the preceding PeekMessageW initialized message.
        unsafe { DispatchMessageW(&raw const message) };
    }
}

#[cfg(test)]
mod tests {
    use super::super::Press;
    use super::*;

    #[test]
    fn desktop_menu_never_hands_off_a_marquee_or_unresolved_press() {
        let icon = Arc::new(AtomicBool::new(false));
        let cancelled = Arc::new(AtomicBool::new(false));
        let press = Press {
            click: Click {
                at: (10, 10),
                drag_from: None,
                list: 1,
                when: std::time::Instant::now()
                    .checked_sub(Duration::from_secs(30))
                    .unwrap_or_else(std::time::Instant::now),
            },
            threshold: (8, 8),
            preview: Some(Preview {
                stopped: Arc::default(),
                cancelled: Arc::clone(&cancelled),
                icon: Arc::clone(&icon),
            }),
        };
        for _ in 0..1000 {
            assert!(!press.should_handoff(|| true));
        }
        icon.store(true, Ordering::Release);
        assert!(!press.should_handoff(|| false));
        assert!(press.should_handoff(|| true));
        cancelled.store(true, Ordering::Relaxed);
        assert!(!press.should_handoff(|| true));
    }
}
