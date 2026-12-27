use std::os::windows::process::CommandExt;
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// A scheduled task is the only way to start elevated at sign-in without a UAC prompt.
pub fn set(on: bool) -> Result<(), String> {
    if cfg!(debug_assertions) {
        return Ok(()); // a dev build must not register itself
    }
    if !on {
        return schtasks(&["/Delete", "/F", "/TN", "Wheel"]);
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    // Kept next to the exe, where only administrators can write, because the task runs elevated.
    let file = exe.with_file_name("startup-task.xml");
    let user = format!(
        "{}\\{}",
        std::env::var("USERDOMAIN").unwrap_or_default(),
        std::env::var("USERNAME").unwrap_or_default()
    );
    let xml = task_xml(&exe.to_string_lossy(), &user);
    let utf16: Vec<u8> = format!("\u{feff}{xml}").encode_utf16().flat_map(u16::to_le_bytes).collect();
    std::fs::write(&file, utf16).map_err(|e| format!("Could not set up startup: {e}"))?;
    let result = schtasks(&["/Create", "/F", "/TN", "Wheel", "/XML", &file.to_string_lossy()]);
    let _ = std::fs::remove_file(file);
    result
}

fn schtasks(args: &[&str]) -> Result<(), String> {
    let output = Command::new("schtasks")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if output.status.success() {
        return Ok(());
    }
    Err(format!("Could not change startup: {}", String::from_utf8_lossy(&output.stderr).trim()))
}

fn task_xml(exe: &str, user: &str) -> String {
    let escape = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let (exe, user) = (escape(exe), escape(user));
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers><LogonTrigger><UserId>{user}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
  <Settings>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>4</Priority>
  </Settings>
  <Actions Context="Author"><Exec><Command>{exe}</Command></Exec></Actions>
</Task>"#
    )
}
