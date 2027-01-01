//! Benchmarks transports and message formats for the voice assistant protocol.

mod check;
mod encode;
mod link;
mod net;
mod profile;
mod record;
mod report;
mod run;
mod satellites;

use anyhow::{bail, ensure, Context, Result};
use clap::{Parser, Subcommand};
use link::Candidate;
use run::{Case, Workload};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Parser)]
#[command(about, version)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Run one case and print a report
    Run {
        #[command(flatten)]
        case: Case,
        /// Write the raw result here
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Run many cases, then print a report
    Matrix {
        #[arg(long, value_delimiter = ',', default_values = ["tcp", "quic-stream", "quic-datagram"])]
        candidates: Vec<Candidate>,
        #[arg(long, value_delimiter = ',', default_values = ["listen", "interrupt"])]
        workloads: Vec<Workload>,
        /// Built-in networks, or file:PATH from `record`
        #[arg(long, value_delimiter = ',', default_values = ["clean", "far", "busy", "burst"])]
        nets: Vec<String>,
        #[arg(long, default_value_t = 60.0)]
        seconds: f64,
        #[arg(long, default_value_t = 3)]
        repeats: u32,
        #[arg(long, default_value_t = 1024)]
        chunk_bytes: u16,
        #[arg(long, default_value_t = 32)]
        chunk_ms: u16,
        /// Cases to run at once. Too many make the results unreliable.
        #[arg(long, default_value_t = 4)]
        jobs: usize,
        /// Directory for the raw results. It must not exist yet.
        #[arg(long)]
        out: PathBuf,
    },
    /// Print a report about a directory of results
    Report { dir: PathBuf },
    /// Compare message formats
    Encode,
    /// Show how much of a Thread frame one audio chunk uses
    Sizes {
        #[arg(long, default_value_t = 60)]
        audio: usize,
    },
    /// Record a real network: the wired computer
    RecordServer {
        #[arg(long, default_value = "0.0.0.0:7700")]
        listen: SocketAddr,
    },
    /// Record a real network: the computer on Wi-Fi
    Record {
        /// Address of the computer running `record-server`, such as 192.168.1.10:7700
        server: SocketAddr,
        #[arg(long, default_value_t = 300)]
        seconds: u64,
        #[arg(long)]
        out: PathBuf,
        /// Describe the situation
        #[arg(long, default_value = "")]
        note: String,
    },
    /// Check the emulated network, without any candidate
    CheckNetwork {
        #[arg(default_value = "far")]
        net: String,
        #[arg(long, default_value_t = 20.0)]
        seconds: f64,
    },
    /// Check the recorder against an emulated network
    CheckRecorder {
        #[arg(default_value = "far")]
        net: String,
        #[arg(long, default_value_t = 30)]
        seconds: u64,
        #[arg(long)]
        out: PathBuf,
    },
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Cmd::Run { case, out } => {
            let r = run::run(&case)?;
            match out {
                Some(p) => std::fs::write(&p, serde_json::to_vec(&r)?).with_context(|| format!("cannot write {}", p.display()))?,
                None => print!("{}", report::render(&[r])),
            }
            // Some tasks wait forever. Ending the process ends them.
            std::process::exit(0)
        }
        Cmd::Matrix { candidates, workloads, nets, seconds, repeats, chunk_bytes, chunk_ms, jobs, out } => {
            let mut cases = vec![];
            for repeat in 0..repeats {
                for net in &nets {
                    profile::Profile::load(net, seconds, repeat)?;
                    for &workload in &workloads {
                        for &candidate in &candidates {
                            cases.push(Case { candidate, workload, net: net.clone(), seconds, chunk_bytes, chunk_ms, repeat });
                        }
                    }
                }
            }
            matrix(cases, jobs.max(1), &out)?;
            print!("{}", report::render(&report::load(&out)?));
        }
        Cmd::Report { dir } => print!("{}", report::render(&report::load(&dir)?)),
        Cmd::Encode => print!("{}", encode::render(&encode::measure()?)),
        Cmd::Sizes { audio } => sizes(audio),
        Cmd::RecordServer { listen } => record::serve(listen, record::Clock::new(0, 0.0), false)?,
        Cmd::Record { server, seconds, out, note } => {
            println!("{}", record::record(server, seconds, &out, &note, record::Clock::new(0, 0.0))?);
            println!("Saved {}. Use it with --net file:{}", out.display(), out.display());
        }
        Cmd::CheckNetwork { net, seconds } => check::network(&net, seconds)?,
        Cmd::CheckRecorder { net, seconds, out } => check::recorder(&net, seconds, &out)?,
    }
    Ok(())
}

fn matrix(cases: Vec<Case>, jobs: usize, out: &Path) -> Result<()> {
    ensure!(!out.exists(), "{} already exists", out.display());
    std::fs::create_dir_all(out)?;
    let exe = std::env::current_exe()?;
    let total = cases.len();
    let rounds = total.div_ceil(jobs) as f64;
    eprintln!("{total} cases, about {:.0} minutes", (rounds * (cases[0].seconds + 5.0) / 60.0).ceil());
    let mut queue = cases.into_iter().enumerate();
    let mut running: Vec<(Child, String, Instant)> = vec![];
    let (mut done, mut failed) = (0, vec![]);
    loop {
        while running.len() < jobs {
            let Some((i, c)) = queue.next() else { break };
            let workload = erased::Name::name(&c.workload);
            let label = format!("{} {} {} #{}", c.candidate.name(), workload, c.net, c.repeat);
            let child = Command::new(&exe)
                .arg("run")
                .args(["--candidate", &c.candidate.name(), "--workload", &workload, "--net", &c.net])
                .args(["--seconds", &c.seconds.to_string(), "--repeat", &c.repeat.to_string()])
                .args(["--chunk-bytes", &c.chunk_bytes.to_string(), "--chunk-ms", &c.chunk_ms.to_string()])
                .arg("--out")
                .arg(out.join(format!("{i:04}.json")))
                .stdin(Stdio::null())
                .spawn()?;
            running.push((child, label, Instant::now() + Duration::from_secs_f64(c.seconds * 1.5 + 90.0)));
        }
        if running.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
        let mut i = 0;
        while i < running.len() {
            let (child, label, limit) = &mut running[i];
            let status = child.try_wait()?;
            if status.is_none() && Instant::now() < *limit {
                i += 1;
                continue;
            }
            if status.is_none() {
                let _ = child.kill();
                let _ = child.wait();
            }
            done += 1;
            if !status.is_some_and(|s| s.success()) {
                failed.push(label.clone());
            }
            eprintln!("{done}/{total} {label}");
            running.swap_remove(i);
        }
    }
    if !failed.is_empty() {
        // A missing run could make a candidate look better than it is.
        bail!("{} of {total} cases failed:\n{}", failed.len(), failed.join("\n"));
    }
    Ok(())
}

mod erased {
    pub trait Name {
        fn name(&self) -> String;
    }
    impl<T: clap::ValueEnum> Name for T {
        fn name(&self) -> String {
            self.to_possible_value().unwrap().get_name().to_string()
        }
    }
}

fn sizes(audio: usize) {
    let total = link::coap_audio_size(audio);
    println!("Audio                                    {audio:>4} bytes");
    println!("CoAP, OSCORE and the chunk number        {:>4} bytes", total - audio);
    println!("Total, before UDP and IP headers         {total:>4} bytes");
    // RFC 4944 section 4: 102 bytes are left after the largest frame header, or 81 with the largest link security.
    for (left, what) in [(102, "without link security"), (81, "with the largest link security")] {
        let room = left - total as i64;
        println!("Room left for UDP and IP headers, {what}: {room} bytes{}", if room < 0 { " (does not fit)" } else { "" });
    }
}
