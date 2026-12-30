#[cfg(test)]
mod libsaeos_tests;
#[cfg(test)]
#[path = "../src/password.rs"]
mod password;
#[path = "../src/heap.rs"]
pub mod user_heap;
#[path = "../src/lines.rs"]
pub mod user_lines;
#[path = "../src/startinfo.rs"]
pub mod user_startinfo;
#[path = "../src/tls_layout.rs"]
pub mod user_tls_layout;
#[path = "../src/net/dns.rs"]
mod dns_wire;
#[path = "../src/net/probe.rs"]
mod ping_probe;
#[cfg(test)]
#[path = "../src/c_types.rs"]
mod user_c_types;
#[cfg(test)]
#[path = "../src/fstab.rs"]
mod user_fstab;
#[cfg(test)]
#[path = "../src/klog_parse.rs"]
mod klog_parse;
#[path = "../src/pattern.rs"]
mod pattern;
#[cfg(test)]
#[path = "../src/sysctl_parse.rs"]
mod sysctl_parse;
#[cfg(test)]
const USER_ERRNO_SRC: &str = include_str!("../src/errno.rs");
