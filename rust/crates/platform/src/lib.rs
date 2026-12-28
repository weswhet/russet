//! Native subprocess services. No shell interpolation or Python runtime.
use std::ffi::OsStr;
use std::process::{Command, Output};
pub mod backend;
pub mod case_fold;
pub mod chocolatey;
pub mod downloads;
pub mod github;
pub mod signature;

/// AutoPkg's preference domain. Only `russet migrate` reads it, and Russet
/// never writes it.
pub const AUTOPKG_DOMAIN: &str = "com.github.autopkg";
/// Russet's own preference domain.
pub const RUSSET_DOMAIN: &str = "com.github.russet";

/// Read a preference from Russet's domain. `RUSSET_PREFERENCES_FILE` replaces
/// that domain, so tests that set it never read the user's settings.
pub fn russet_preference(key: &str) -> Result<Option<plist::Value>, String> {
    if std::env::var_os("RUSSET_PREFERENCES_FILE").is_some() {
        return Ok(None);
    }
    preference(RUSSET_DOMAIN, key)
}

/// Read an application preference using the user's native macOS preference domain.
#[cfg(target_os = "macos")]
pub fn preference(domain: &str, key: &str) -> Result<Option<plist::Value>, String> {
    use core_foundation_sys::{
        base::{CFRelease, CFTypeRef},
        data::{CFDataGetBytePtr, CFDataGetLength},
        preferences::CFPreferencesCopyAppValue,
        propertylist::{kCFPropertyListXMLFormat_v1_0, CFPropertyListCreateData},
        string::{kCFStringEncodingUTF8, CFStringCreateWithCString},
    };
    use std::{ffi::CString, ptr};
    struct Owned(CFTypeRef);
    impl Drop for Owned {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { CFRelease(self.0) }
            }
        }
    }
    let domain = CString::new(domain).map_err(|e| e.to_string())?;
    let key = CString::new(key).map_err(|e| e.to_string())?;
    // Every Create/Copy object is released once. The borrowed CFData bytes are
    // parsed before their owner is dropped.
    unsafe {
        let domain = Owned(
            CFStringCreateWithCString(ptr::null(), domain.as_ptr(), kCFStringEncodingUTF8).cast(),
        );
        let key = Owned(
            CFStringCreateWithCString(ptr::null(), key.as_ptr(), kCFStringEncodingUTF8).cast(),
        );
        if domain.0.is_null() || key.0.is_null() {
            return Err("Cannot allocate preference key".into());
        }
        let value = CFPreferencesCopyAppValue(key.0.cast(), domain.0.cast());
        if value.is_null() {
            return Ok(None);
        }
        let value = Owned(value);
        let mut error = ptr::null_mut();
        let bytes = CFPropertyListCreateData(
            ptr::null(),
            value.0,
            kCFPropertyListXMLFormat_v1_0,
            0,
            &mut error,
        );
        if !error.is_null() {
            CFRelease(error.cast());
        }
        if bytes.is_null() {
            return Err("Cannot serialize native preference".into());
        }
        let owner = Owned(bytes.cast());
        let data =
            std::slice::from_raw_parts(CFDataGetBytePtr(bytes), CFDataGetLength(bytes) as usize);
        let result =
            plist::Value::from_reader(std::io::Cursor::new(data)).map_err(|e| e.to_string());
        drop(owner);
        result.map(Some)
    }
}

#[cfg(not(target_os = "macos"))]
pub fn preference(_domain: &str, _key: &str) -> Result<Option<plist::Value>, String> {
    // Other platforms have no CFPreferences domains. Explicit preference files
    // are handled by the recipe engine.
    Ok(None)
}

pub fn run(program: &OsStr, arguments: &[&OsStr]) -> Result<Output, String> {
    let output = Command::new(program)
        .args(arguments)
        .output()
        .map_err(|e| format!("Cannot execute {}: {e}", program.to_string_lossy()))?;
    if !output.status.success() {
        return Err(format!(
            "{} exited with {}: {}",
            program.to_string_lossy(),
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(output)
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    #[test]
    fn missing_preference_is_absent() {
        assert!(preference("org.autopkg.rust.tests.nonexistent", "missing")
            .unwrap()
            .is_none());
    }
}

pub mod dmg;

pub mod live;
pub mod processor_output;
pub mod serial;
pub mod text_output;
pub use processor_output::emit as processor_output;
