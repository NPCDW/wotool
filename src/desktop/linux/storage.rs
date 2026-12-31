use std::{
    env,
    ffi::OsString,
    fs,
    io::{ErrorKind, Write},
    os::unix::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};

// AppImage mounts a temporary, read-only copy of the executable on each launch.
pub fn appimage_path() -> Option<PathBuf> {
    let image = PathBuf::from(env::var_os("APPIMAGE")?);
    let mount = PathBuf::from(env::var_os("APPDIR")?);
    (image.is_absolute() && mount.is_absolute() && env::current_exe().ok()?.starts_with(mount))
        .then_some(image)
}

pub fn executable_path() -> std::io::Result<PathBuf> {
    match appimage_path() {
        Some(image) => Ok(image),
        None => env::current_exe(),
    }
}

fn config_dir() -> Result<PathBuf> {
    if let Some(dir) = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
    {
        return Ok(dir);
    }
    Ok(env::home_dir()
        .context("Missing home directory")?
        .join(".config"))
}

pub fn user_path() -> Result<PathBuf> {
    Ok(config_dir()?.join("wotool/Setting.json"))
}

fn atomic_write(path: &Path, data: &[u8]) -> Result<()> {
    let parent = path.parent().context("Missing parent directory")?;
    fs::create_dir_all(parent)?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(data)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

fn remove(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

pub fn saved_path() -> Result<Option<PathBuf>> {
    let path = user_path()?.with_file_name("config_path");
    match fs::read(path) {
        Ok(bytes) => Ok(Some(PathBuf::from(OsString::from_vec(bytes))).filter(|p| p.is_absolute())),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

pub fn remember_path(path: &Path) -> Result<()> {
    let user = user_path()?;
    let location = user.with_file_name("config_path");
    if path == user {
        remove(&location)
    } else {
        atomic_write(&location, path.as_os_str().as_bytes())
    }
}

pub fn reveal(path: &Path) -> Result<()> {
    super::open(
        path.parent()
            .context("Missing settings directory")?
            .as_os_str(),
    )
}

fn entry_path() -> Result<PathBuf> {
    Ok(config_dir()?.join("autostart/NPCDW.wotool.desktop"))
}

pub fn autostart_enabled() -> Result<bool> {
    match fs::read_to_string(entry_path()?) {
        Ok(text) => Ok(!text.lines().any(|line| {
            matches!(
                line.trim(),
                "Hidden=true" | "X-GNOME-Autostart-enabled=false"
            )
        })),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

fn entry(exe: &Path) -> Result<String> {
    let exe = exe.to_str().context("The executable path must be UTF-8")?;
    ensure!(!exe.contains(['\n', '\r']), "Invalid executable path");
    // Desktop files unescape their string values before parsing Exec's quoted arguments.
    let mut quoted = String::new();
    for ch in exe.chars() {
        match ch {
            '\\' => quoted.push_str(r"\\\\"),
            '%' => quoted.push_str("%%"),
            '"' | '$' | '\x60' => {
                quoted.push_str(r"\\");
                quoted.push(ch);
            }
            _ => quoted.push(ch),
        }
    }
    Ok(format!(
        "[Desktop Entry]\nType=Application\nName=wotool\nExec=\"{quoted}\" --background\nTerminal=false\n"
    ))
}

pub fn set_autostart(enabled: bool) -> Result<()> {
    let file = entry_path()?;
    if enabled {
        atomic_write(&file, entry(&executable_path()?)?.as_bytes())
    } else {
        remove(&file)
    }
}

#[test]
fn autostart_quotes_a_single_executable() {
    let text = entry(Path::new(r#"/apps/100% $HOME/"test"/wotool"#)).unwrap();
    assert!(text.contains(r#"Exec="/apps/100%% \\$HOME/\\"test\\"/wotool" --background"#));
    assert!(entry(Path::new("/apps/\ninvalid")).is_err());
}
