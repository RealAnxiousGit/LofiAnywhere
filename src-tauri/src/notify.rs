use std::process::Command;

pub fn reveal_file_in_explorer(path: &str) {
    let arg = format!("/select,{path}");
    let _ = Command::new("explorer.exe").arg(arg).spawn();
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Shows a Windows toast notification displaying "Saved to <path>" that highlights the file on click.
pub fn show_saved_notification(saved_path: &str) {
    let path_owned = saved_path.to_string();
    std::thread::spawn(move || {
        use windows::core::HSTRING;
        use windows::Data::Xml::Dom::XmlDocument;
        use windows::Foundation::TypedEventHandler;
        use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};

        let body = xml_escape(&format!("Saved to {path_owned}"));
        let xml_str = format!(
            "<toast activationType=\"foreground\"><visual><binding template=\"ToastGeneric\"><text>LofiAnywhere</text><text>{body}</text></binding></visual></toast>"
        );

        let Ok(doc) = XmlDocument::new() else { return };
        if doc.LoadXml(&HSTRING::from(xml_str)).is_err() {
            return;
        }
        let Ok(toast) = ToastNotification::CreateToastNotification(&doc) else {
            return;
        };

        let click_path = path_owned.clone();
        let handler = TypedEventHandler::<ToastNotification, windows::core::IInspectable>::new(
            move |_, _| {
                reveal_file_in_explorer(&click_path);
                Ok(())
            },
        );
        let _ = toast.Activated(&handler);

        // Use AUMID matching tauri.conf.json identifier (or PowerShell fallback if unregistered in dev).
        let aumid = HSTRING::from("com.realanxiousgit.lofianywhere");
        if let Ok(notifier) = ToastNotificationManager::CreateToastNotifierWithId(&aumid) {
            let _ = notifier.Show(&toast);
            // Keep thread alive briefly so the COM activation callback stays registered if clicked promptly.
            std::thread::sleep(std::time::Duration::from_secs(12));
        }
    });
}
