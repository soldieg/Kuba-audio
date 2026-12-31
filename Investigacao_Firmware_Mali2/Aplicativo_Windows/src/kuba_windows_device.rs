//! Device identity and cached battery from the Windows Configuration Manager.
use crate::{language::text, localized};
use windows::{
    core::{IInspectable, GUID, PCWSTR},
    Devices::{
        Bluetooth::{BluetoothConnectionStatus, BluetoothDevice},
        Enumeration::DeviceInformation,
    },
    Foundation::TypedEventHandler,
    Win32::{
        Devices::{DeviceAndDriverInstallation::*, Properties::*},
        Foundation::{DEVPROPKEY, FILETIME, SYSTEMTIME},
        System::Time::FileTimeToSystemTime,
    },
};

const NAME: &str = "Kuba Mali 2";

/// Finds the paired Mali 2 by name, so the app works with any unit. A connected unit wins over the others.
fn address() -> windows::core::Result<u64> {
    static FOUND: std::sync::Mutex<Option<u64>> = std::sync::Mutex::new(None);
    let mut found = FOUND.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(address) = *found {
        return Ok(address);
    }
    let paired = BluetoothDevice::GetDeviceSelectorFromPairingState(true)?;
    let mut first = None;
    for item in DeviceInformation::FindAllAsyncAqsFilter(&paired)?.join()? {
        if !item.Name()?.to_string().starts_with(NAME) {
            continue;
        }
        let device = BluetoothDevice::FromIdAsync(&item.Id()?)?.join()?;
        let address = device.BluetoothAddress()?;
        if device.ConnectionStatus()? == BluetoothConnectionStatus::Connected {
            *found = Some(address);
            return Ok(address);
        }
        first.get_or_insert(address);
    }
    first.ok_or_else(|| {
        windows::core::Error::new(
            windows::Win32::Foundation::ERROR_NOT_FOUND.to_hresult(),
            text("Mali 2 não pareado neste computador.", "Mali 2 is not paired with this computer."),
        )
    })
}
const SPP: &str = r"BTHENUM\{00001101-0000-1000-8000-00805F9B34FB}";
const FRIENDLY_NAME: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 14,
};
const BATTERY_KEY: GUID = GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5);

pub fn connected() -> windows::core::Result<bool> {
    Ok(BluetoothDevice::FromBluetoothAddressAsync(address()?)?
        .join()?
        .ConnectionStatus()?
        == BluetoothConnectionStatus::Connected)
}

pub struct ConnectionWatch {
    device: BluetoothDevice,
    token: i64,
}

impl Drop for ConnectionWatch {
    fn drop(&mut self) {
        let _ = self.device.RemoveConnectionStatusChanged(self.token);
    }
}

pub fn watch_connection(
    on_status: impl Fn(bool) + Send + Sync + 'static,
) -> windows::core::Result<ConnectionWatch> {
    let device = BluetoothDevice::FromBluetoothAddressAsync(address()?)?.join()?;
    let on_status = std::sync::Arc::new(on_status);
    let callback = on_status.clone();
    let token = device.ConnectionStatusChanged(&TypedEventHandler::<
        BluetoothDevice,
        IInspectable,
    >::new(move |sender, _| {
        if let Some(sender) = sender.as_ref() {
            if let Ok(status) = sender.ConnectionStatus() {
                callback(status == BluetoothConnectionStatus::Connected);
            }
        }
        Ok(())
    }))?;
    let watch = ConnectionWatch { device, token };
    if let Ok(status) = watch.device.ConnectionStatus() {
        on_status(status == BluetoothConnectionStatus::Connected);
    }
    Ok(watch)
}

fn present_devices() -> Result<Vec<u16>, String> {
    for _ in 0..3 {
        let mut size = 0;
        let result = unsafe {
            CM_Get_Device_ID_List_SizeW(&mut size, PCWSTR::null(), CM_GETIDLIST_FILTER_PRESENT)
        };
        if result != CR_SUCCESS {
            return Err(localized!("Falha ao consultar dispositivos Windows ({result:?}).", "Could not query Windows devices ({result:?})."
            ));
        }
        let mut ids = vec![0; size as usize];
        match unsafe {
            CM_Get_Device_ID_ListW(PCWSTR::null(), &mut ids, CM_GETIDLIST_FILTER_PRESENT)
        } {
            CR_SUCCESS => return Ok(ids),
            CR_BUFFER_SMALL => continue,
            code => return Err(localized!("Falha ao listar dispositivos Windows ({code:?}).", "Could not list Windows devices ({code:?}).")),
        }
    }
    Err(text("A lista de dispositivos mudou durante a consulta.", "The device list changed during the query.").into())
}

fn property(device: u32, key: DEVPROPKEY) -> Option<(DEVPROPTYPE, Vec<u8>)> {
    let mut kind = DEVPROPTYPE::default();
    let mut data = vec![0; 1024];
    let mut size = data.len() as u32;
    let result = unsafe {
        CM_Get_DevNode_PropertyW(
            device,
            &key,
            &mut kind,
            Some(data.as_mut_ptr()),
            &mut size,
            0,
        )
    };
    if result != CR_SUCCESS {
        return None;
    }
    data.truncate(size as usize);
    Some((kind, data))
}

fn matching_devices(prefix: &str) -> Result<Vec<(u32, String)>, String> {
    let address = format!("{:012X}", address().map_err(|error| error.message())?);
    let mut matches = Vec::new();
    for id in present_devices()?
        .split(|value| *value == 0)
        .filter(|id| !id.is_empty())
    {
        let name = String::from_utf16_lossy(id).to_ascii_uppercase();
        if !name.starts_with(prefix) || !name.contains(&address) {
            continue;
        }
        if prefix == SPP && !name.contains(&format!("{address}_")) {
            continue;
        }
        let mut nul = id.to_vec();
        nul.push(0);
        let mut device = 0;
        if unsafe {
            CM_Locate_DevNodeW(&mut device, PCWSTR(nul.as_ptr()), CM_LOCATE_DEVNODE_NORMAL)
        } != CR_SUCCESS
        {
            continue;
        }
        if let Some((DEVPROP_TYPE_STRING, data)) = property(device, FRIENDLY_NAME) {
            let wide = data
                .chunks_exact(2)
                .map(|bytes| u16::from_le_bytes([bytes[0], bytes[1]]))
                .take_while(|value| *value != 0)
                .collect::<Vec<_>>();
            matches.push((device, String::from_utf16_lossy(&wide)));
        }
    }
    Ok(matches)
}

pub fn serial_port() -> Result<String, String> {
    let mut ports = matching_devices(SPP)?
        .into_iter()
        .filter_map(|(_, name)| {
            let (_, suffix) = name.trim_end().rsplit_once("(COM")?;
            let number = suffix.strip_suffix(')')?.parse::<u32>().ok()?;
            Some(format!("COM{number}"))
        })
        .collect::<Vec<_>>();
    ports.sort_unstable();
    ports.dedup();
    match ports.as_slice() {
        [port] => Ok(port.clone()),
        [] => Err(text("Porta COM do Mali 2 ausente. Verifique o pareamento no Windows.", "Mali 2 COM port missing. Check Windows pairing.").into()),
        _ => Err(localized!("O Windows listou várias portas COM do Mali 2: {}.", "Windows listed multiple Mali 2 COM ports: {}.",
            ports.join(", ")
        )),
    }
}

pub struct Battery {
    pub percent: u32,
    pub timestamp_utc: Option<String>,
}

pub fn battery() -> Option<Battery> {
    let mut devices = matching_devices("").ok()?;
    devices.retain(|(_, name)| name == "Kuba Mali 2 Hands-Free AG");
    let [(device, _)] = devices.as_slice() else {
        return None;
    };
    let (kind, data) = property(
        *device,
        DEVPROPKEY {
            fmtid: BATTERY_KEY,
            pid: 2,
        },
    )?;
    let percent = match (kind, data.as_slice()) {
        (DEVPROP_TYPE_BYTE, [value]) => u32::from(*value),
        (DEVPROP_TYPE_UINT32 | DEVPROP_TYPE_INT32, [a, b, c, d]) => {
            u32::from_le_bytes([*a, *b, *c, *d])
        }
        _ => return None,
    };
    if percent > 100 {
        return None;
    }
    let timestamp_utc = property(
        *device,
        DEVPROPKEY {
            fmtid: BATTERY_KEY,
            pid: 7,
        },
    )
    .and_then(|(kind, data)| {
        let (DEVPROP_TYPE_FILETIME, [a, b, c, d, e, f, g, h]) = (kind, data.as_slice()) else {
            return None;
        };
        let time = FILETIME {
            dwLowDateTime: u32::from_le_bytes([*a, *b, *c, *d]),
            dwHighDateTime: u32::from_le_bytes([*e, *f, *g, *h]),
        };
        let mut utc = SYSTEMTIME::default();
        unsafe { FileTimeToSystemTime(&time, &mut utc) }.ok()?;
        Some(format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC",
            utc.wYear, utc.wMonth, utc.wDay, utc.wHour, utc.wMinute, utc.wSecond
        ))
    });
    Some(Battery {
        percent,
        timestamp_utc,
    })
}

/// Requests a disconnect of this paired Classic device only. No removal or radio toggle.
pub fn disconnect() -> windows::core::Result<()> {
    use windows::Win32::{Devices::Bluetooth::*,Foundation::{CloseHandle,HANDLE},System::IO::DeviceIoControl};
    let address=address()?;
    let params=BLUETOOTH_FIND_RADIO_PARAMS{dwSize:std::mem::size_of::<BLUETOOTH_FIND_RADIO_PARAMS>() as u32};
    let mut radio=HANDLE::default();
    unsafe {
        let search=BluetoothFindFirstRadio(&params,&mut radio)?;
        let _=BluetoothFindRadioClose(search);
        let mut returned=0;
        // bthioctl.h, BTH_CTL(3), METHOD_BUFFERED, FILE_ANY_ACCESS
        let result=DeviceIoControl(radio,(0x41<<16)|(3<<2),Some((&address as *const u64).cast()),8,None,0,Some(&mut returned),None);
        let _=CloseHandle(radio);
        result
    }
}
