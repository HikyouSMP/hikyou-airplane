#[cfg(windows)]
#[path = "isolation_probe/windows.rs"]
mod windows_probe;

fn main() -> std::process::ExitCode {
    #[cfg(windows)]
    return windows_probe::main();
    #[cfg(not(windows))]
    {
        eprintln!("This isolation probe requires Windows AppContainer.");
        std::process::ExitCode::FAILURE
    }
}
