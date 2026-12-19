/* magpie_client/spawner.rs
 *
 * Copyright 2025 Mission Center Developers
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 3 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program.  If not, see <http://www.gnu.org/licenses/>.
 *
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub const SIGUSR1: i32 = 10;
pub const PR_SET_PDEATHSIG: i32 = 1;

extern "C" {
    pub fn prctl(option: i32, ...) -> i32;
    pub fn signal(signum: i32, handler: usize) -> usize;
    pub fn getppid() -> i32;
}

const SIG_ERR: usize = usize::MAX;

static TERMINATE_CHILD: AtomicBool = AtomicBool::new(false);
extern "C" fn on_sigusr1(_: i32) {
    TERMINATE_CHILD.store(true, Ordering::Relaxed);
}

fn main() {
    #[cfg(target_os = "linux")]
    unsafe {
        let initial_ppid = getppid();
        if signal(SIGUSR1, on_sigusr1 as *const extern "C" fn(i32) as usize) == SIG_ERR {
            eprintln!("Warning: failed to install SIGUSR1 handler in spawner");
        }
        if prctl(PR_SET_PDEATHSIG, SIGUSR1) != 0 {
            eprintln!("Warning: failed to set PR_SET_PDEATHSIG in spawner");
        }
        if getppid() != initial_ppid {
            return;
        }
    }

    let mut child = match std::process::Command::new("/usr/bin/flatpak-spawn")
        .arg("--watch-bus")
        .arg("--host")
        .args(std::env::args().skip(1))
        .stdout(std::process::Stdio::inherit())
        .stderr(std::process::Stdio::inherit())
        .spawn()
    {
        Ok(child) => child,
        Err(e) => {
            eprintln!("Error spawning host process via flatpak-spawn: {}", e);
            std::process::exit(1);
        }
    };

    while !TERMINATE_CHILD.load(Ordering::Relaxed) {
        match child.try_wait() {
            Ok(None) => {}
            Ok(Some(status)) => {
                std::process::exit(status.code().unwrap_or(1));
            }
            Err(e) => {
                eprintln!("Error waiting for child process: {}", e);
                std::process::exit(1);
            }
        }

        std::thread::sleep(Duration::from_millis(100));
    }

    let _ = child.kill();
    let _ = child.wait();
}
