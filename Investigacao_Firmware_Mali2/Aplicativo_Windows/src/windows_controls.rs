use std::{
    env,
    error::Error,
    io::{self, Write},
    path::PathBuf,
    process::Command,
    ptr::null,
    thread::sleep,
    time::Duration,
};
use windows::{
    Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothDevice},
    Media::Control::{
        GlobalSystemMediaTransportControlsSession as MediaSession,
        GlobalSystemMediaTransportControlsSessionManager as MediaManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Playback,
    },
    Win32::{
        Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
        Media::Audio::{
            eMultimedia, eRender, Endpoints::IAudioEndpointVolume, IMMDevice, IMMDeviceEnumerator,
            MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
        },
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoUninitialize,
            StructuredStorage::{PropVariantClear, PropVariantToString},
            CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ,
        },
    },
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

struct Com;
impl Drop for Com {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

fn name(device: &IMMDevice) -> Result<String> {
    unsafe {
        let store = device.OpenPropertyStore(STGM_READ)?;
        let mut value = store.GetValue(&PKEY_Device_FriendlyName)?;
        let mut buffer = [0u16; 512];
        let result = PropVariantToString(&value, &mut buffer);
        PropVariantClear(&mut value)?;
        result?;
        let len = buffer
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(buffer.len());
        Ok(String::from_utf16(&buffer[..len])?)
    }
}

fn volume(change: Option<f32>) -> Result<()> {
    unsafe {
        let system: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let devices = system.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let mut candidates = Vec::new();
        for i in 0..devices.GetCount()? {
            let device = devices.Item(i)?;
            let label = name(&device)?;
            let normalized = label.to_lowercase();
            if normalized.contains("kuba mali 2") && !normalized.contains("hands-free") {
                candidates.push((device, label));
            }
        }
        let [(device, label)] = candidates.as_slice() else {
            return Err("a saída estéreo do Mali 2 está indisponível ou ambígua".into());
        };
        let control: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
        let current = control.GetMasterVolumeLevelScalar()?;
        if let Some(delta) = change {
            control.SetMasterVolumeLevelScalar((current + delta).clamp(0.0, 1.0), null())?;
        }
        let observed = control.GetMasterVolumeLevelScalar()?;
        println!(
            "Volume Windows [{label}]: {:.2}% (mudo={})",
            observed * 100.0,
            control.GetMute()?.as_bool()
        );
        if let Ok(default) = system.GetDefaultAudioEndpoint(eRender, eMultimedia) {
            println!("Saída padrão multimídia: {}", name(&default)?);
        }
    }
    Ok(())
}

pub fn endpoint_volume(change: Option<f32>) -> Result<()> {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
    let _com = Com;
    volume(change)
}

fn playback_label(state: Playback) -> &'static str {
    match state {
        Playback::Playing => "tocando",
        Playback::Paused => "pausado",
        Playback::Stopped => "parado",
        Playback::Changing => "mudando de estado",
        Playback::Opened => "aberto",
        Playback::Closed => "fechado",
        _ => "desconhecido",
    }
}

fn media_title(session: &MediaSession) -> String {
    session
        .TryGetMediaPropertiesAsync()
        .and_then(|pending| pending.join())
        .and_then(|properties| properties.Title())
        .unwrap_or_default()
        .to_string()
}

fn media(play: Option<bool>, title_filter: Option<&str>) -> Result<()> {
    let manager = MediaManager::RequestAsync()?.join()?;
    let session = if let Some(title_filter) = title_filter {
        let mut matches = Vec::new();
        let filter = title_filter.to_lowercase();
        for session in manager.GetSessions()? {
            if media_title(&session).to_lowercase().contains(&filter) {
                matches.push(session);
            }
        }
        match matches.as_slice() {
            [session] => session.clone(),
            _ => return Err("o título não identificou uma única sessão de mídia".into()),
        }
    } else {
        manager
            .GetCurrentSession()
            .map_err(|_| "nenhum player com sessão de mídia ativa")?
    };
    let player = session.SourceAppUserModelId()?;
    let before = session.GetPlaybackInfo()?.PlaybackStatus()?;
    let title = media_title(&session);
    println!(
        "Player Windows: {player}; faixa={title}; estado={}",
        playback_label(before)
    );
    if let Some(play) = play {
        let request = if play {
            session.TryPlayAsync()?
        } else {
            session.TryPauseAsync()?
        };
        let accepted = request.join()?;
        let mut after = before;
        let expected = if play {
            Playback::Playing
        } else {
            Playback::Paused
        };
        for _ in 0..12 {
            after = session.GetPlaybackInfo()?.PlaybackStatus()?;
            if after == expected || !accepted {
                break;
            }
            sleep(Duration::from_millis(100));
        }
        println!(
            "Mídia: solicitação aceita={accepted}; estado observado={}",
            playback_label(after)
        );
    }
    Ok(())
}

fn status(address: u64) {
    match BluetoothDevice::FromBluetoothAddressAsync(address)
        .and_then(|pending| pending.join())
        .and_then(|device| device.ConnectionStatus())
    {
        Ok(BluetoothConnectionStatus::Connected) => println!("Mali 2: conectado"),
        Ok(BluetoothConnectionStatus::Disconnected) => println!("Mali 2: desconectado"),
        _ => println!("Mali 2: estado de conexão indisponível"),
    }
    if let Some(root) = env::var_os("SystemRoot") {
        match Command::new(
            PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"),
        )
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("mali2_battery.ps1"),
        ])
        .output()
        {
            Ok(output) if output.status.success() => {
                print!("{}", String::from_utf8_lossy(&output.stdout))
            }
            _ => println!("Bateria geral: indisponível no Windows."),
        }
    }
    for result in [volume(None), media(None, None)] {
        if let Err(error) = result {
            println!("{error}");
        }
    }
}

pub fn panel(address: u64) -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
    }
    let _com = Com;
    status(address);
    loop {
        print!("R atualizar | P [título] play | A [título] pause | + volume | - volume | S sair: ");
        io::stdout().flush()?;
        let mut input = String::new();
        if io::stdin().read_line(&mut input)? == 0 {
            return Ok(());
        }
        let input = input.trim();
        let (command, argument) = input.split_once(' ').unwrap_or((input, ""));
        let argument = (!argument.trim().is_empty()).then(|| argument.trim());
        let result = match command.to_ascii_lowercase().as_str() {
            "r" => {
                status(address);
                Ok(())
            }
            "p" => media(Some(true), argument),
            "a" => media(Some(false), argument),
            "+" => volume(Some(0.05)),
            "-" => volume(Some(-0.05)),
            "s" => return Ok(()),
            _ => Err("opção inválida".into()),
        };
        if let Err(error) = result {
            println!("{error}");
        }
    }
}
