use super::credentials::Secret;
use tauri::WebviewWindow;
use zeroize::Zeroizing;

const FAILED: &str = "Could not open the secure key prompt. Restart GraceRead and try again.";
type Outcome = Result<Option<Secret>, &'static str>;

// Only the native dialog and the backend see the password. No key argument
// crosses the WebView's command bridge in either direction.
pub async fn request(window: WebviewWindow) -> Outcome {
    let (send, receive) = tokio::sync::oneshot::channel();
    let parent = window.clone();
    window
        .run_on_main_thread(move || {
            let _ = send.send(show(&parent));
        })
        .map_err(|_| FAILED)?;
    receive.await.map_err(|_| FAILED)?
}

#[cfg(target_os = "linux")]
fn show(window: &WebviewWindow) -> Outcome {
    let parent = window.gtk_window().map_err(|_| FAILED)?;
    let (dialog, field) = password_dialog(&parent);
    Ok(run_dialog(dialog, field))
}

#[cfg(target_os = "linux")]
fn password_dialog(parent: &impl gtk::prelude::IsA<gtk::Window>) -> (gtk::Dialog, gtk::Entry) {
    use gtk::{DialogFlags, ResponseType, prelude::*};
    let dialog = gtk::Dialog::with_buttons(
        Some("Connect Sarvam AI"),
        Some(parent),
        DialogFlags::MODAL | DialogFlags::DESTROY_WITH_PARENT,
        &[
            ("Cancel", ResponseType::Cancel),
            ("Connect", ResponseType::Accept),
        ],
    );
    let field = gtk::Entry::new();
    field.set_visibility(false);
    field.set_input_purpose(gtk::InputPurpose::Password);
    field.set_activates_default(true);
    field.set_width_chars(42);
    let label = gtk::Label::with_mnemonic("_Sarvam API subscription key");
    label.set_mnemonic_widget(Some(&field));
    label.set_xalign(0.0);
    let area = dialog.content_area();
    area.set_border_width(16);
    area.set_spacing(8);
    area.add(&label);
    area.add(&field);
    dialog.set_default_response(ResponseType::Accept);
    (dialog, field)
}

#[cfg(target_os = "linux")]
fn run_dialog(dialog: gtk::Dialog, field: gtk::Entry) -> Option<Secret> {
    use gtk::{ResponseType, prelude::*};
    dialog.show_all();
    field.grab_focus();
    let answer =
        (dialog.run() == ResponseType::Accept).then(|| Zeroizing::new(field.text().to_string()));
    field.set_text("");
    dialog.close();
    answer
}

#[cfg(target_os = "macos")]
fn show(_: &WebviewWindow) -> Outcome {
    use objc2::{MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{NSAlert, NSAlertFirstButtonReturn, NSSecureTextField};
    use objc2_foundation::{NSPoint, NSRect, NSSize, ns_string};
    let main = MainThreadMarker::new().ok_or(FAILED)?;
    let dialog = NSAlert::new(main);
    dialog.setMessageText(ns_string!("Connect Sarvam AI"));
    dialog.setInformativeText(ns_string!("Enter your Sarvam API subscription key."));
    let field = NSSecureTextField::initWithFrame(
        NSSecureTextField::alloc(main),
        NSRect::new(NSPoint::new(0., 0.), NSSize::new(320., 24.)),
    );
    dialog.setAccessoryView(Some(&field));
    dialog.window().setInitialFirstResponder(Some(&field));
    dialog.addButtonWithTitle(ns_string!("Connect"));
    dialog.addButtonWithTitle(ns_string!("Cancel"));
    let answer = (dialog.runModal() == NSAlertFirstButtonReturn)
        .then(|| Zeroizing::new(field.stringValue().to_string()));
    field.setStringValue(ns_string!(""));
    Ok(answer)
}

#[cfg(windows)]
fn show(window: &WebviewWindow) -> Outcome {
    use windows_sys::{
        Win32::{Foundation::ERROR_CANCELLED, Security::Credentials::*},
        core::w,
    };
    let info = CREDUI_INFOW {
        cbSize: std::mem::size_of::<CREDUI_INFOW>() as u32,
        hwndParent: window.hwnd().map_err(|_| FAILED)?.0,
        pszMessageText: w!("Enter your Sarvam API subscription key in the password field."),
        pszCaptionText: w!("Connect Sarvam AI"),
        ..Default::default()
    };
    let mut user = [0u16; CREDUI_MAX_USERNAME_LENGTH as usize + 1];
    for (slot, ch) in user.iter_mut().zip("Sarvam".encode_utf16()) {
        *slot = ch;
    }
    let mut password = Zeroizing::new([0u16; 256]);
    // SAFETY: The null-terminated strings, parent and sized writable buffers
    // remain valid for this synchronous dialog. Only keyring persists a key.
    let result = unsafe {
        CredUIPromptForCredentialsW(
            &info,
            w!("GraceRead"),
            std::ptr::null(),
            0,
            user.as_mut_ptr(),
            user.len() as u32,
            password.as_mut_ptr(),
            password.len() as u32,
            std::ptr::null_mut(),
            CREDUI_FLAGS_GENERIC_CREDENTIALS
                | CREDUI_FLAGS_ALWAYS_SHOW_UI
                | CREDUI_FLAGS_DO_NOT_PERSIST
                | CREDUI_FLAGS_KEEP_USERNAME,
        )
    };
    match result {
        ERROR_CANCELLED => Ok(None),
        0 => {
            let end = password.iter().position(|v| *v == 0).ok_or(FAILED)?;
            Ok(Some(Zeroizing::new(
                String::from_utf16(&password[..end]).map_err(|_| FAILED)?,
            )))
        }
        _ => Err(FAILED),
    }
}

#[cfg(all(test, target_os = "linux"))]
#[test]
#[ignore = "opens the Linux credential dialog on a desktop"]
fn native_prompt_masks_input_and_handles_cancel() {
    use gtk::{ResponseType, prelude::*};
    gtk::init().unwrap();
    let parent = gtk::Window::new(gtk::WindowType::Toplevel);
    for response in [ResponseType::Accept, ResponseType::Cancel] {
        let (dialog, field) = password_dialog(&parent);
        assert!(!EntryExt::is_visible(&field));
        assert_eq!(field.input_purpose(), gtk::InputPurpose::Password);
        field.set_text("non-secret test marker");
        let control = dialog.clone();
        gtk::glib::idle_add_local_once(move || control.response(response));
        let result = run_dialog(dialog, field.clone());
        assert!(field.text().is_empty());
        if response == ResponseType::Accept {
            assert!(result.is_some_and(|s| *s == "non-secret test marker"));
        } else {
            assert!(result.is_none());
        }
    }
}
