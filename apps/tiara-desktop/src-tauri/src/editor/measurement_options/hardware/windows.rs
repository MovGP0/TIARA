//! Read-only discovery of present USB devices. The `LabXplorer` manual,
//! revision B, p. 21, shows one driver name and prints the other in the
//! accompanying text. Neither name grants access to hardware commands.

use super::Device;
use std::io;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_DevNode_Status, CR_SUCCESS, DIGCF_ALLCLASSES, DIGCF_PRESENT, DN_HAS_PROBLEM, DN_STARTED,
    HDEVINFO, MAX_DEVICE_ID_LEN, SP_DEVINFO_DATA, SPDRP_DEVICEDESC, SPDRP_FRIENDLYNAME,
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW,
    SetupDiGetDeviceInstanceIdW, SetupDiGetDeviceRegistryPropertyW,
};
use windows_sys::Win32::Foundation::{
    ERROR_INSUFFICIENT_BUFFER, ERROR_INVALID_DATA, ERROR_NO_MORE_ITEMS, GetLastError,
    INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::System::Registry::REG_SZ;

const NAMES: [&str; 2] = [
    "TINALab II Multifunction PC Instrument",
    "TINALab II Multifunctional PC instrument",
];

fn supported(name: &str) -> bool {
    NAMES.iter().any(|known| known.eq_ignore_ascii_case(name))
}

fn driver_problem(result: u32, flags: u32, problem: u32) -> Option<String> {
    // Configuration Manager returns CONFIGRET directly. The problem
    // number is meaningful only when DN_HAS_PROBLEM is present.
    if result != CR_SUCCESS {
        Some(format!(
            "Windows could not query USB driver status (CONFIGRET 0x{result:08X})."
        ))
    } else if flags & DN_HAS_PROBLEM != 0 {
        Some(format!(
            "Windows reports a USB driver problem (Device Manager code {problem})."
        ))
    } else if flags & DN_STARTED == 0 {
        Some("The Windows USB driver has not started.".into())
    } else {
        None
    }
}

struct DeviceSet(HDEVINFO);

impl Drop for DeviceSet {
    fn drop(&mut self) {
        // SAFETY: this wrapper uniquely owns the successful SetupAPI handle.
        unsafe { SetupDiDestroyDeviceInfoList(self.0) };
    }
}

impl DeviceSet {
    fn present_usb() -> Result<Self, String> {
        // SAFETY: the USB enumerator is a static, terminated UTF-16 string.
        // ALLCLASSES accepts a null GUID. No window is needed for discovery.
        let handle = unsafe {
            SetupDiGetClassDevsW(
                null(),
                windows_sys::w!("USB"),
                null_mut(),
                DIGCF_ALLCLASSES | DIGCF_PRESENT,
            )
        };
        if handle == INVALID_HANDLE_VALUE as HDEVINFO {
            return Err(format!(
                "Cannot enumerate USB devices: {}",
                io::Error::last_os_error()
            ));
        }
        Ok(Self(handle))
    }

    fn entry(&self, index: u32) -> Result<Option<SP_DEVINFO_DATA>, String> {
        let mut info = SP_DEVINFO_DATA {
            cbSize: u32::try_from(size_of::<SP_DEVINFO_DATA>()).map_err(|e| e.to_string())?,
            ..SP_DEVINFO_DATA::default()
        };
        // SAFETY: info has the required ABI size and the set is live.
        if unsafe { SetupDiEnumDeviceInfo(self.0, index, &raw mut info) } != 0 {
            return Ok(Some(info));
        }
        // SAFETY: read the thread's error immediately after the failed call.
        let error = unsafe { GetLastError() };
        if error == ERROR_NO_MORE_ITEMS {
            Ok(None)
        } else {
            Err(format!(
                "Cannot enumerate USB device {index}: {}",
                io::Error::from_raw_os_error(error.cast_signed())
            ))
        }
    }

    fn name(&self, info: &SP_DEVINFO_DATA) -> Result<Option<String>, String> {
        for property in [SPDRP_DEVICEDESC, SPDRP_FRIENDLYNAME] {
            // Both exact names, including their NUL, fit here. A longer
            // registry value cannot match and must never be matched as a prefix.
            let mut words = [0_u16; 64];
            let capacity = u32::try_from(size_of_val(&words)).map_err(|e| e.to_string())?;
            let mut bytes = 0;
            let mut kind = 0;
            // SAFETY: the record belongs to this set. This API measures
            // the writable UTF-16 buffer and returned length in bytes.
            let ok = unsafe {
                SetupDiGetDeviceRegistryPropertyW(
                    self.0,
                    info,
                    property,
                    &raw mut kind,
                    words.as_mut_ptr().cast(),
                    capacity,
                    &raw mut bytes,
                )
            };
            if ok == 0 {
                // SAFETY: read the thread's error before any other API call.
                let error = unsafe { GetLastError() };
                match error {
                    ERROR_INVALID_DATA => continue, // Missing or invalid optional property.
                    ERROR_INSUFFICIENT_BUFFER if bytes > capacity => continue,
                    _ => {
                        return Err(format!(
                            "Cannot read USB device description: {}",
                            io::Error::from_raw_os_error(error.cast_signed())
                        ));
                    }
                }
            }
            if kind != REG_SZ || bytes > capacity || !bytes.is_multiple_of(2) {
                continue;
            }
            let data = &words[..bytes as usize / 2];
            let text = data.strip_suffix(&[0]).unwrap_or(data);
            if let Ok(name) = String::from_utf16(text)
                && supported(&name)
            {
                return Ok(Some(name));
            }
        }
        Ok(None)
    }

    fn instance_id(&self, info: &SP_DEVINFO_DATA) -> Result<String, String> {
        let mut id = [0_u16; MAX_DEVICE_ID_LEN as usize];
        // SAFETY: this API takes a character count, including space for
        // the terminator. The optional required-size pointer may be null.
        if unsafe {
            SetupDiGetDeviceInstanceIdW(
                self.0,
                info,
                id.as_mut_ptr(),
                MAX_DEVICE_ID_LEN,
                null_mut(),
            )
        } == 0
        {
            return Err(format!(
                "Cannot read USB device instance ID: {}",
                io::Error::last_os_error()
            ));
        }
        let end = id
            .iter()
            .position(|&w| w == 0)
            .filter(|&n| n > 0)
            .ok_or("Windows returned an invalid USB device instance ID.")?;
        String::from_utf16(&id[..end]).map_err(|e| format!("Invalid USB device instance ID: {e}"))
    }
}

pub(super) fn discover() -> Result<Vec<Device>, String> {
    let set = DeviceSet::present_usb()?;
    let mut devices = Vec::new();
    for index in 0..=u32::MAX {
        let Some(info) = set.entry(index)? else { break };
        let Some(name) = set.name(&info)? else {
            continue;
        };
        let id = set.instance_id(&info)?;
        let mut flags = 0;
        let mut problem = 0;
        // SAFETY: DevInst is the local devnode returned by SetupAPI. Both
        // out parameters are writable and the reserved flags argument is zero.
        let result =
            unsafe { CM_Get_DevNode_Status(&raw mut flags, &raw mut problem, info.DevInst, 0) };
        devices.push(Device {
            id,
            name,
            unavailable: driver_problem(result, flags, problem),
        });
    }
    Ok(devices)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
        CM_PROB_DISABLED, CR_NO_SUCH_DEVNODE,
    };

    #[test]
    fn only_complete_documented_usb_driver_names_match() {
        for name in NAMES {
            assert!(supported(name));
            assert!(supported(&name.to_ascii_lowercase()));
            assert!(!supported(&format!("{name} (COM7)")));
            assert!(!supported(&format!("Virtual {name}")));
            assert!(!supported(&format!("{name}\0USB")));
        }
        assert!(supported("TINALab II Multifunctional PC instrument"));
        assert!(supported("TINALab II Multifunction PC Instrument"));
        assert!(!supported("TINALab II"));
        assert!(!supported("LabXplorer"));
    }

    #[test]
    fn only_a_started_problem_free_driver_is_available() {
        assert_eq!(
            driver_problem(CR_SUCCESS, DN_STARTED, CM_PROB_DISABLED),
            None
        );
        assert!(driver_problem(CR_SUCCESS, 0, 0).is_some_and(|s| s.contains("not started")));
        assert!(
            driver_problem(CR_SUCCESS, DN_STARTED | DN_HAS_PROBLEM, CM_PROB_DISABLED)
                .is_some_and(|s| s.contains("code 22"))
        );
        assert!(
            driver_problem(CR_NO_SUCH_DEVNODE, DN_STARTED, 0)
                .is_some_and(|s| s.contains("CONFIGRET"))
        );
    }

    #[test]
    fn present_usb_discovery_is_read_only_and_returns_only_identified_devices() -> Result<(), String>
    {
        let mut ids = std::collections::BTreeSet::new();
        for device in discover()? {
            assert!(supported(&device.name));
            assert!(!device.id.is_empty());
            assert!(ids.insert(device.id.to_ascii_lowercase()));
        }
        Ok(())
    }
}
