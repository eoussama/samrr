//! Finding out what Samrr finds of Steam.

use std::env;

use samrr_locate::{CLIENT_ENV, ROOT_ENV, candidate_roots, find_install};

use super::connect;
use crate::failure::Failure;

/// Print what Samrr finds of Steam step by step, up to the first that fails.
///
/// The number of the account is left out, so that what is printed can go into a report.
pub(crate) fn doctor() -> Result<(), Failure> {
    println!("Samrr        {}", env!("CARGO_PKG_VERSION"));
    println!("System       {} {}", env::consts::OS, env::consts::ARCH);

    for name in [ROOT_ENV, CLIENT_ENV] {
        if let Some(value) = env::var_os(name) {
            println!("{name} is set to {}", value.display());
        }
    }

    println!("Looked in");
    for root in candidate_roots() {
        println!(
            "  {} {}",
            if root.is_dir() { "[x]" } else { "[ ]" },
            root.display()
        );
    }

    let install = find_install().map_err(|error| Failure::new(error.to_string()))?;
    println!("Steam        {}", install.root().display());
    println!("Library      {}", install.client_library().display());

    let mut agent = connect(None)?;
    println!(
        "Connection   {}",
        if agent.account().online {
            "online"
        } else {
            "offline"
        }
    );
    println!("Language     {}", agent.account().language);

    let listing = agent.list_apps()?;
    println!("Apps         {}", listing.apps.len());

    if let Some(warning) = listing.warning {
        println!("Some apps may be missing: {warning}");
    }

    println!("\nEverything Samrr needs is there.");

    Ok(())
}
