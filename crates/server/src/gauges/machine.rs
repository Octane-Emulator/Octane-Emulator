//! What the hotel takes of the machine it is on.

use std::fmt;

use sysinfo::{MemoryRefreshKind, Pid, ProcessRefreshKind, ProcessesToUpdate, System};

/// What it takes, as far as the machine tells.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Taken {
    /// How much memory the hotel uses, in bytes.
    pub(super) memory: u64,
    /// How much the machine has.
    pub(super) memory_there_is: u64,
    /// How busy it keeps the machine, in hundredths of what that can do.
    pub(super) load: f64,
    /// How many threads it has. Only Linux tells.
    pub(super) threads: usize,
}

/// How much memory the hotel uses and how much the machine has, in bytes. Neither where the machine does not tell.
pub(crate) fn memory() -> (u64, u64) {
    let Ok(hotel) = sysinfo::get_current_pid() else {
        return (0, 0);
    };
    let mut system = System::new();
    system.refresh_memory_specifics(MemoryRefreshKind::nothing().with_ram());
    let what = ProcessRefreshKind::nothing().with_memory();
    system.refresh_processes_specifics(ProcessesToUpdate::Some(&[hotel]), false, what);
    let used = system.process(hotel).map_or(0, sysinfo::Process::memory);
    (used, system.total_memory())
}

/// Looks at the machine.
pub(super) struct Machine {
    system: System,
    hotel: Option<Pid>,
    cores: f64,
}

impl fmt::Debug for Machine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Machine")
    }
}

impl Machine {
    pub(super) fn new() -> Self {
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        let mut machine = Self {
            system: System::new(),
            hotel: sysinfo::get_current_pid().ok(),
            cores: f64::from(u32::try_from(cores).unwrap_or(1)),
        };
        // How busy it is can only be told from one look to the next.
        machine.look();
        machine
    }

    /// What the hotel takes now, and how busy it has been since it was last looked.
    pub(super) fn look(&mut self) -> Taken {
        let Some(hotel) = self.hotel else {
            return Taken::default();
        };
        let memory = MemoryRefreshKind::nothing().with_ram();
        self.system.refresh_memory_specifics(memory);
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[hotel]),
            false,
            ProcessRefreshKind::nothing()
                .with_memory()
                .with_cpu()
                .with_tasks(),
        );
        let Some(process) = self.system.process(hotel) else {
            return Taken::default();
        };
        Taken {
            memory: process.memory(),
            memory_there_is: self.system.total_memory(),
            load: (f64::from(process.cpu_usage()) / self.cores).clamp(0.0, 100.0),
            threads: process.tasks().map_or(0, std::collections::HashSet::len),
        }
    }
}
