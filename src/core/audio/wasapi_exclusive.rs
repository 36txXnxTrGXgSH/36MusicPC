//! Sortie WASAPI exclusive : le périphérique est piloté à la fréquence du fichier, sans le
//! mélangeur de Windows. Contient du code `unsafe`, limité aux appels COM.

use super::mixer::Mixer;
use crate::{CoreError, Result};
use parking_lot::Mutex;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::KernelStreaming::KSDATAFORMAT_SUBTYPE_PCM;
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::Threading::{AvSetMmThreadCharacteristicsW, CreateEventW, WaitForSingleObject};
use windows::core::{HSTRING, w};

const WAVE_EXTENSIBLE: u16 = 0xFFFE;

/// Entier envoyé au périphérique : (taille du conteneur, bits utiles).
const FORMATS: [(u16, u16); 4] = [(32, 32), (32, 24), (24, 24), (16, 16)];

pub struct ExclusiveOutput {
    pub rate: u32,
    pub bits: u16,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

struct Session {
    client: IAudioClient,
    render: IAudioRenderClient,
    event: HANDLE,
    frames: u32,
    rate: u32,
    container: u16,
    bits: u16,
}

fn err(e: windows::core::Error) -> CoreError {
    CoreError::Output(e.message())
}

fn wave_format(rate: u32, container: u16, bits: u16) -> WAVEFORMATEXTENSIBLE {
    let align = container / 8 * 2;
    WAVEFORMATEXTENSIBLE {
        Format: WAVEFORMATEX {
            wFormatTag: WAVE_EXTENSIBLE,
            nChannels: 2,
            nSamplesPerSec: rate,
            nAvgBytesPerSec: rate * u32::from(align),
            nBlockAlign: align,
            wBitsPerSample: container,
            cbSize: 22,
        },
        Samples: WAVEFORMATEXTENSIBLE_0 { wValidBitsPerSample: bits },
        dwChannelMask: 3,
        SubFormat: KSDATAFORMAT_SUBTYPE_PCM,
    }
}

/// Fréquences à essayer : celle du fichier, puis ses parentes, puis les usuelles.
fn candidate_rates(wanted: u32) -> Vec<u32> {
    let base = if wanted.is_multiple_of(11_025) { 44_100 } else { 48_000 };
    let mut rates = vec![wanted];
    rates.extend([4, 2, 1].map(|k| base * k).iter().filter(|r| **r <= wanted));
    rates.extend([base, 48_000, 44_100, 96_000]);
    let mut seen = Vec::new();
    rates.retain(|r| {
        !seen.contains(r) && {
            seen.push(*r);
            true
        }
    });
    rates
}

/// Convertit le bloc f32 en entiers petit-boutistes.
fn encode(src: &[f32], container: u16, bits: u16, dst: &mut [u8]) {
    let scale = 2f64.powi(i32::from(bits) - 1);
    let shift = u32::from(container - bits);
    let step = usize::from(container / 8);
    for (s, d) in src.iter().zip(dst.chunks_exact_mut(step)) {
        let v = (f64::from(*s) * scale).round_ties_even().clamp(-scale, scale - 1.0) as i32;
        let b = (v << shift).to_le_bytes();
        d.copy_from_slice(&b[..step]);
    }
}

impl Session {
    /// # Safety
    /// COM doit être initialisé sur ce fil.
    unsafe fn open(endpoint: &str, wanted: u32) -> Result<Self> {
        unsafe {
            let list: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(err)?;
            let device = list.GetDevice(&HSTRING::from(endpoint)).map_err(err)?;
            let mut client: IAudioClient = device.Activate(CLSCTX_ALL, None).map_err(err)?;
            let (rate, container, bits) = candidate_rates(wanted)
                .into_iter()
                .flat_map(|r| FORMATS.map(|(c, b)| (r, c, b)))
                .find(|&(r, c, b)| {
                    let f = wave_format(r, c, b);
                    client.IsFormatSupported(AUDCLNT_SHAREMODE_EXCLUSIVE, (&raw const f).cast(), None).is_ok()
                })
                .ok_or_else(|| CoreError::Output("le périphérique refuse le mode exclusif".into()))?;
            let format = wave_format(rate, container, bits);
            let mut period = 0i64;
            client.GetDevicePeriod(Some(&mut period), None).map_err(err)?;
            let init = |c: &IAudioClient, p: i64| {
                c.Initialize(
                    AUDCLNT_SHAREMODE_EXCLUSIVE,
                    AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
                    p,
                    p,
                    (&raw const format).cast(),
                    None,
                )
            };
            if let Err(e) = init(&client, period) {
                if e.code() != AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED {
                    return Err(err(e));
                }
                // Le pilote impose un alignement : on repart de la taille qu'il propose.
                let frames = client.GetBufferSize().map_err(err)?;
                period = (1e7 * f64::from(frames) / f64::from(rate)).round() as i64;
                client = device.Activate(CLSCTX_ALL, None).map_err(err)?;
                init(&client, period).map_err(err)?;
            }
            let event = CreateEventW(None, false, false, None).map_err(err)?;
            client.SetEventHandle(event).map_err(err)?;
            Ok(Self {
                render: client.GetService().map_err(err)?,
                frames: client.GetBufferSize().map_err(err)?,
                client,
                event,
                rate,
                container,
                bits,
            })
        }
    }

    /// # Safety
    /// À appeler sur le fil qui a ouvert la session.
    unsafe fn run(&self, mixer: &Mutex<Mixer>, stop: &AtomicBool) -> windows::core::Result<()> {
        let samples = self.frames as usize * 2;
        let bytes = samples * usize::from(self.container / 8);
        let mut buf = vec![0f32; samples];
        unsafe {
            let _ = AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut 0);
            // Premier tampon silencieux, exigé avant le démarrage.
            self.render.GetBuffer(self.frames)?;
            self.render.ReleaseBuffer(self.frames, AUDCLNT_BUFFERFLAGS_SILENT.0 as u32)?;
            self.client.Start()?;
            while !stop.load(Ordering::Acquire) {
                if WaitForSingleObject(self.event, 2000) != WAIT_OBJECT_0 {
                    return Err(windows::core::Error::from(AUDCLNT_E_DEVICE_INVALIDATED));
                }
                match mixer.try_lock() {
                    Some(mut m) => m.render(&mut buf),
                    None => buf.fill(0.0),
                }
                let ptr = self.render.GetBuffer(self.frames)?;
                let dst = std::slice::from_raw_parts_mut(ptr, bytes);
                encode(&buf, self.container, self.bits, dst);
                self.render.ReleaseBuffer(self.frames, 0)?;
            }
            self.client.Stop()
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY : l'événement appartient à la session et n'est fermé qu'ici.
        unsafe {
            let _ = CloseHandle(self.event);
        }
    }
}

impl ExclusiveOutput {
    pub fn open(
        endpoint: &str,
        wanted: u32,
        mixer: Arc<Mutex<Mixer>>,
        lost: Arc<AtomicBool>,
    ) -> Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = crossbeam_channel::bounded(1);
        let (endpoint, flag) = (endpoint.to_string(), stop.clone());
        let thread = std::thread::Builder::new().name("sortie-exclusive".into()).spawn(move || {
            // SAFETY : COM est initialisé puis libéré sur ce fil, et la session n'en sort pas.
            unsafe {
                let com = CoInitializeEx(None, COINIT_MULTITHREADED);
                match Session::open(&endpoint, wanted) {
                    Ok(s) => {
                        mixer.lock().set_rate(s.rate);
                        let _ = tx.send(Ok((s.rate, s.bits)));
                        if let Err(e) = s.run(&mixer, &flag) {
                            tracing::warn!("sortie exclusive perdue : {}", e.message());
                            lost.store(true, Ordering::Release);
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(Err(e));
                    }
                }
                if com.is_ok() {
                    CoUninitialize();
                }
            }
        })?;
        let (rate, bits) =
            rx.recv().map_err(|_| CoreError::Output("la sortie exclusive n'a pas démarré".into()))??;
        Ok(Self { rate, bits, stop, thread: Some(thread) })
    }
}

impl Drop for ExclusiveOutput {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoding_is_exact() {
        let mut d = [0u8; 8];
        // 24 bits utiles dans 32 : les marqueurs DoP doivent passer sans changement.
        let word = 0x05_1234_i32;
        encode(&[word as f32 / 8_388_608.0, -1.0], 32, 24, &mut d);
        assert_eq!(i32::from_le_bytes([d[0], d[1], d[2], d[3]]) >> 8, word);
        assert_eq!(i32::from_le_bytes([d[4], d[5], d[6], d[7]]), i32::MIN);
        let mut d = [0u8; 4];
        encode(&[1.0, 0.5], 16, 16, &mut d);
        assert_eq!(d, [0xFF, 0x7F, 0x00, 0x40]);
    }

    #[test]
    fn rates_stay_in_the_same_family_first() {
        assert_eq!(candidate_rates(352_800)[..4], [352_800, 176_400, 88_200, 44_100]);
        assert_eq!(candidate_rates(48_000)[0], 48_000);
    }
}
