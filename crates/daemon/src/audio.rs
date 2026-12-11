use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
};

use anyhow::Result;
use rustfft::{FftPlanner, num_complex::Complex32};
use wasapi::{DeviceEnumerator, Direction, SampleType, StreamMode, WasapiError, WaveFormat};

type Levels = (Arc<Mutex<[f32; 4]>>, Arc<Mutex<Option<String>>>);

pub struct Audio {
    stop: Arc<AtomicBool>,
    levels: Levels,
    thread: Option<JoinHandle<()>>,
}

impl Audio {
    pub fn start() -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let levels = Levels::default();
        let state = (stop.clone(), levels.clone());
        let thread = thread::spawn(move || {
            if let Err(error) = capture(&state.0, &state.1.0)
                && let Ok(mut detail) = state.1.1.lock()
            {
                *detail = Some(format!("WASAPI loopback: {error:#}"));
            }
        });
        Self {
            stop,
            levels,
            thread: Some(thread),
        }
    }

    pub fn levels(&self, gain: f32) -> [f32; 4] {
        self.levels.0.lock().map_or([0.0; 4], |levels| {
            levels.map(|level| (level * gain).clamp(0.0, 1.0))
        })
    }

    pub fn error(&self) -> Option<String> {
        self.levels.1.lock().ok().and_then(|detail| detail.clone())
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn capture(stop: &AtomicBool, levels: &Mutex<[f32; 4]>) -> Result<()> {
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            // SAFETY: Balances MTA initialization on this thread.
            unsafe {
                wasapi::deinitialize();
            }
        }
    }
    wasapi::initialize_mta().ok()?;
    let _apartment = Apartment;
    let enumerator = DeviceEnumerator::new()?;
    let device = enumerator.get_default_device(Direction::Render)?;
    let mut client = device.get_iaudioclient()?;
    let format = WaveFormat::new(32, 32, SampleType::Float, 48000, 2, None);
    let (_, minimum) = client.get_device_period()?;
    client.initialize_client(
        &format,
        Direction::Capture,
        StreamMode::EventsShared {
            autoconvert: true,
            buffer_duration_hns: minimum,
        },
        None,
    )?;
    let events = client.set_get_eventhandle()?;
    let reader = client.get_audiocaptureclient()?;
    let mut data = vec![0; client.get_buffer_size()? as usize * 8];
    let n = 2048;
    let fft = FftPlanner::new().plan_fft_forward(n);
    let mut spectrum = vec![Complex32::default(); n];
    let mut scratch = vec![Complex32::default(); fft.get_inplace_scratch_len()];
    let window: Vec<_> = (0..n)
        .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos())
        .collect();
    let mut written = 0;
    client.start_stream()?;
    while !stop.load(Ordering::Acquire) {
        match events.wait_for_event(65) {
            Ok(()) => {}
            Err(WasapiError::EventTimeout) => {
                if let Ok(mut value) = levels.lock() {
                    *value = value.map(|x| x * 0.70);
                }
                continue;
            }
            Err(error) => return Err(error.into()),
        }
        while reader.get_next_packet_size()?.unwrap_or(0) > 0 {
            let (count, info) = reader.read_from_device(&mut data)?;
            for frame in data[..count as usize * 8].as_chunks::<8>().0 {
                let sample = if info.flags.silent {
                    0.0
                } else {
                    let left = f32::from_le_bytes([frame[0], frame[1], frame[2], frame[3]]);
                    let right = f32::from_le_bytes([frame[4], frame[5], frame[6], frame[7]]);
                    (left + right) * 0.5
                };
                spectrum[written] = Complex32::new(sample.clamp(-1.0, 1.0) * window[written], 0.0);
                written += 1;
                if written != n {
                    continue;
                }
                fft.process_with_scratch(&mut spectrum, &mut scratch);
                let band = |lo: usize, hi: usize| -> f32 {
                    spectrum[lo..hi]
                        .iter()
                        .map(Complex32::norm_sqr)
                        .sum::<f32>()
                        .sqrt()
                        / n as f32
                };
                let v = [
                    band(1, 11) * 12.0,
                    band(11, 85) * 16.0,
                    band(85, 511) * 22.0,
                    band(1, 511) * 8.0,
                ];
                if let Ok(mut current) = levels.lock() {
                    *current =
                        std::array::from_fn(|i| (0.4 * current[i] + 0.6 * v[i]).clamp(0.0, 1.0));
                }
                written = 0;
            }
        }
    }
    client.stop_stream()?;
    Ok(())
}
