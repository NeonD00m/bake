pub(super) use platform::ProcessTree;

#[cfg(unix)]
mod platform {
    use std::io;
    use tokio::process::{Child, Command};

    pub struct ProcessTree(Option<libc::pid_t>);

    impl ProcessTree {
        pub fn spawn(command: &mut Command) -> io::Result<(Child, Self)> {
            let child = command.process_group(0).spawn()?;
            let pid = child
                .id()
                .and_then(|id| libc::pid_t::try_from(id).ok())
                .filter(|pid| *pid > 1)
                .ok_or_else(|| io::Error::other("invalid child process group"))?;
            Ok((child, Self(Some(pid))))
        }

        pub fn finish(mut self) {
            self.0 = None;
        }
    }

    impl Drop for ProcessTree {
        fn drop(&mut self) {
            if let Some(group) = self.0 {
                // SAFETY: This is a positive PGID created for this command, never the server group.
                if unsafe { libc::kill(-group, libc::SIGKILL) } == -1 {
                    let error = io::Error::last_os_error();
                    if error.raw_os_error() != Some(libc::ESRCH) {
                        tracing::warn!(%error, group, "could not terminate CLI process group");
                    }
                }
            }
        }
    }
}

#[cfg(windows)]
mod platform {
    use std::io;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::ptr::null;
    use tokio::process::{Child, Command};
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
    };
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };
    use windows_sys::Win32::System::Threading::{
        CREATE_SUSPENDED, GetProcessIdOfThread, OpenThread, ResumeThread,
        THREAD_QUERY_LIMITED_INFORMATION, THREAD_SUSPEND_RESUME,
    };

    pub struct ProcessTree(OwnedHandle);

    impl ProcessTree {
        pub fn spawn(command: &mut Command) -> io::Result<(Child, Self)> {
            let job = Self::new()?;
            // Assign the process before it can start git, gh, or another helper.
            let mut child = command.creation_flags(CREATE_SUSPENDED).spawn()?;
            if let Err(error) = job.attach_and_resume(&child) {
                let _ = child.start_kill();
                return Err(error);
            }
            Ok((child, job))
        }

        pub fn finish(self) {
            // Closing the job also cleans up any helper still alive after normal exit.
            drop(self);
        }

        fn new() -> io::Result<Self> {
            // SAFETY: Null arguments request an unnamed job with a non-inheritable handle.
            let handle = unsafe { CreateJobObjectW(null(), null()) };
            if handle.is_null() {
                return Err(io::Error::last_os_error());
            }
            // SAFETY: CreateJobObjectW transferred ownership of a valid handle.
            let job = Self(unsafe { OwnedHandle::from_raw_handle(handle) });
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            // SAFETY: limits is initialized and its type and size match the information class.
            let assigned = unsafe {
                SetInformationJobObject(
                    job.0.as_raw_handle(),
                    JobObjectExtendedLimitInformation,
                    (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                    size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                )
            };
            if assigned == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(job)
        }

        fn attach_and_resume(&self, child: &Child) -> io::Result<()> {
            let pid = child
                .id()
                .ok_or_else(|| io::Error::other("missing child PID"))?;
            let handle = child
                .raw_handle()
                .ok_or_else(|| io::Error::other("missing child process handle"))?;
            // SAFETY: Both handles are valid and remain open throughout this call.
            if unsafe { AssignProcessToJobObject(self.0.as_raw_handle(), handle) } == 0 {
                return Err(io::Error::last_os_error());
            }
            resume_initial_thread(pid)
        }
    }

    fn resume_initial_thread(pid: u32) -> io::Result<()> {
        // The standard spawn API gives us the process handle but not its initial thread.
        // SAFETY: TH32CS_SNAPTHREAD takes a snapshot of all threads and ignores the PID argument.
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
        if snapshot == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: CreateToolhelp32Snapshot transferred ownership of a valid handle.
        let snapshot = unsafe { OwnedHandle::from_raw_handle(snapshot) };
        let mut entry = THREADENTRY32::default();
        let entry_size = size_of::<THREADENTRY32>() as u32;
        let owner_end =
            (std::mem::offset_of!(THREADENTRY32, th32OwnerProcessID) + size_of::<u32>()) as u32;
        entry.dwSize = entry_size;
        // SAFETY: The snapshot is valid and entry provides a writable THREADENTRY32.
        let mut found = unsafe { Thread32First(snapshot.as_raw_handle(), &mut entry) };
        while found != 0 {
            if entry.dwSize >= owner_end && entry.th32OwnerProcessID == pid {
                // SAFETY: OpenThread accepts the thread ID returned by the snapshot.
                let thread = unsafe {
                    OpenThread(
                        THREAD_SUSPEND_RESUME | THREAD_QUERY_LIMITED_INFORMATION,
                        0,
                        entry.th32ThreadID,
                    )
                };
                if thread.is_null() {
                    return Err(io::Error::last_os_error());
                }
                // SAFETY: OpenThread transferred ownership of a valid handle.
                let thread = unsafe { OwnedHandle::from_raw_handle(thread) };
                // SAFETY: The handle is valid. Check ownership before resuming the thread.
                if unsafe { GetProcessIdOfThread(thread.as_raw_handle()) } != pid {
                    return Err(io::Error::other(
                        "initial thread no longer belongs to child",
                    ));
                }
                // SAFETY: This is the initial thread of the child created suspended above.
                if unsafe { ResumeThread(thread.as_raw_handle()) } == u32::MAX {
                    return Err(io::Error::last_os_error());
                }
                return Ok(());
            }
            entry.dwSize = entry_size;
            // SAFETY: The snapshot is valid and entry provides a writable THREADENTRY32.
            found = unsafe { Thread32Next(snapshot.as_raw_handle(), &mut entry) };
        }
        Err(io::Error::other(
            "could not find the suspended child's initial thread",
        ))
    }
}
