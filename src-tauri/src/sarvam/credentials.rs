use keyring::{Entry, Error};
use zeroize::Zeroizing;

pub type Secret = Zeroizing<String>;
const STORAGE: &str =
    "Secure storage is unavailable. Enable and unlock your system keyring, then retry.";

fn read(entry: &Entry) -> Result<Option<Secret>, &'static str> {
    match entry.get_password() {
        Ok(value) => Ok(Some(Zeroizing::new(value))),
        Err(Error::NoEntry) => Ok(None),
        Err(_) => Err(STORAGE),
    }
}

// Secret Service can wait for the desktop to unlock. Keep it off the UI thread.
async fn access<T: Send + 'static>(
    service: String,
    operation: impl FnOnce(&Entry) -> Result<T, &'static str> + Send + 'static,
) -> Result<T, &'static str> {
    tauri::async_runtime::spawn_blocking(move || {
        let entry = Entry::new(&service, "sarvam").map_err(|_| STORAGE)?;
        operation(&entry)
    })
    .await
    .map_err(|_| STORAGE)?
}

pub async fn load(service: String) -> Result<Option<Secret>, &'static str> {
    access(service, read).await
}

pub async fn save(service: String, key: Secret) -> Result<(), &'static str> {
    access(service, move |entry| {
        entry.set_password(&key).map_err(|_| STORAGE)?;
        if read(entry)?.as_ref() != Some(&key) {
            return Err("Could not verify the saved key. Check your system keyring.");
        }
        Ok(())
    })
    .await
}

pub async fn delete(service: String) -> Result<(), &'static str> {
    access(service, |entry| {
        match entry.delete_credential() {
            Ok(()) | Err(Error::NoEntry) => {}
            Err(_) => return Err(STORAGE),
        }
        if read(entry)?.is_some() {
            return Err("Could not remove the saved key. Check your system keyring.");
        }
        Ok(())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "run with DBUS_SESSION_BUS_ADDRESS set to a nonexistent socket"]
    fn unavailable_keyring_fails_closed() {
        assert_eq!(
            std::env::var("DBUS_SESSION_BUS_ADDRESS").unwrap(),
            "unix:path=/dev/null"
        );
        let service = "com.graceread.unavailable-test".to_owned();
        tauri::async_runtime::block_on(async {
            assert!(matches!(load(service.clone()).await, Err(STORAGE)));
            assert_eq!(
                save(service, Zeroizing::new("marker".to_owned())).await,
                Err(STORAGE)
            );
        });
    }

    #[test]
    #[ignore = "requires an unlocked desktop credential store"]
    fn system_keyring_round_trip() {
        tauri::async_runtime::block_on(async {
            let service = format!("com.graceread.keyring-test.{}", std::process::id());
            assert!(load(service.clone()).await.unwrap().is_none());
            for marker in ["first", "second"] {
                save(service.clone(), Zeroizing::new(marker.to_owned()))
                    .await
                    .unwrap();
                assert!(
                    load(service.clone())
                        .await
                        .unwrap()
                        .is_some_and(|v| *v == marker)
                );
            }
            delete(service.clone()).await.unwrap();
            assert!(load(service).await.unwrap().is_none());
        });
    }
}
