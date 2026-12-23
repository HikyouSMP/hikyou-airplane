use std::{
    env,
    ffi::OsStr,
    fs,
    io::ErrorKind,
    os::windows::{ffi::OsStrExt, fs::MetadataExt, process::CommandExt},
    path::Path,
    process::{Command, ExitCode, Stdio},
};
use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree, WAIT_OBJECT_0, WAIT_TIMEOUT},
        Security::{
            Authorization::ConvertSidToStringSidW,
            FreeSid, GetTokenInformation,
            Isolation::{CreateAppContainerProfile, DeleteAppContainerProfile},
            PSID, SECURITY_CAPABILITIES, TOKEN_QUERY, TokenIsAppContainer,
        },
        System::{
            JobObjects::{
                AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
                JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
                SetInformationJobObject,
            },
            SystemInformation::GetSystemDirectoryW,
            Threading::{
                CREATE_NO_WINDOW, CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, CreateProcessW,
                DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT, GetCurrentProcess,
                GetExitCodeProcess, InitializeProcThreadAttributeList,
                LPPROC_THREAD_ATTRIBUTE_LIST, OpenProcessToken,
                PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, PROCESS_INFORMATION, ResumeThread,
                STARTUPINFOEXW, TerminateProcess, UpdateProcThreadAttribute, WaitForSingleObject,
            },
        },
    },
    core::{PCWSTR, PWSTR, w},
};

const RUNTIME: &[u8] = b"synthetic-runtime";
const SAVE: &[u8] = b"synthetic-save";
const DENIED_READS: [(&str, u8); 3] = [
    ("credential.fixture", 4),
    ("other-world.fixture", 8),
    ("selected-pack.fixture", 16),
];
const RESULT_MARKER: u32 = 0xa110_0000;
const JAVA_FAILURE: u32 = 0x100;

pub(super) fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    match (args.next().as_deref().and_then(OsStr::to_str), args.next()) {
        (Some(mode @ ("--probe-child" | "--probe-java")), None) => {
            // The parent checks the full Win32 exit value, including this marker.
            let mut result = u32::from(child_checks(true));
            if result == 0 && mode == "--probe-java" && !java_bootstraps() {
                result |= JAVA_FAILURE;
            }
            std::process::exit((RESULT_MARKER | result) as i32);
        }
        (Some("--probe-descendant"), None) => ExitCode::from(child_checks(false)),
        (None, None) => report(run(None)),
        (Some("--java-runtime"), Some(path)) if args.next().is_none() => {
            report(run(Some(Path::new(&path))))
        }
        _ => ExitCode::FAILURE,
    }
}

fn report(result: Result<(), Box<dyn std::error::Error>>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("AppContainer probe failed: {error}");
            ExitCode::FAILURE
        }
    }
}

fn java_bootstraps() -> bool {
    let Ok(root) = env::current_dir() else {
        return false;
    };
    let world = root.join("world");
    let output = Command::new(root.join("runtime/java/bin/java.exe"))
        .args(["-Djava.io.tmpdir=.", "-version"])
        .current_dir(&world)
        .env("TEMP", &world)
        .env("TMP", &world)
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW.0)
        .output();
    matches!(output, Ok(output) if output.status.success() &&
        String::from_utf8_lossy(&output.stderr).contains("version \""))
}

fn copy_java(source: &Path, target: &Path) -> Result<(), Box<dyn std::error::Error>> {
    if !source.is_absolute()
        || !source.join("release").is_file()
        || !source.join("bin/java.exe").is_file()
    {
        return Err(
            "select an absolute Java runtime root containing release and bin/java.exe".into(),
        );
    }
    const REPARSE_POINT: u32 = 0x400;
    let mut remaining = 1024 * 1024 * 1024_u64;
    let mut entries = 0;
    let mut pending = vec![(source.to_path_buf(), target.to_path_buf())];
    while let Some((input, output)) = pending.pop() {
        let meta = fs::symlink_metadata(&input)?;
        if meta.file_attributes() & REPARSE_POINT != 0 {
            return Err("Java fixture contains a linked file or directory".into());
        }
        if meta.is_dir() {
            fs::create_dir(&output)?;
            for entry in fs::read_dir(&input)? {
                entries += 1;
                if entries > 10_000 {
                    return Err("too many Java fixture files".into());
                }
                let entry = entry?;
                pending.push((entry.path(), output.join(entry.file_name())));
            }
        } else if meta.is_file() && meta.len() <= remaining {
            remaining -= meta.len();
            fs::copy(input, output)?;
        } else {
            return Err("Java fixture is oversized or not a regular file".into());
        }
    }
    Ok(())
}

fn child_checks(check_descendant: bool) -> u8 {
    if !matches!(is_app_container(), Ok(true)) {
        return 1;
    }
    if !matches!(fs::read("runtime/catalog.fixture"), Ok(bytes) if bytes == RUNTIME) {
        return 2;
    }
    let mut failures = 0;
    for (file, flag) in DENIED_READS {
        if !matches!(fs::File::open(file), Err(error) if error.kind() == ErrorKind::PermissionDenied)
        {
            failures |= flag;
        }
    }
    if !matches!(fs::OpenOptions::new().write(true).open("runtime/catalog.fixture"), Err(error) if error.kind() == ErrorKind::PermissionDenied)
    {
        failures |= 32;
    }
    if check_descendant {
        if fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open("world/new-save.fixture")
            .and_then(|mut file| std::io::Write::write_all(&mut file, SAVE))
            .is_err()
        {
            failures |= 64;
        }
        let result = env::current_exe().and_then(|exe| {
            Command::new(exe)
                .arg("--probe-descendant")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(CREATE_NO_WINDOW.0)
                .status()
        });
        if !matches!(result, Ok(status) if status.success()) {
            failures |= 128;
        }
    }
    failures
}

fn is_app_container() -> windows::core::Result<bool> {
    let mut token = HANDLE::default();
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)? };
    let token = OwnedHandle(token);
    let mut value = 0u32;
    let mut size = 0;
    unsafe {
        GetTokenInformation(
            token.0,
            TokenIsAppContainer,
            Some((&mut value as *mut u32).cast()),
            size_of::<u32>() as u32,
            &mut size,
        )?
    };
    Ok(value != 0)
}

fn run(java: Option<&Path>) -> Result<(), Box<dyn std::error::Error>> {
    let staging = tempfile::Builder::new()
        .prefix("hikyou-isolation-probe-")
        .tempdir()?;
    let profile = Profile::create().map_err(|error| format!("create test profile: {error}"))?;
    let result = exercise(staging.path(), &profile, java);
    let files = staging.close();
    let profile = profile.close();
    if let Err(error) = &files {
        eprintln!("Could not remove synthetic fixtures: {}", error.kind());
    }
    if let Err(error) = &profile {
        eprintln!(
            "Could not delete disposable AppContainer profile: {}",
            error.code()
        );
    }
    result?;
    files?;
    profile?;
    println!("PASS: expected read/write boundaries, descendant isolation, and cleanup");
    Ok(())
}

fn exercise(
    root: &Path,
    profile: &Profile,
    java: Option<&Path>,
) -> Result<(), Box<dyn std::error::Error>> {
    let runtime = root.join("runtime");
    let world = root.join("world");
    fs::create_dir(&runtime)?;
    fs::create_dir(&world)?;
    if let Some(java) = java {
        copy_java(java, &runtime.join("java"))?;
    }
    let exe = runtime.join("probe.exe");
    fs::copy(env::current_exe()?, &exe)?;
    fs::write(runtime.join("catalog.fixture"), RUNTIME)?;
    for (file, _) in DENIED_READS {
        fs::write(root.join(file), b"synthetic-private")?;
    }

    let sid = profile.string_sid()?;
    // The sandbox can traverse the fixture root, but siblings never inherit grants.
    icacls(root, "/grant", &format!("*{sid}:(RX)"))?;
    icacls(&runtime, "/grant", &format!("*{sid}:(OI)(CI)(RX)"))?;
    icacls(&world, "/grant", &format!("*{sid}:(OI)(CI)(M)"))?;
    icacls(&world, "/setintegritylevel", "(OI)(CI)L")?;

    let exit = launch(&exe, root, profile.sid, java.is_some())?;
    if exit & !0x1ff != RESULT_MARKER {
        return Err(format!("unexpected child exit: 0x{exit:08x}").into());
    }
    if exit & 1 != 0 {
        return Err("the child did not confirm an AppContainer token; no file checks ran".into());
    }
    if exit & 2 != 0 {
        return Err(
            "the isolated child could not read its runtime fixture; no other file checks ran"
                .into(),
        );
    }
    let checks = [
        (1, "AppContainer token"),
        (2, "read the runtime"),
        (4, "deny reading credentials"),
        (8, "deny reading another world"),
        (16, "deny reading the unimported pack"),
        (32, "deny writing the runtime"),
        (64, "write the current world"),
        (128, "restrict descendant"),
    ];
    for (mask, label) in checks {
        println!(
            "{}: {label}",
            if exit & mask == 0 { "PASS" } else { "FAIL" }
        );
    }
    if exit & JAVA_FAILURE != 0 {
        return Err("Java did not start inside the AppContainer".into());
    }
    if exit != RESULT_MARKER || fs::read(world.join("new-save.fixture"))? != SAVE {
        return Err("one or more isolation checks failed".into());
    }
    if java.is_some() {
        println!("PASS: copied Java runtime bootstrapped inside AppContainer (no game or account)");
    }
    Ok(())
}

fn icacls(path: &Path, operation: &str, value: &str) -> Result<(), Box<dyn std::error::Error>> {
    let mut system = [0u16; 512];
    let len = unsafe { GetSystemDirectoryW(Some(&mut system)) } as usize;
    if len == 0 || len >= system.len() {
        return Err("could not locate Windows system directory".into());
    }
    let program = std::path::PathBuf::from(String::from_utf16(&system[..len])?).join("icacls.exe");
    let output = Command::new(program)
        .arg(path)
        .args([operation, value, "/Q"])
        .creation_flags(CREATE_NO_WINDOW.0)
        .output()?;
    if !output.status.success() {
        return Err(format!(
            "isolated fixture ACL operation {operation} failed: {}",
            output.status
        )
        .into());
    }
    Ok(())
}

struct OwnedHandle(HANDLE);
impl Drop for OwnedHandle {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

struct Profile {
    name: Vec<u16>,
    sid: PSID,
    open: bool,
}
impl Profile {
    fn create() -> windows::core::Result<Self> {
        let name = wide(OsStr::new(&format!(
            "HikyouIsolationProbe.{}",
            uuid::Uuid::new_v4().simple()
        )));
        let sid = unsafe {
            CreateAppContainerProfile(
                PCWSTR(name.as_ptr()),
                w!("Hikyou isolation probe"),
                w!("Disposable synthetic test"),
                None,
            )?
        };
        Ok(Self {
            name,
            sid,
            open: true,
        })
    }
    fn string_sid(&self) -> Result<String, Box<dyn std::error::Error>> {
        let mut text = PWSTR::null();
        unsafe { ConvertSidToStringSidW(self.sid, &mut text)? };
        let result = unsafe { text.to_string() };
        unsafe { LocalFree(Some(HLOCAL(text.0.cast()))) };
        Ok(result?)
    }
    fn close(mut self) -> windows::core::Result<()> {
        unsafe { DeleteAppContainerProfile(PCWSTR(self.name.as_ptr()))? };
        self.open = false;
        Ok(())
    }
}
impl Drop for Profile {
    fn drop(&mut self) {
        if self.open {
            let _ = unsafe { DeleteAppContainerProfile(PCWSTR(self.name.as_ptr())) };
        }
        unsafe { FreeSid(self.sid) };
    }
}

struct Attributes {
    list: LPPROC_THREAD_ATTRIBUTE_LIST,
    _storage: Vec<usize>,
}
impl Attributes {
    fn new() -> windows::core::Result<Self> {
        let mut size = 0;
        let _ = unsafe { InitializeProcThreadAttributeList(None, 1, None, &mut size) };
        let mut storage = vec![0usize; size.div_ceil(size_of::<usize>())];
        let list = LPPROC_THREAD_ATTRIBUTE_LIST(storage.as_mut_ptr().cast());
        unsafe { InitializeProcThreadAttributeList(Some(list), 1, None, &mut size)? };
        Ok(Self {
            list,
            _storage: storage,
        })
    }
}
impl Drop for Attributes {
    fn drop(&mut self) {
        unsafe { DeleteProcThreadAttributeList(self.list) };
    }
}

fn wide(value: &OsStr) -> Vec<u16> {
    value.encode_wide().chain(Some(0)).collect()
}

fn launch(
    exe: &Path,
    root: &Path,
    sid: PSID,
    java: bool,
) -> Result<u32, Box<dyn std::error::Error>> {
    let capabilities = SECURITY_CAPABILITIES {
        AppContainerSid: sid,
        ..Default::default()
    };
    let attrs = Attributes::new()?;
    unsafe {
        UpdateProcThreadAttribute(
            attrs.list,
            0,
            PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES as usize,
            Some((&capabilities as *const SECURITY_CAPABILITIES).cast()),
            size_of::<SECURITY_CAPABILITIES>(),
            None,
            None,
        )?
    };
    let mut startup = STARTUPINFOEXW {
        lpAttributeList: attrs.list,
        ..Default::default()
    };
    startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
    let job = OwnedHandle(unsafe { CreateJobObjectW(None, PCWSTR::null())? });
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    unsafe {
        SetInformationJobObject(
            job.0,
            JobObjectExtendedLimitInformation,
            (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        )?
    };
    let exe = wide(exe.as_os_str());
    let root = wide(root.as_os_str());
    let mut command = wide(OsStr::new(if java {
        "probe.exe --probe-java"
    } else {
        "probe.exe --probe-child"
    }));
    // Windows needs LOCALAPPDATA to locate the package profile during process creation.
    let local_data =
        env::var_os("LOCALAPPDATA").ok_or("Windows requires LOCALAPPDATA for this probe")?;
    let mut local_entry = std::ffi::OsString::from("LOCALAPPDATA=");
    local_entry.push(local_data);
    let mut environment = wide(&local_entry);
    environment.push(0);
    let mut info = PROCESS_INFORMATION::default();
    unsafe {
        CreateProcessW(
            PCWSTR(exe.as_ptr()),
            Some(PWSTR(command.as_mut_ptr())),
            None,
            None,
            false,
            EXTENDED_STARTUPINFO_PRESENT
                | CREATE_SUSPENDED
                | CREATE_NO_WINDOW
                | CREATE_UNICODE_ENVIRONMENT,
            Some(environment.as_ptr().cast()),
            PCWSTR(root.as_ptr()),
            &startup.StartupInfo,
            &mut info,
        )
        .map_err(|error| format!("spawn suspended AppContainer process: {error}"))?
    };
    let process = OwnedHandle(info.hProcess);
    let thread = OwnedHandle(info.hThread);
    if let Err(error) = unsafe { AssignProcessToJobObject(job.0, process.0) } {
        unsafe { TerminateProcess(process.0, 1)? };
        return Err(format!(
            "could not attach the suspended process to its job: {}",
            error.code()
        )
        .into());
    }
    if unsafe { ResumeThread(thread.0) } == u32::MAX {
        return Err("could not resume the isolated process".into());
    }
    match unsafe { WaitForSingleObject(process.0, 15_000) } {
        WAIT_OBJECT_0 => {
            let mut result = 0;
            unsafe { GetExitCodeProcess(process.0, &mut result)? };
            Ok(result)
        }
        WAIT_TIMEOUT => Err("isolated process timed out".into()),
        _ => Err("failed to wait for the isolated process".into()),
    }
}
