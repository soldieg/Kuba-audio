use crate::{language::text, localized};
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
            return Err(text("a saída estéreo do Mali 2 está indisponível ou ambígua", "Mali 2 stereo output unavailable or ambiguous").into());
        };
        let control: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
        let current = control.GetMasterVolumeLevelScalar()?;
        if let Some(delta) = change {
            control.SetMasterVolumeLevelScalar((current + delta).clamp(0.0, 1.0), null())?;
        }
        let observed = control.GetMasterVolumeLevelScalar()?;
        println!("{}", localized!("Volume Windows [{label}]: {:.2}% (mudo={})", "Windows volume [{label}]: {:.2}% (muted={})",
            observed * 100.0,
            control.GetMute()?.as_bool()
        ));
        if let Ok(default) = system.GetDefaultAudioEndpoint(eRender, eMultimedia) {
            println!("{}", localized!("Saída padrão multimídia: {}", "Default media output: {}", name(&default)?));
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
        Playback::Playing => text("tocando", "playing"),
        Playback::Paused => text("pausado", "paused"),
        Playback::Stopped => text("parado", "stopped"),
        Playback::Changing => "mudando de estado",
        Playback::Opened => text("aberto", "open"),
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

/// UI metering uses Windows endpoints only. No samples are captured or retained.
pub fn stereo_level()->Result<(f32,bool,bool)> {
    mali_volume(None)
}

pub enum VolumeEdit { Percent(u8), Step(i8) }

pub fn mali_volume(edit:Option<VolumeEdit>)->Result<(f32,bool,bool)> {
    unsafe {CoInitializeEx(None,COINIT_MULTITHREADED).ok()?;}
    let _com=Com;
    unsafe {
        let system:IMMDeviceEnumerator=CoCreateInstance(&MMDeviceEnumerator,None,CLSCTX_ALL)?;
        let devices=system.EnumAudioEndpoints(eRender,DEVICE_STATE_ACTIVE)?;
        let mut targets=Vec::new();
        for i in 0..devices.GetCount()? {
            let device=devices.Item(i)?;
            let s=name(&device)?.to_lowercase();
            if s.contains("kuba mali 2") && !["hands-free","hands free","ag audio","mãos livres","headset"].iter().any(|word|s.contains(word)){
                targets.push(device);
            }
        }
        let [device]=targets.as_slice() else{return Err("Mali 2 stereo unavailable".into())};
        let volume:IAudioEndpointVolume=device.Activate(CLSCTX_ALL,None)?;
        let default = system.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let is_default = name(&default)? == name(device)?;
        if let Some(action) = edit {
            let value = match action {
                VolumeEdit::Percent(p) => f32::from(p.min(100))/100.,
                VolumeEdit::Step(step) => (volume.GetMasterVolumeLevelScalar()? + f32::from(step)/100.).clamp(0.,1.),
            };
            volume.SetMasterVolumeLevelScalar(value,null())?;
        }
        Ok((volume.GetMasterVolumeLevelScalar()?,volume.GetMute()?.as_bool(),is_default))
    }
}
pub fn mic_level()->Result<(String,f32,Option<f32>)>{input_level(false)}
pub fn input_level(mali:bool)->Result<(String,f32,Option<f32>)>{
    use windows::Win32::Media::Audio::{eCapture,Endpoints::IAudioMeterInformation};
    unsafe {CoInitializeEx(None,COINIT_MULTITHREADED).ok()?;}
    let _com=Com;
    unsafe{
        let system:IMMDeviceEnumerator=CoCreateInstance(&MMDeviceEnumerator,None,CLSCTX_ALL)?;
        let device=if mali{
            let devices=system.EnumAudioEndpoints(eCapture,DEVICE_STATE_ACTIVE)?;
            let mut matches=Vec::new();
            for i in 0..devices.GetCount()?{
                let d=devices.Item(i)?;
                if name(&d)?.to_lowercase().contains("kuba mali 2"){matches.push(d);}
            }
            if matches.len()!=1{return Err("Mali 2 capture unavailable or ambiguous".into())}
            matches.pop().unwrap()
        }else{system.GetDefaultAudioEndpoint(eCapture,eMultimedia)?};
        let meter:IAudioMeterInformation=device.Activate(CLSCTX_ALL,None)?;
        let gain=device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL,None).and_then(|ctrl|ctrl.GetMasterVolumeLevelScalar()).ok();
        Ok((name(&device)?,meter.GetPeakValue()?,gain))
    }
}
pub fn now_playing()->Option<(String,String,bool)>{
    unsafe{CoInitializeEx(None,COINIT_MULTITHREADED).ok().ok()?;}
    let _com=Com;
    let session=MediaManager::RequestAsync().ok()?.join().ok()?.GetCurrentSession().ok()?;
    let props=session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
    let playing=session.GetPlaybackInfo().and_then(|p|p.PlaybackStatus()).ok()==Some(Playback::Playing);
    Some((props.Title().ok()?.to_string(),props.Artist().unwrap_or_default().to_string(),playing))
}

/// Identifier of the first app that is playing media now, such as "Spotify.exe".
pub fn playing_app() -> Option<String> {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().ok()? };
    let _com = Com;
    let sessions = MediaManager::RequestAsync().ok()?.join().ok()?.GetSessions().ok()?;
    sessions
        .into_iter()
        .find(|session| {
            session.GetPlaybackInfo().and_then(|info| info.PlaybackStatus()).ok() == Some(Playback::Playing)
        })
        .and_then(|session| session.SourceAppUserModelId().ok())
        .map(|app| app.to_string())
}
