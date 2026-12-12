use rustix::process::{Resource, Rlimit, setrlimit};
use seccompiler::{
    BpfProgram, SeccompAction, SeccompCmpArgLen, SeccompCmpOp, SeccompCondition, SeccompFilter,
    SeccompRule,
};
use std::collections::BTreeMap;

/// The parser can read stdin, write stdout, and manage anonymous memory. The child is
/// single-threaded and installs the allowlist before reading any document bytes.
pub(super) fn install() -> Result<(), Box<dyn std::error::Error>> {
    for (resource, n) in [
        (Resource::As, 256 * 1024 * 1024),
        (Resource::Cpu, 3),
        (Resource::Core, 0),
        (Resource::Fsize, 0),
    ] {
        setrlimit(
            resource,
            Rlimit {
                current: Some(n),
                maximum: Some(n),
            },
        )?;
    }
    let mut rules = BTreeMap::new();
    for call in [
        libc::SYS_brk,
        libc::SYS_munmap,
        libc::SYS_mremap,
        libc::SYS_madvise,
        libc::SYS_futex,
        libc::SYS_clock_gettime,
        libc::SYS_getrandom,
        libc::SYS_getpid,
        libc::SYS_gettid,
        libc::SYS_rt_sigprocmask,
        libc::SYS_rt_sigreturn,
        libc::SYS_exit,
        libc::SYS_exit_group,
    ] {
        rules.insert(call, Vec::new());
    }
    let dword = || SeccompCmpArgLen::Dword;
    for (call, fd) in [(libc::SYS_read, 0), (libc::SYS_write, 1)] {
        rules.insert(
            call,
            vec![SeccompRule::new(vec![SeccompCondition::new(
                0,
                dword(),
                SeccompCmpOp::Eq,
                fd,
            )?])?],
        );
    }
    let no_exec = || {
        SeccompCondition::new(
            2,
            dword(),
            SeccompCmpOp::MaskedEq(libc::PROT_EXEC as u64),
            0,
        )
    };
    rules.insert(
        libc::SYS_mmap,
        vec![SeccompRule::new(vec![
            no_exec()?,
            SeccompCondition::new(
                3,
                dword(),
                SeccompCmpOp::MaskedEq(libc::MAP_ANONYMOUS as u64),
                libc::MAP_ANONYMOUS as u64,
            )?,
            SeccompCondition::new(4, dword(), SeccompCmpOp::Eq, u64::from(u32::MAX))?,
        ])?],
    );
    rules.insert(
        libc::SYS_mprotect,
        vec![SeccompRule::new(vec![no_exec()?])?],
    );
    let arch = std::env::consts::ARCH.try_into()?;
    let filter: BpfProgram = SeccompFilter::new(
        rules,
        SeccompAction::KillProcess,
        SeccompAction::Allow,
        arch,
    )?
    .try_into()?;
    seccompiler::apply_filter(&filter)?;
    Ok(())
}

#[cfg(test)]
mod tests;
