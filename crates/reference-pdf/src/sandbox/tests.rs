use std::os::unix::process::ExitStatusExt;
use std::process::Command;

const PROBE: &str = "FGBUDGET_TEST_PDF_FILTER";
const TEST: &str = "sandbox::tests::the_child_cannot_open_files_or_network_sockets";

#[test]
fn the_child_cannot_open_files_or_network_sockets() {
    if let Ok(probe) = std::env::var(PROBE) {
        super::install().unwrap();
        match probe.as_str() {
            "file" => {
                let _ = std::fs::File::open("/dev/null");
            }
            "socket" => {
                let _ = std::net::UdpSocket::bind((std::net::Ipv4Addr::LOCALHOST, 0));
            }
            _ => crate::child::exit(2),
        }
        crate::child::exit(1);
    }
    for probe in ["file", "socket"] {
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", TEST])
            .env(PROBE, probe)
            .status()
            .unwrap();
        assert_eq!(status.signal(), Some(libc::SIGSYS), "{probe}: {status}");
    }
}
