use std::path::Path;
use std::process::Command;

pub fn reveal_file_in_explorer(path: &str) {
    let p = Path::new(path);
    if p.is_dir() || p.extension().is_none() {
        let _ = std::fs::create_dir_all(p);
        let _ = Command::new("explorer.exe").arg(path).spawn();
    } else {
        let arg = format!("/select,{path}");
        let _ = Command::new("explorer.exe").arg(arg).spawn();
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Registers our HKCU AppUserModelId so Windows toast notifications work in both installed and portable builds.
fn ensure_aumid_registered() {
    use windows::core::w;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, REG_SZ,
    };

    unsafe {
        let mut hkey = HKEY::default();
        let subkey = w!("Software\\Classes\\AppUserModelId\\com.realanxiousgit.lofianywhere");
        let status = RegCreateKeyW(HKEY_CURRENT_USER, subkey, &mut hkey);
        if status.is_ok() {
            let name_utf16: Vec<u16> = "LofiAnywhere\0".encode_utf16().collect();
            let byte_slice = std::slice::from_raw_parts(
                name_utf16.as_ptr() as *const u8,
                name_utf16.len() * 2,
            );
            let _ = RegSetValueExW(hkey, w!("DisplayName"), 0, REG_SZ, Some(byte_slice));
            let _ = RegCloseKey(hkey);
        }
    }
}

/// Shows a Windows toast notification displaying "Saved to <path>" that highlights the file on click.
pub fn show_saved_notification(saved_path: &str) {
    let path_owned = saved_path.to_string();
    std::thread::spawn(move || {
        use windows::core::HSTRING;
        use windows::Data::Xml::Dom::XmlDocument;
        use windows::Foundation::TypedEventHandler;
        use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
        use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

        unsafe {
            let com_inited = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            ensure_aumid_registered();

            let body = xml_escape(&format!("Saved to {path_owned}"));
            let xml_str = format!(
                "<toast activationType=\"foreground\"><visual><binding template=\"ToastGeneric\"><text>LofiAnywhere</text><text>{body}</text></binding></visual></toast>"
            );

            if let Ok(doc) = XmlDocument::new() {
                if doc.LoadXml(&HSTRING::from(xml_str)).is_ok() {
                    if let Ok(toast) = ToastNotification::CreateToastNotification(&doc) {
                        let click_path = path_owned.clone();
                        let handler = TypedEventHandler::<ToastNotification, windows::core::IInspectable>::new(
                            move |_, _| {
                                reveal_file_in_explorer(&click_path);
                                Ok(())
                            },
                        );
                        let _ = toast.Activated(&handler);

                        let aumid = HSTRING::from("com.realanxiousgit.lofianywhere");
                        if let Ok(notifier) = ToastNotificationManager::CreateToastNotifierWithId(&aumid) {
                            let _ = notifier.Show(&toast);
                            std::thread::sleep(std::time::Duration::from_secs(12));
                        }
                    }
                }
            }

            if com_inited {
                CoUninitialize();
            }
        }
    });
}
