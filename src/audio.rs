use anyhow::{Context, Result, ensure};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::{
    collections::VecDeque,
    io::Write,
    process::ChildStdin,
    sync::mpsc::{Receiver, sync_channel},
    thread,
    time::{Duration, Instant},
};
pub struct Audio {
    pub rate: u32,
    pub channels: u16,
    rx: Receiver<Vec<f32>>,
    pub stream: Option<cpal::Stream>,
}
impl Audio {
    pub fn open(test: bool) -> Result<Self> {
        let (tx, rx) = sync_channel(16);
        if test {
            return Ok(Self {
                rate: 48000,
                channels: 2,
                rx,
                stream: None,
            });
        }
        let dev = cpal::default_host()
            .default_output_device()
            .context("No default playback endpoint")?;
        let cfg = dev.default_output_config()?;
        ensure!(
            cfg.sample_format() == cpal::SampleFormat::F32,
            "Select a floating point Windows audio mix format"
        );
        let rate = cfg.sample_rate().0;
        let channels = cfg.channels();
        println!("WASAPI: {} ({rate} Hz, {channels} channels)", dev.name()?);
        let stream = dev.build_input_stream(
            &cfg.into(),
            move |samples: &[f32], _| {
                let _ = tx.try_send(samples.to_vec());
            },
            |e| eprintln!("Audio error: {e}"),
            None,
        )?;
        Ok(Self {
            rate,
            channels,
            rx,
            stream: Some(stream),
        })
    }
    // WASAPI can stop delivering packets during silence. Keep the Opus clock running.
    pub fn feed(self, mut pipe: ChildStdin) -> Result<Option<cpal::Stream>> {
        let Self {
            rate,
            channels,
            rx,
            stream,
        } = self;
        if let Some(s) = &stream {
            s.play()?
        }
        thread::spawn(move || {
            let n = rate as usize / 50 * channels as usize;
            let mut queue = VecDeque::new();
            let mut buf = Vec::with_capacity(n * 4);
            let tick = Duration::from_millis(20);
            let mut next = Instant::now();
            loop {
                for chunk in rx.try_iter() {
                    queue.extend(chunk)
                }
                if queue.len() > n * 5 {
                    queue.drain(..queue.len() - n * 2);
                }
                buf.clear();
                for _ in 0..n {
                    buf.extend_from_slice(&queue.pop_front().unwrap_or(0.0).to_le_bytes())
                }
                if pipe.write_all(&buf).is_err() {
                    break;
                }
                next += tick;
                if next + tick * 5 < Instant::now() {
                    next = Instant::now()
                }
                thread::sleep(next.saturating_duration_since(Instant::now()));
            }
        });
        Ok(stream)
    }
}
