//! The JACK client: microphone inputs `in_1` (and `in_2`), headphone outputs `out_l` /
//! `out_r`. It lives as long as the program, so the musician hears themself and sees
//! their level before joining a recorder. Joining hands the audio thread the network
//! parts ([`Net`]) through a queue; parts it no longer uses come back through another
//! queue, to be dropped outside the audio thread.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

use anyhow::{Context, Result};
use netaudio::{AudioChunk, PlayoutHistory, Receiver, SendQueue, UNKNOWN};

/// Levels the window sets and the audio thread reads (f32 bits), and meters the audio
/// thread fills (peaks since the last read).
pub struct Monitor {
    pub mix_gain: AtomicU32,
    pub self_gain: AtomicU32,
    pub mic_peak: AtomicU32,
    pub mix_peak: AtomicU32,
    /// Channels taken from the inputs: 1 or 2.
    pub channels: AtomicUsize,
    /// Input + output latency of this computer, frames (for `heard`).
    pub latency: AtomicU64,
    pub xruns: AtomicU64,
}

impl Monitor {
    fn new(channels: usize) -> Monitor {
        Monitor {
            mix_gain: AtomicU32::new(1f32.to_bits()),
            self_gain: AtomicU32::new(1f32.to_bits()),
            mic_peak: AtomicU32::new(0),
            mix_peak: AtomicU32::new(0),
            channels: AtomicUsize::new(channels),
            latency: AtomicU64::new(0),
            xruns: AtomicU64::new(0),
        }
    }

    pub fn set(a: &AtomicU32, v: f32) {
        a.store(v.to_bits(), Relaxed);
    }

    fn get(a: &AtomicU32) -> f32 {
        f32::from_bits(a.load(Relaxed))
    }

    pub fn take_peak(a: &AtomicU32) -> f32 {
        f32::from_bits(a.swap(0, Relaxed))
    }

    fn note_peak(a: &AtomicU32, v: f32) {
        a.fetch_max(v.to_bits(), Relaxed);
    }
}

/// What the audio thread needs to stream to a recorder and play its monitor mix.
pub struct Net {
    pub queue: SendQueue,
    pub incoming: rtrb::Consumer<AudioChunk>,
    pub receiver: Receiver,
    pub history: PlayoutHistory,
    /// Channels the stream carries.
    pub channels: usize,
}

enum ToAudio {
    Join(Box<Net>),
    Leave,
}

/// The running JACK client and the window's ends of its queues.
pub struct Audio {
    client: jack::AsyncClient<Notifications, Process>,
    pub monitor: Arc<Monitor>,
    pub sample_rate: u32,
    pub max_block: usize,
    /// Real-time priority for network threads: just below the audio thread (they feed it).
    pub net_priority: u8,
    commands: rtrb::Producer<ToAudio>,
    trash: rtrb::Consumer<Box<Net>>,
    in_names: Vec<String>,
    out_names: Vec<String>,
}

impl Audio {
    pub fn start(channels: usize, connect: bool) -> Result<Audio> {
        let (client, _) = jack::Client::new("acompanion", jack::ClientOptions::NO_START_SERVER)
            .context(
                "nie można połączyć się z serwerem dźwięku JACK/PipeWire \
                 (zainstaluj pipewire-jack i uruchom: pw-jack acompanion)",
            )?;
        let sample_rate = client.sample_rate();
        let max_block = client.buffer_size() as usize;
        // SAFETY: the client pointer is valid while `client` lives.
        let audio_prio = unsafe { jack::jack_sys::jack_client_real_time_priority(client.raw()) };
        let net_priority = (audio_prio - 5).clamp(1, 99) as u8;
        let ins = [
            client.register_port("in_1", jack::AudioIn::default())?,
            client.register_port("in_2", jack::AudioIn::default())?,
        ];
        let outs = [
            client.register_port("out_l", jack::AudioOut::default())?,
            client.register_port("out_r", jack::AudioOut::default())?,
        ];
        let in_names: Vec<String> = ins.iter().filter_map(|p| p.name().ok()).collect();
        let out_names: Vec<String> = outs.iter().filter_map(|p| p.name().ok()).collect();
        let monitor = Arc::new(Monitor::new(channels));
        let (commands, from_ui) = rtrb::RingBuffer::new(4);
        let (to_trash, trash) = rtrb::RingBuffer::new(4);
        let process = Process {
            ins,
            outs,
            monitor: monitor.clone(),
            commands: from_ui,
            trash: to_trash,
            net: None,
            clock: 0,
            last: None,
            gains: (1.0, 1.0),
        };
        let client = client.activate_async(
            Notifications {
                monitor: monitor.clone(),
            },
            process,
        )?;
        let audio = Audio {
            client,
            monitor,
            sample_rate,
            max_block,
            net_priority,
            commands,
            trash,
            in_names,
            out_names,
        };
        if connect {
            audio.connect_hardware();
        }
        Ok(audio)
    }

    /// The sound buffer now, frames.
    pub fn buffer_size(&self) -> u32 {
        self.client.as_client().buffer_size()
    }

    /// Starts streaming with `net` (instead of what streamed before).
    pub fn join(&mut self, net: Net) {
        self.collect();
        let _ = self.commands.push(ToAudio::Join(Box::new(net)));
    }

    /// Stops streaming.
    pub fn leave(&mut self) {
        self.collect();
        let _ = self.commands.push(ToAudio::Leave);
    }

    /// Drops what the audio thread gave back; call now and then.
    pub fn collect(&mut self) {
        while self.trash.pop().is_ok() {}
    }

    /// Notes this computer's latency (input + output, as JACK reports it for what is
    /// connected now); call about once a second.
    pub fn measure_latency(&self) {
        let client = self.client.as_client();
        let latency = |name: Option<&String>, kind| {
            name.and_then(|n| client.port_by_name(n))
                .and_then(|p| p.get_latency_range(kind).ok())
                .map_or(0, |(_, max)| max)
        };
        let frames = latency(self.in_names.first(), jack::LatencyType::Capture)
            + latency(self.out_names.first(), jack::LatencyType::Playback);
        self.monitor.latency.store(frames as u64, Relaxed);
    }

    /// Connects the first capture ports to our inputs and our outputs to the first
    /// playback ports.
    fn connect_hardware(&self) {
        let client = self.client.as_client();
        let physical =
            |flag| client.ports(None, Some("audio"), flag | jack::PortFlags::IS_PHYSICAL);
        let capture = physical(jack::PortFlags::IS_OUTPUT);
        let playback = physical(jack::PortFlags::IS_INPUT);
        for (src, dst) in capture.iter().zip(&self.in_names) {
            let _ = client.connect_ports_by_name(src, dst);
        }
        if !playback.is_empty() {
            for (src, dst) in self.out_names.iter().zip(playback.iter().cycle()) {
                let _ = client.connect_ports_by_name(src, dst);
            }
        }
    }
}

struct Notifications {
    monitor: Arc<Monitor>,
}

impl jack::NotificationHandler for Notifications {
    fn xrun(&mut self, _: &jack::Client) -> jack::Control {
        self.monitor.xruns.fetch_add(1, Relaxed);
        jack::Control::Continue
    }
}

struct Process {
    ins: [jack::Port<jack::AudioIn>; 2],
    outs: [jack::Port<jack::AudioOut>; 2],
    monitor: Arc<Monitor>,
    commands: rtrb::Consumer<ToAudio>,
    trash: rtrb::Producer<Box<Net>>,
    net: Option<Box<Net>>,
    /// Local frame clock: JACK's frame time extended to 64 bits. It keeps running through
    /// xruns, so lost cycles become gaps in the stream instead of shifting its clock.
    clock: u64,
    /// Frame time and length of the previous cycle.
    last: Option<(u32, u64)>,
    /// Mix and self gains at the end of the last block (they glide across a block).
    gains: (f32, f32),
}

impl jack::ProcessHandler for Process {
    fn process(&mut self, _: &jack::Client, ps: &jack::ProcessScope) -> jack::Control {
        let frames = ps.n_frames() as usize;
        let now = netaudio::net::now_ns();
        let frame_time = ps.last_frame_time();
        let mut skipped = 0;
        if let Some((prev, prev_len)) = self.last {
            let delta = frame_time.wrapping_sub(prev) as u64;
            self.clock += delta;
            skipped = delta.saturating_sub(prev_len);
        }
        self.last = Some((frame_time, frames as u64));
        assert_no_alloc::assert_no_alloc(|| self.take_commands());
        let [o1, o2] = &mut self.outs;
        let mut outs = [o1.as_mut_slice(ps), o2.as_mut_slice(ps)];
        let ins = [self.ins[0].as_slice(ps), self.ins[1].as_slice(ps)];
        let (net, monitor, gains, clock) =
            (&mut self.net, &self.monitor, &mut self.gains, self.clock);
        assert_no_alloc::assert_no_alloc(|| {
            run_block(
                net,
                monitor,
                gains,
                (&ins, &mut outs),
                (clock, skipped, frames, now),
            );
        });
        jack::Control::Continue
    }
}

impl Process {
    /// Applies the window's commands. The parts replaced go to the trash; a command waits
    /// while the trash is full (dropping them here would free memory in the audio thread).
    fn take_commands(&mut self) {
        while let Ok(cmd) = self.commands.peek() {
            let next = match cmd {
                ToAudio::Join(_) | ToAudio::Leave if self.net.is_some() && self.trash.is_full() => {
                    return;
                }
                _ => self.commands.pop(),
            };
            let new = match next {
                Ok(ToAudio::Join(net)) => Some(net),
                Ok(ToAudio::Leave) => None,
                Err(_) => return,
            };
            if let Some(old) = std::mem::replace(&mut self.net, new) {
                // Room was checked above.
                if let Err(rtrb::PushError::Full(old)) = self.trash.push(old) {
                    std::mem::forget(old);
                }
            }
        }
    }
}

/// One block: the monitor mix from the network (if joined) at the "mix" level plus the
/// microphone at the "me" level to the headphones, and the microphone to the network.
fn run_block(
    net: &mut Option<Box<Net>>,
    m: &Monitor,
    gains: &mut (f32, f32),
    (ins, outs): (&[&[f32]; 2], &mut [&mut [f32]; 2]),
    (clock, skipped, frames, now): (u64, u64, usize, u64),
) {
    let playout = match net.as_mut() {
        Some(n) => {
            while let Ok(chunk) = n.incoming.pop() {
                n.receiver.push(&chunk);
            }
            n.receiver.skip(skipped);
            n.receiver.process(&mut outs[..], frames, now)
        }
        None => {
            for o in outs.iter_mut() {
                o[..frames].fill(0.0);
            }
            None
        }
    };
    let channels = net
        .as_ref()
        .map_or_else(|| m.channels.load(Relaxed), |n| n.channels)
        .clamp(1, 2);
    let mut mic_peak = 0.0f32;
    for i in &ins[..channels] {
        for v in &i[..frames] {
            mic_peak = mic_peak.max(v.abs());
        }
    }
    let (mix_to, self_to) = (Monitor::get(&m.mix_gain), Monitor::get(&m.self_gain));
    let (mix_was, self_was) = *gains;
    let step = |from: f32, to: f32, k: usize| from + (to - from) * (k + 1) as f32 / frames as f32;
    let mut mix_peak = 0.0f32;
    for (c, out) in outs.iter_mut().enumerate() {
        // One microphone goes to both ears; two inputs to left and right.
        let own = ins[c % channels];
        for (k, y) in out[..frames].iter_mut().enumerate() {
            let x = *y * step(mix_was, mix_to, k);
            mix_peak = mix_peak.max(x.abs());
            *y = x + own[k] * step(self_was, self_to, k);
        }
    }
    Monitor::note_peak(&m.mic_peak, mic_peak);
    Monitor::note_peak(&m.mix_peak, mix_peak);
    *gains = (mix_to, self_to);
    if let Some(n) = net.as_mut() {
        n.history.record(clock, playout);
        let heard = if playout.is_some() {
            n.history.heard(clock, m.latency.load(Relaxed))
        } else {
            UNKNOWN
        };
        n.queue
            .push(clock, heard, &ins[..n.channels.min(2)], frames);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_microphone_reaches_both_ears_without_a_recorder() {
        let m = Monitor::new(1);
        Monitor::set(&m.self_gain, 0.5);
        let mic = vec![0.8f32; 64];
        let silent = vec![0.0f32; 64];
        let (mut l, mut r) = (vec![1.0f32; 64], vec![1.0f32; 64]);
        let mut gains = (1.0, 0.5);
        let ins: [&[f32]; 2] = [&mic, &silent];
        assert_no_alloc::assert_no_alloc(|| {
            let mut outs: [&mut [f32]; 2] = [&mut l, &mut r];
            run_block(&mut None, &m, &mut gains, (&ins, &mut outs), (0, 0, 64, 0));
        });
        assert!(l.iter().chain(&r).all(|&v| (v - 0.4).abs() < 1e-6));
        assert_eq!(Monitor::take_peak(&m.mic_peak), 0.8);
        assert_eq!(Monitor::take_peak(&m.mix_peak), 0.0);
        // With two channels the second input goes to the right ear.
        m.channels.store(2, Relaxed);
        let ins: [&[f32]; 2] = [&mic, &silent];
        let mut outs: [&mut [f32]; 2] = [&mut l, &mut r];
        run_block(&mut None, &m, &mut gains, (&ins, &mut outs), (0, 0, 64, 0));
        assert!(l.iter().all(|&v| (v - 0.4).abs() < 1e-6));
        assert!(r.iter().all(|&v| v == 0.0));
    }
}
