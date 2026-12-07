//! Installing, repairing and removing what Office and Windows need to reach TexType, for the current user (no
//! administrator rights): the four add-ins (Word, PowerPoint, WPS Writer, WPS Presentation), each for 64-bit and 32-bit
//! hosts, the bundled MathType fonts, the entry that starts the program at login; and their state for the add-ins
//! page. The installer runs `TexType.exe --register` and `--unregister`, which call these.
//!
//! Every add-in is registered whether or not its host is installed (nothing depends on finding the host or its
//! bitness). WPS reads the same Office add-in keys as Word and PowerPoint and no key of its own (measured on WPS
//! 12.1), so each host has its own class, which does nothing in the other host, and WPS is told to skip the Office
//! classes (its block list) and to load its own (its allow list).
//!
//! Owns: the registry keys and font files of the install. Limits: no add-in behaviour; the program's files are
//! the installer's (the packaging folder's layout: `addins/<Word|PowerPoint>/<x64|x86>/TexType.<Word|PowerPoint>.dll`,
//! which holds the Office and the WPS class, and `resources/fonts` beside the program).

use protocol::product;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::Graphics::Gdi::{AddFontResourceW, RemoveFontResourceW};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW, RegGetValueW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY, KEY_WRITE, REG_DWORD,
    REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RRF_SUBKEY_WOW6432KEY,
    RRF_SUBKEY_WOW6464KEY,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_FONTCHANGE,
};

/// One add-in of one bitness as its host would load it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddinState {
    /// The host: "Word", "PowerPoint", "WpsWriter" or "WpsPresentation".
    pub host: &'static str,
    /// 64 or 32: the host's bitness it is for.
    pub bits: u32,
    /// Its class is registered and points to a file that exists.
    pub registered: bool,
    /// The host loads it at start (the add-in key with LoadBehavior 3).
    pub loads: bool,
    /// The file its class points to.
    pub file: Option<String>,
}

/// One add-in: its host, the library holding it (the Office app's add-in key too), its class.
struct Addin {
    host: &'static str,
    app: &'static str,
    progid: &'static str,
    clsid: &'static str,
    class: &'static str,
    /// WPS's lists for this kind of host: WPS Writer's ("WPS") or WPS Presentation's ("WPP")
    wps_lists: &'static str,
    /// the WPS class (else the Office one)
    wps: bool,
}

impl Addin {
    fn addin_key(&self) -> String {
        format!(
            r"Software\Microsoft\Office\{}\Addins\{}",
            self.app, self.progid
        )
    }

    fn wps_list(&self, list: &str) -> String {
        format!(r"Software\Kingsoft\Office\{}\{list}", self.wps_lists)
    }
}

const ADDINS: [Addin; 4] = [
    Addin {
        host: "Word",
        app: "Word",
        progid: product::WORD_ADDIN_PROGID,
        clsid: product::WORD_ADDIN_CLSID,
        class: "Connect",
        wps_lists: "WPS",
        wps: false,
    },
    Addin {
        host: "WpsWriter",
        app: "Word",
        progid: product::WPS_WRITER_ADDIN_PROGID,
        clsid: product::WPS_WRITER_ADDIN_CLSID,
        class: "WpsConnect",
        wps_lists: "WPS",
        wps: true,
    },
    Addin {
        host: "PowerPoint",
        app: "PowerPoint",
        progid: product::POWERPOINT_ADDIN_PROGID,
        clsid: product::POWERPOINT_ADDIN_CLSID,
        class: "Connect",
        wps_lists: "WPP",
        wps: false,
    },
    Addin {
        host: "WpsPresentation",
        app: "PowerPoint",
        progid: product::WPS_PRESENTATION_ADDIN_PROGID,
        clsid: product::WPS_PRESENTATION_ADDIN_CLSID,
        class: "WpsConnect",
        wps_lists: "WPP",
        wps: true,
    },
];

const BITS: [(u32, &str, u32); 2] = [(64, "x64", KEY_WOW64_64KEY), (32, "x86", KEY_WOW64_32KEY)];
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const FONTS_KEY: &str = r"Software\Microsoft\Windows NT\CurrentVersion\Fonts";
/// The category of .NET classes.
const DOTNET_CATEGORY: &str = r"Implemented Categories\{62C8FE65-4EBB-45E7-B440-6E39B2CDBF29}";

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn check(code: u32, what: &str) -> Result<(), String> {
    if code == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(format!(
            "{what}: {}",
            std::io::Error::from_raw_os_error(code as i32)
        ))
    }
}

/// A key of the current user's registry (in the 64-bit or 32-bit view with `view`), created when missing.
struct Key(HKEY);

impl Key {
    fn create(path: &str, view: u32) -> Result<Key, String> {
        let mut key: HKEY = std::ptr::null_mut();
        // SAFETY: a valid root, a NUL-terminated path and a writable out pointer
        let code = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                wide(path).as_ptr(),
                0,
                std::ptr::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_READ | KEY_WRITE | view,
                std::ptr::null(),
                &mut key,
                std::ptr::null_mut(),
            )
        };
        check(code, path)?;
        Ok(Key(key))
    }

    fn set(&self, name: &str, value: &str) -> Result<(), String> {
        let data = wide(value);
        // SAFETY: an open key, a NUL-terminated name and data of the length given (bytes, with the NUL)
        let code = unsafe {
            RegSetValueExW(
                self.0,
                wide(name).as_ptr(),
                0,
                REG_SZ,
                data.as_ptr().cast(),
                (data.len() * 2) as u32,
            )
        };
        check(code, name)
    }

    fn set_dword(&self, name: &str, value: u32) -> Result<(), String> {
        // SAFETY: an open key, a NUL-terminated name and four bytes of data
        let code = unsafe {
            RegSetValueExW(
                self.0,
                wide(name).as_ptr(),
                0,
                REG_DWORD,
                (&value as *const u32).cast(),
                4,
            )
        };
        check(code, name)
    }

    fn sub(&self, path: &str) -> Result<Key, String> {
        let mut key: HKEY = std::ptr::null_mut();
        // SAFETY: an open key, a NUL-terminated path and a writable out pointer
        let code = unsafe {
            RegCreateKeyExW(
                self.0,
                wide(path).as_ptr(),
                0,
                std::ptr::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_READ | KEY_WRITE,
                std::ptr::null(),
                &mut key,
                std::ptr::null_mut(),
            )
        };
        check(code, path)?;
        Ok(Key(key))
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: a key this value opened, closed once
        unsafe { RegCloseKey(self.0) };
    }
}

/// A string value of the current user's registry, in the view of `view` (None: missing).
fn read(path: &str, name: &str, view: u32) -> Option<String> {
    let view = match view {
        KEY_WOW64_64KEY => RRF_SUBKEY_WOW6464KEY,
        KEY_WOW64_32KEY => RRF_SUBKEY_WOW6432KEY,
        _ => 0,
    };
    let mut size = 0u32;
    let (path, name) = (wide(path), wide(name));
    // SAFETY: NUL-terminated strings; the first call only asks for the size
    let code = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            path.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ | view,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut size,
        )
    };
    if code != ERROR_SUCCESS {
        return None;
    }
    let mut data = vec![0u16; (size as usize).div_ceil(2)];
    // SAFETY: a buffer of `size` bytes
    let code = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            path.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ | view,
            std::ptr::null_mut(),
            data.as_mut_ptr().cast(),
            &mut size,
        )
    };
    (code == ERROR_SUCCESS).then(|| {
        String::from_utf16_lossy(&data[..data.iter().position(|&c| c == 0).unwrap_or(data.len())])
    })
}

fn read_dword(path: &str, name: &str) -> Option<u32> {
    let mut value = 0u32;
    let mut size = 4u32;
    // SAFETY: NUL-terminated strings and a four-byte buffer
    let code = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(path).as_ptr(),
            wide(name).as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut value as *mut u32).cast::<c_void>(),
            &mut size,
        )
    };
    (code == ERROR_SUCCESS).then_some(value)
}

/// Deletes a key and everything under it (missing: nothing to do).
fn delete_tree(path: &str, view: u32) -> Result<(), String> {
    let root = Key::create("Software", view)?;
    let relative = path
        .strip_prefix(r"Software\")
        .expect("keys under Software");
    // SAFETY: an open key and a NUL-terminated path
    let code = unsafe { RegDeleteTreeW(root.0, wide(relative).as_ptr()) };
    if code == windows_sys::Win32::Foundation::ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    check(code, path)
}

fn delete_value(path: &str, name: &str) -> Result<(), String> {
    let key = Key::create(path, 0)?;
    // SAFETY: an open key and a NUL-terminated name
    let code = unsafe { RegDeleteValueW(key.0, wide(name).as_ptr()) };
    if code == windows_sys::Win32::Foundation::ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    check(code, name)
}

/// The version a .NET assembly carries in its file's version resource (its assembly version: the build sets no
/// other).
fn assembly_version(file: &Path) -> Result<String, String> {
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO,
    };
    let path = wide(&file.to_string_lossy());
    // SAFETY: a NUL-terminated path
    let size = unsafe { GetFileVersionInfoSizeW(path.as_ptr(), std::ptr::null_mut()) };
    if size == 0 {
        return Err(format!("{} has no version", file.display()));
    }
    let mut data = vec![0u8; size as usize];
    let mut info: *mut c_void = std::ptr::null_mut();
    let mut length = 0u32;
    // SAFETY: a buffer of the size asked for; the query points into it
    let found = unsafe {
        GetFileVersionInfoW(path.as_ptr(), 0, size, data.as_mut_ptr().cast()) != 0
            && VerQueryValueW(
                data.as_ptr().cast(),
                wide("\\").as_ptr(),
                &mut info,
                &mut length,
            ) != 0
    };
    if !found || length < std::mem::size_of::<VS_FIXEDFILEINFO>() as u32 {
        return Err(format!("{} has no version", file.display()));
    }
    // SAFETY: the root block is a VS_FIXEDFILEINFO inside `data`
    let fixed = unsafe { &*(info as *const VS_FIXEDFILEINFO) };
    Ok(format!(
        "{}.{}.{}.{}",
        fixed.dwFileVersionMS >> 16,
        fixed.dwFileVersionMS & 0xffff,
        fixed.dwFileVersionLS >> 16,
        fixed.dwFileVersionLS & 0xffff
    ))
}

/// The library of `addin` for one bitness in the program's folder `dir`.
fn library(dir: &Path, addin: &Addin, platform: &str) -> PathBuf {
    dir.join("addins")
        .join(addin.app)
        .join(platform)
        .join(format!("TexType.{}.dll", addin.app))
}

/// Registers one add-in's class for one bitness (as hosts/windows/tests/dev-register.ps1 does for development).
fn register_class(addin: &Addin, view: u32, dll: &Path) -> Result<(), String> {
    let version = assembly_version(dll)?;
    let assembly = format!(
        "TexType.{}, Version={version}, Culture=neutral, PublicKeyToken=null",
        addin.app
    );
    let class_name = format!("TexType.{}.{}", addin.app, addin.class);
    // mscoree takes the path as it is after file:///; an escaped URI (%20) fails to load
    let code_base = format!("file:///{}", dll.display());
    let class = Key::create(
        &format!(r"Software\Classes\CLSID\{{{}}}", addin.clsid),
        view,
    )?;
    class.set("", product::NAME)?;
    let server = class.sub("InprocServer32")?;
    server.set("", "mscoree.dll")?;
    server.set("ThreadingModel", "Both")?;
    for key in [&server, &server.sub(&version)?] {
        key.set("Class", &class_name)?;
        key.set("Assembly", &assembly)?;
        key.set("RuntimeVersion", "v4.0.30319")?;
        key.set("CodeBase", &code_base)?;
    }
    class.sub("ProgId")?.set("", addin.progid)?;
    class.sub(DOTNET_CATEGORY)?;
    let named = Key::create(&format!(r"Software\Classes\{}", addin.progid), 0)?;
    named.set("", &class_name)?;
    named.sub("CLSID")?.set("", &format!("{{{}}}", addin.clsid))
}

/// Registers one add-in: its class for each bitness built, its add-in key (loaded at start) and its place in WPS's
/// lists (the WPS class allowed, the Office class blocked).
fn register_addin(dir: &Path, addin: &Addin) -> Result<(), String> {
    for (_, platform, view) in BITS {
        let dll = library(dir, addin, platform);
        if dll.is_file() {
            register_class(addin, view, &dll)?;
        }
    }
    let key = Key::create(&addin.addin_key(), 0)?;
    // the name both hosts show in their COM add-ins list
    let name = if addin.wps {
        format!("{} (WPS)", product::NAME)
    } else {
        product::NAME.to_string()
    };
    key.set("FriendlyName", &name)?;
    key.set("Description", &name)?;
    key.set_dword("LoadBehavior", 3)?;
    key.set_dword("CommandLineSafe", 0)?;
    let (into, out_of) = if addin.wps {
        ("AddinsWL", "AddinsBL")
    } else {
        ("AddinsBL", "AddinsWL")
    };
    Key::create(&addin.wps_list(into), 0)?.set(addin.progid, "")?;
    delete_value(&addin.wps_list(out_of), addin.progid)
}

fn unregister_addin(addin: &Addin) -> Result<(), String> {
    for (_, _, view) in BITS {
        delete_tree(
            &format!(r"Software\Classes\CLSID\{{{}}}", addin.clsid),
            view,
        )?;
    }
    delete_tree(&format!(r"Software\Classes\{}", addin.progid), 0)?;
    delete_tree(&addin.addin_key(), 0)?;
    delete_value(&addin.wps_list("AddinsWL"), addin.progid)?;
    delete_value(&addin.wps_list("AddinsBL"), addin.progid)
}

/// The fonts of `resources/fonts/index.txt` beside the program: (file, family, style).
fn bundled_fonts(fonts: &Path) -> Result<Vec<(PathBuf, String, String)>, String> {
    let index = std::fs::read_to_string(fonts.join("index.txt"))
        .map_err(|e| format!("{}: {e}", fonts.display()))?;
    Ok(index
        .lines()
        .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
        .filter_map(|line| {
            let parts: Vec<&str> = line.split('\t').collect();
            (parts.len() >= 4).then(|| {
                (
                    fonts.join(parts[1]),
                    parts[2].to_string(),
                    parts[3].to_string(),
                )
            })
        })
        .collect())
}

/// The registry name of a font: "Family Style (TrueType)" ("Family (TrueType)" for the regular one).
fn font_name(family: &str, style: &str) -> String {
    match style {
        "Regular" | "Plain" => format!("{family} (TrueType)"),
        style => format!("{family} {style} (TrueType)"),
    }
}

/// The user's own fonts folder (Windows 10 1809 and later install a font for one user there).
fn user_fonts_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").expect("Windows sets LOCALAPPDATA"))
        .join(r"Microsoft\Windows\Fonts")
}

/// Tells the running programs that the fonts changed (Office draws MathType objects with them at once).
fn fonts_changed() {
    // SAFETY: a broadcast without pointers; hung windows are skipped after the timeout
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_FONTCHANGE,
            0,
            0,
            SMTO_ABORTIFHUNG,
            1000,
            std::ptr::null_mut(),
        )
    };
}

fn install_fonts(fonts: &Path) -> Result<(), String> {
    let dir = user_fonts_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let key = Key::create(FONTS_KEY, 0)?;
    for (file, family, style) in bundled_fonts(fonts)? {
        let target = dir.join(file.file_name().expect("a font file"));
        // a font Windows holds open keeps its copy (the same file)
        if !target.exists() {
            std::fs::copy(&file, &target).map_err(|e| format!("{}: {e}", file.display()))?;
        }
        key.set(&font_name(&family, &style), &target.to_string_lossy())?;
        // usable now, not only after the next sign-in (0: it was already added this session)
        // SAFETY: a NUL-terminated path
        unsafe { AddFontResourceW(wide(&target.to_string_lossy()).as_ptr()) };
    }
    fonts_changed();
    Ok(())
}

fn remove_fonts(fonts: &Path) -> Result<(), String> {
    for (file, family, style) in bundled_fonts(fonts)? {
        delete_value(FONTS_KEY, &font_name(&family, &style))?;
        let target = user_fonts_dir().join(file.file_name().expect("a font file"));
        // SAFETY: a NUL-terminated path (a font not added this session is not removed, which is fine)
        unsafe { RemoveFontResourceW(wide(&target.to_string_lossy()).as_ptr()) };
        // a font in use stays until the next sign-in; its registry entry is gone
        let _ = std::fs::remove_file(target);
    }
    fonts_changed();
    Ok(())
}

/// The parts every add-in needs: the fonts and the login entry (`TexType.exe --background`).
fn register_shared(dir: &Path) -> Result<(), String> {
    install_fonts(&dir.join("resources").join("fonts"))?;
    let exe = dir.join(format!("{}.exe", product::NAME));
    Key::create(RUN_KEY, 0)?.set(
        product::NAME,
        &format!("\"{}\" --background", exe.display()),
    )
}

/// Registers everything for the program in `dir` (its folder): the four add-ins, the fonts, the login entry.
pub fn register(dir: &Path) -> Result<(), String> {
    for addin in &ADDINS {
        register_addin(dir, addin)?;
    }
    register_shared(dir)
}

/// Registers one host's add-in again (`host` as in [`AddinState::host`]) with the fonts and the login entry; the other
/// hosts' add-ins are left as they are (one the user turned off in its host stays off).
pub fn repair(dir: &Path, host: &str) -> Result<(), String> {
    let addin = ADDINS
        .iter()
        .find(|a| a.host == host)
        .ok_or_else(|| format!("no add-in for {host}"))?;
    register_addin(dir, addin)?;
    register_shared(dir)
}

/// Removes what `register` wrote, and the downloaded recognition models; the settings file stays.
pub fn unregister(dir: &Path) -> Result<(), String> {
    for addin in &ADDINS {
        unregister_addin(addin)?;
    }
    remove_fonts(&dir.join("resources").join("fonts"))?;
    delete_value(RUN_KEY, product::NAME)?;
    // the models and their downloads, without starting the engine
    let models = crate::recognition::models_parent();
    match std::fs::remove_dir_all(&models) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("{}: {error}", models.display()))
        }
        _ => Ok(()),
    }
}

/// The add-ins' state, each of each bitness.
pub fn state() -> Vec<AddinState> {
    let mut out = Vec::new();
    for addin in &ADDINS {
        let loads = read_dword(&addin.addin_key(), "LoadBehavior") == Some(3);
        for (bits, _, view) in BITS {
            let file = read(
                &format!(r"Software\Classes\CLSID\{{{}}}\InprocServer32", addin.clsid),
                "CodeBase",
                view,
            )
            .map(|code_base| code_base.trim_start_matches("file:///").to_string());
            let registered = file.as_ref().is_some_and(|f| Path::new(f).is_file());
            out.push(AddinState {
                host: addin.host,
                bits,
                registered,
                loads,
                file,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_font_is_registered_under_its_family_and_style() {
        assert_eq!(font_name("Euclid", "Regular"), "Euclid (TrueType)");
        assert_eq!(font_name("Fences", "Plain"), "Fences (TrueType)");
        assert_eq!(
            font_name("Euclid", "Bold Italic"),
            "Euclid Bold Italic (TrueType)"
        );
    }

    #[test]
    fn each_host_has_its_own_class() {
        let hosts: Vec<_> = ADDINS.iter().map(|a| a.host).collect();
        assert_eq!(
            hosts,
            ["Word", "WpsWriter", "PowerPoint", "WpsPresentation"]
        );
        for (n, a) in ADDINS.iter().enumerate() {
            for b in &ADDINS[n + 1..] {
                assert!(a.progid != b.progid && a.clsid != b.clsid);
            }
        }
    }

    #[test]
    fn the_bundled_font_index_lists_every_file() {
        let fonts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../resources/fonts");
        let listed = bundled_fonts(&fonts).expect("the index reads");
        assert_eq!(listed.len(), 18);
        assert!(listed.iter().all(|(file, _, _)| file.is_file()));
    }
}
