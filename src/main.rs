mod audio;
mod display;
mod lifetime;
use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpStream},
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
    thread,
    time::{Duration, Instant},
};

fn api(path: &str) -> Result<Value> {
    let mut s = TcpStream::connect_timeout(&"127.0.0.1:9997".parse()?, Duration::from_millis(400))?;
    s.set_read_timeout(Some(Duration::from_secs(1)))?;
    write!(
        s,
        "GET /v3/{path} HTTP/1.0\r\nHost: localhost\r\nConnection: close\r\n\r\n"
    )?;
    let mut msg = String::new();
    s.read_to_string(&mut msg)?;
    let (_, data) = msg.split_once("\r\n\r\n").context("Missing API response")?;
    Ok(serde_json::from_str(data)?)
}
fn locate() -> Result<PathBuf> {
    let exe = std::env::current_exe()?;
    exe.ancestors()
        .find(|p| p.join("mediamtx.yml").is_file())
        .map(|p| p.to_owned())
        .context("Missing mediamtx.yml")
}
fn main() -> Result<()> {
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::SetProcessDPIAware();
    }
    let mut args = std::env::args().skip(1);
    let option = args.next();
    let live = option.as_deref() == Some("--local-test");
    let test = match option.as_deref() {
        Some("--cleanup-parent") => {
            return lifetime::watch(args.next().context("Missing parent")?.parse()?);
        }
        Some("--self-test") | Some("--local-test") => true,
        None => false,
        _ => bail!("Usage: lan-broadcast [--self-test | --local-test]"),
    };
    let root = locate()?;
    let mut media = Command::new(root.join("tools/mtx/mediamtx.exe"));
    media.arg(root.join("mediamtx.yml"));
    let mut ff = Command::new(root.join("tools/ffmpeg.exe"));
    ensure!(
        ff.arg("-version").stdout(Stdio::null()).status()?.success(),
        "FFmpeg missing"
    );
    let mut ff = Command::new(root.join("tools/ffmpeg.exe"));
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    ctrlc::set_handler(move || flag.store(true, Relaxed))?;
    // Keep the lock until the display guard has detached the monitor.
    let _instance = std::net::TcpListener::bind("127.0.0.1:39861")
        .context("LAN Broadcast is already running or its lock port is busy")?;
    if !test || live {
        display::check()?;
    }
    let audio = audio::Audio::open(test && !live)?;
    let _guard = if test && !live {
        None
    } else {
        if !test {
            println!("Anyone on the LAN can watch this display and hear ALL system output.");
        }

        Some(lifetime::Guard::start()?)
    };
    lifetime::job()?;
    if test {
        media
            .env("MTX_WEBRTCADDRESS", "127.0.0.1:8080")
            .env("MTX_WEBRTCLOCALUDPADDRESS", "127.0.0.1:8189")
            .env("MTX_WEBRTCADDITIONALHOSTS", "127.0.0.1");
    }
    let source = if test && !live {
        "testsrc2=size=1920x1080:rate=60,realtime[v]".to_string()
    } else {
        let h = display::configure(true)?;
        let (a, i) = display::output(h)?;
        ff.args([
            "-init_hw_device",
            &format!("d3d11va=gpu:{a}"),
            "-filter_hw_device",
            "gpu",
        ]);
        format!("ddagrab=output_idx={i}:framerate=60:draw_mouse=1:dup_frames=1[v]")
    };
    let mut server = media.spawn().context("Start MediaMTX")?;
    for _ in 0..50 {
        ensure!(server.try_wait()?.is_none(), "MediaMTX stopped");
        if api("paths/list").is_ok() {
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    ensure!(
        server.try_wait()?.is_none() && api("paths/list").is_ok(),
        "MediaMTX API unavailable"
    );
    ff.args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-nostats",
        "-stats_period",
        "0.1",
        "-progress",
        "pipe:1",
        "-nostdin",
        "-probesize",
        "32",
        "-analyzeduration",
        "0",
        "-f",
        "f32le",
        "-ar",
        &audio.rate.to_string(),
        "-ac",
        &audio.channels.to_string(),
        "-i",
        "pipe:0",
        "-filter_complex",
        &source,
        "-map",
        "[v]",
        "-map",
        "0:a",
        "-c:v",
        "h264_nvenc",
        "-preset",
        "p2",
        "-tune",
        "ull",
        "-profile:v",
        "baseline",
        "-rc",
        "cbr",
        "-b:v",
        "12M",
        "-bufsize",
        "1M",
        "-g",
        "60",
        "-bf",
        "0",
        "-r",
        "60",
        "-fps_mode",
        "cfr",
        "-c:a",
        "libopus",
        "-b:a",
        "128k",
        "-ac",
        "2",
        "-ar",
        "48000",
        "-f",
        "rtsp",
        "-rtsp_transport",
        "tcp",
        "rtsp://127.0.0.1:8554/screen",
    ]);
    let mut encoder = ff.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
    let _stream = audio.feed(encoder.stdin.take().unwrap())?;
    let frames = Arc::new(AtomicU64::new(0));
    let count = frames.clone();
    let progress = encoder.stdout.take().unwrap();
    thread::spawn(move || {
        for line in BufReader::new(progress).lines().map_while(Result::ok) {
            if let Some(n) = line
                .strip_prefix("frame=")
                .and_then(|x| x.trim().parse().ok())
            {
                count.store(n, Relaxed)
            }
        }
    });
    let ips = if test {
        vec![Ipv4Addr::LOCALHOST]
    } else {
        let out = Command::new("ipconfig.exe").output()?;
        lan_addresses(&String::from_utf8_lossy(&out.stdout))
    };
    ensure!(!ips.is_empty(), "No private IPv4 LAN address found");
    for ip in ips {
        println!("http://{ip}:8080/screen/   |   1080p60 NVENC + Opus   |   Ctrl+C to stop");
    }
    let start = Instant::now();
    let mut last = start;
    let mut prev = 0;
    let mut sent = 0;
    while !stop.load(Relaxed) {
        thread::sleep(Duration::from_millis(100));
        ensure!(server.try_wait()?.is_none(), "MediaMTX stopped");
        ensure!(encoder.try_wait()?.is_none(), "FFmpeg stopped");
        if last.elapsed().as_secs() < 1 {
            continue;
        }
        let path = api("paths/get/screen")?;
        let now = frames.load(Relaxed);
        let elapsed = last.elapsed().as_secs_f64();
        let bytes = path["bytesSent"]
            .as_u64()
            .or_else(|| path["outboundBytes"].as_u64())
            .unwrap_or(0);
        println!(
            "{} viewers | {:.1} fps | {:.2} Mbps",
            path["readers"].as_array().map_or(0, Vec::len),
            (now - prev) as f64 / elapsed,
            bytes.saturating_sub(sent) as f64 * 8e-6 / elapsed
        );
        last = Instant::now();
        prev = now;
        sent = bytes;
        if test && start.elapsed().as_secs() >= 6 {
            println!("Published tracks: {}", path["tracks2"]);
            let tracks = path["tracks"].to_string().to_lowercase();
            ensure!(
                now >= 180 && tracks.contains("h264") && tracks.contains("opus"),
                "Local publish failed"
            );
            println!("Local publish passed");
            break;
        }
    }
    let _ = encoder.kill();
    let _ = encoder.wait();
    let _ = server.kill();
    let _ = server.wait();
    Ok(())
}
fn lan_addresses(output: &str) -> Vec<Ipv4Addr> {
    output
        .lines()
        .filter(|line| line.contains("IPv4"))
        .filter_map(|line| {
            line.rsplit_once(':')?
                .1
                .trim()
                .split('(')
                .next()?
                .trim()
                .parse::<Ipv4Addr>()
                .ok()
        })
        .filter(|ip| ip.is_private() || ip.is_link_local())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selects_lan_interfaces() {
        let addresses = lan_addresses(
            "IPv4 Address : 10.1.2.3(Preferred)\r\nIPv4 Address : 192.168.1.8\r\nIPv4 Address : 169.254.1.2",
        );
        assert_eq!(
            addresses,
            [
                Ipv4Addr::new(10, 1, 2, 3),
                Ipv4Addr::new(192, 168, 1, 8),
                Ipv4Addr::new(169, 254, 1, 2)
            ]
        );
    }

    #[test]
    fn ignores_non_lan_addresses_and_gateways() {
        assert!(lan_addresses("IPv4 Address : 127.0.0.1\nIPv4 Address : 203.0.113.10\nDefault Gateway : 192.168.1.1\nIPv4 Address : invalid").is_empty());
    }
}
