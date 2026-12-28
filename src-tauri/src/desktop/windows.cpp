#define NOMINMAX
#include <coroutine>
#include <cstdint>
#include <string>
#include <windows.h>
#include <commctrl.h>
#include <shobjidl.h>
#include <winrt/Windows.Data.Xml.Dom.h>
#include <winrt/Windows.Foundation.h>
#include <winrt/Windows.UI.Notifications.h>

namespace notifications = winrt::Windows::UI::Notifications;
extern "C" void umi_activate(int64_t id, int64_t due);

static constexpr int key = 0x554D;
static LRESULT CALLBACK hotkey(HWND window, UINT message, WPARAM w, LPARAM l,
                               UINT_PTR subclass, DWORD_PTR) {
    if (message == WM_HOTKEY && w == key) {
        umi_activate(-1, 0);
        return 0;
    }
    if (message == WM_NCDESTROY) RemoveWindowSubclass(window, hotkey, subclass);
    return DefSubclassProc(window, message, w, l);
}

// RegisterHotKey and SetWindowSubclass must run on the window's owning thread.
extern "C" bool umi_shortcut(void *handle, bool enabled) {
    static bool active = false;
    HWND window = static_cast<HWND>(handle);
    if (enabled == active) return true;
    if (enabled) {
        if (!SetWindowSubclass(window, hotkey, key, 0)) return false;
        if (!RegisterHotKey(window, key, MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, 'U')) {
            RemoveWindowSubclass(window, hotkey, key);
            return false;
        }
    } else {
        if (!UnregisterHotKey(window, key)) return false;
        RemoveWindowSubclass(window, hotkey, key);
    }
    active = enabled;
    return true;
}

// Use the AppUserModelID of the Start menu shortcut created by Tauri's NSIS installer.
static notifications::ToastNotifier notifier() {
    return notifications::ToastNotificationManager::CreateToastNotifier(L"app.umi.desktop");
}

struct Apartment {
    Apartment() { winrt::init_apartment(); }
    ~Apartment() { winrt::uninit_apartment(); }
};

extern "C" bool umi_permission(bool) noexcept {
    try {
        Apartment apartment;
        return notifier().Setting() == notifications::NotificationSetting::Enabled;
    } catch (...) { return false; }
}

extern "C" bool umi_notify(int64_t id, int64_t due, bool chinese) noexcept {
    try {
        // Retain the apartment for subsequent toast callbacks on the reminder thread.
        thread_local Apartment apartment;
        auto service = notifier();
        if (service.Setting() != notifications::NotificationSetting::Enabled) return false;
        const wchar_t *body = id ? (chinese ? L"有一条提醒到期了。" : L"A reminder is due.")
                                 : (chinese ? L"多条提醒已到期，打开查看。" : L"Several reminders are due.");
        winrt::Windows::Data::Xml::Dom::XmlDocument xml;
        xml.LoadXml(std::wstring(L"<toast><visual><binding template='ToastGeneric'>"
                                 L"<text>umi</text><text>") + body + L"</text></binding></visual></toast>");
        notifications::ToastNotification toast(xml);
        toast.Activated([id, due](auto const &, auto const &) { umi_activate(id, due); });
        toast.Failed([due](auto const &, auto const &) { umi_activate(-2, due); });
        service.Show(toast);
        return true;
    } catch (...) { return false; }
}

extern "C" int32_t umi_choose_folder(void *owner, uint16_t *out, size_t capacity) noexcept {
    winrt::com_ptr<IFileOpenDialog> picker;
    if (FAILED(CoCreateInstance(__uuidof(FileOpenDialog), nullptr, CLSCTX_INPROC_SERVER,
                                IID_PPV_ARGS(picker.put())))) return -1;
    FILEOPENDIALOGOPTIONS flags;
    if (FAILED(picker->GetOptions(&flags)) ||
        FAILED(picker->SetOptions(flags | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM |
                                  FOS_PATHMUSTEXIST | FOS_DONTADDTORECENT))) return -1;
    HRESULT result = picker->Show(static_cast<HWND>(owner));
    if (result == HRESULT_FROM_WIN32(ERROR_CANCELLED)) return 0;
    winrt::com_ptr<IShellItem> item;
    if (FAILED(result) || FAILED(picker->GetResult(item.put()))) return -1;
    PWSTR path = nullptr;
    if (FAILED(item->GetDisplayName(SIGDN_FILESYSPATH, &path))) return -1;
    size_t length = wcslen(path);
    if (length <= capacity) memcpy(out, path, length * sizeof(*out));
    CoTaskMemFree(path);
    return length <= capacity ? static_cast<int32_t>(length) : -1;
}
