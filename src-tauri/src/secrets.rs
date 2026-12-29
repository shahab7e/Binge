//! Keeps keys and tokens in Windows Credential Manager, never in a plain file.

use crate::identity::VAULT;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{GetLastError, ERROR_NOT_FOUND};
use windows_sys::Win32::Security::Credentials::{
    CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE,
    CRED_TYPE_GENERIC,
};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Runs with a data folder of their own, which are tests, get entries of their
/// own too. They must never use the keys the user has saved, unless told to.
fn entry(name: &str, own_data: bool, real_keys: bool) -> String {
    if own_data && !real_keys { format!("{VAULT}/test/{name}") } else { format!("{VAULT}/{name}") }
}

fn target(name: &str) -> Vec<u16> {
    let set = |key| std::env::var_os(key).is_some();
    wide(&entry(name, set("BINGE_DATA"), set("BINGE_REAL_KEYS")))
}

pub fn read(name: &str) -> Option<String> {
    let target = target(name);
    let mut found: *mut CREDENTIALW = null_mut();
    unsafe {
        if CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut found) == 0 {
            return None;
        }
        let blob = std::slice::from_raw_parts((*found).CredentialBlob, (*found).CredentialBlobSize as usize);
        let value = String::from_utf8(blob.to_vec()).ok();
        CredFree(found as *const _);
        value.filter(|v| !v.is_empty())
    }
}

/// Stores `value`, or removes the entry when it is empty.
pub fn write(name: &str, value: &str) -> Result<(), String> {
    let mut target = target(name);
    let mut user = wide(VAULT);
    unsafe {
        if value.is_empty() {
            if CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) == 0 && GetLastError() != ERROR_NOT_FOUND {
                return Err(format!("could not remove the saved key: {}", std::io::Error::last_os_error()));
            }
            return Ok(());
        }
        let mut credential: CREDENTIALW = std::mem::zeroed();
        credential.Type = CRED_TYPE_GENERIC;
        credential.TargetName = target.as_mut_ptr();
        credential.UserName = user.as_mut_ptr();
        credential.CredentialBlob = value.as_ptr() as *mut u8;
        credential.CredentialBlobSize = value.len() as u32;
        credential.Persist = CRED_PERSIST_LOCAL_MACHINE;
        credential.Comment = null::<u16>() as *mut u16;
        if CredWriteW(&credential, 0) == 0 {
            return Err(format!("could not save the key: {}", std::io::Error::last_os_error()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::VAULT;

    #[test]
    fn test_runs_do_not_see_the_users_keys() {
        assert_eq!(super::entry("tmdb", false, false), format!("{VAULT}/tmdb"));
        assert_eq!(super::entry("tmdb", true, false), format!("{VAULT}/test/tmdb"));
        assert_eq!(super::entry("tmdb", true, true), format!("{VAULT}/tmdb"));
    }

    #[test]
    fn saves_reads_and_removes() {
        let name = format!("test-{}", std::process::id());
        assert_eq!(super::read(&name), None);
        super::write(&name, "not-a-real-key").unwrap();
        assert_eq!(super::read(&name).as_deref(), Some("not-a-real-key"));
        super::write(&name, "").unwrap();
        assert_eq!(super::read(&name), None);
        super::write(&name, "").unwrap();
    }
}
