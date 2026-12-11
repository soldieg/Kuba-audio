use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    println!("cargo:rerun-if-changed=assets/kuba-k.ico");
    println!("cargo:rerun-if-changed=assets/kuba-audio.rc");
    let compiler = resource_compiler();
    let resource =
        PathBuf::from(env::var_os("OUT_DIR").expect("Cargo OUT_DIR")).join("kuba-audio.res");
    let status = Command::new(compiler)
        .args(["/nologo", "/fo"])
        .arg(&resource)
        .arg("kuba-audio.rc")
        .current_dir("assets")
        .status()
        .expect("Falha ao iniciar o compilador de recursos do Windows");
    assert!(status.success(), "Falha ao compilar o ícone do Kuba Audio");
    println!(
        "cargo:rustc-link-arg-bin=KUBA_Audio_Nativo={}",
        resource.display()
    );
}

fn resource_compiler() -> PathBuf {
    if let Some(path) = env::var_os("PATH").and_then(|paths| {
        env::split_paths(&paths)
            .map(|dir| dir.join("rc.exe"))
            .find(|path| path.is_file())
    }) {
        return path;
    }

    let bin = env::var_os("WindowsSdkDir")
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os("ProgramFiles(x86)")
                .map(|folder| Path::new(&folder).join("Windows Kits").join("10"))
        })
        .expect("Instale o Windows SDK para compilar o ícone")
        .join("bin");
    fs::read_dir(bin)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.path().join("x64").join("rc.exe"))
        .filter(|path| path.is_file())
        .max()
        .expect("rc.exe não encontrado no Windows SDK")
}
