//! Called by an agent's permission hook. Reads the request on stdin, asks the Lemnos app, and
//! prints the decision. Always exits 0; prints nothing when there is no decision, so the agent
//! shows its normal prompt.

use std::io::Read;

fn main() {
    let mut stdin = String::new();
    let limited = std::io::stdin()
        .take(lemnos_lib::hook_protocol::MAX_BODY as u64)
        .read_to_string(&mut stdin);
    if limited.is_err() {
        return;
    }
    let Some(runtime) = lemnos_lib::hook_protocol::runtime_file() else {
        return;
    };
    if let Some(out) = lemnos_lib::hook_protocol::run_hook(&stdin, &runtime) {
        println!("{out}");
    }
}
