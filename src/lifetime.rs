use anyhow::{Result, ensure};
use std::{
    os::windows::process::CommandExt,
    process::{Child, Command},
};
use windows_sys::Win32::{
    Foundation::*,
    System::{JobObjects::*, Threading::*},
};
// Windows closes the job handle if the console disappears, stopping both media processes.
pub fn job() -> Result<()> {
    unsafe {
        let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        ensure!(
            !h.is_null()
                && SetInformationJobObject(
                    h,
                    JobObjectExtendedLimitInformation,
                    (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                    size_of_val(&info) as _
                ) != 0
                && AssignProcessToJobObject(h, GetCurrentProcess()) != 0,
            "Cannot create media job: {}",
            std::io::Error::last_os_error()
        );
    }
    Ok(())
}
pub struct Guard(Child);
impl Guard {
    pub fn start() -> Result<Self> {
        let child = Command::new(std::env::current_exe()?)
            .arg("--cleanup-parent")
            .arg(std::process::id().to_string())
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()?;
        Ok(Self(child))
    }
}
impl Drop for Guard {
    fn drop(&mut self) {
        if let Err(e) = crate::display::configure(false) {
            eprintln!("Display cleanup: {e}");
            return;
        }
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
pub fn watch(pid: u32) -> Result<()> {
    unsafe {
        let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !h.is_null() {
            WaitForSingleObject(h, INFINITE);
            CloseHandle(h);
        }
    }
    crate::display::configure(false)?;
    Ok(())
}
