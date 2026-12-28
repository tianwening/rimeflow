use std::ffi::CStr;
use std::os::raw::c_char;

static CORE_VERSION: &[u8] = concat!(env!("CARGO_PKG_VERSION"), "\0").as_bytes();

#[no_mangle]
pub extern "C" fn rimeflow_core_abi_version() -> u32 {
    1
}

#[no_mangle]
pub extern "C" fn rimeflow_core_version() -> *const c_char {
    CORE_VERSION.as_ptr().cast::<c_char>()
}

#[no_mangle]
pub extern "C" fn rimeflow_core_echo_version(out: *mut c_char, out_len: usize) -> u32 {
    if out.is_null() || out_len == 0 {
        return 0;
    }

    let bytes = CStr::from_bytes_with_nul(CORE_VERSION)
        .expect("CORE_VERSION always has a trailing NUL")
        .to_bytes_with_nul();
    if bytes.len() > out_len {
        return 0;
    }

    // SAFETY: `out` is non-null and has room for `bytes.len()` bytes.
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr().cast::<c_char>(), out, bytes.len());
    }
    u32::try_from(bytes.len()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CStr;

    #[test]
    fn version_pointer_is_valid() {
        // SAFETY: the returned pointer references a static NUL-terminated byte string.
        let version = unsafe { CStr::from_ptr(rimeflow_core_version()) };
        assert_eq!(
            version.to_str().expect("UTF-8 version"),
            crate::CRATE_VERSION
        );
        assert_eq!(rimeflow_core_abi_version(), 1);
    }

    #[test]
    fn echo_version_writes_into_caller_buffer() {
        let mut buffer = [0_i8; 32];
        let written = rimeflow_core_echo_version(buffer.as_mut_ptr(), buffer.len());
        assert!(written > 0);

        // SAFETY: the function wrote a NUL-terminated string into the buffer.
        let version = unsafe { CStr::from_ptr(buffer.as_ptr()) };
        assert_eq!(
            version.to_str().expect("UTF-8 version"),
            crate::CRATE_VERSION
        );
    }
}
