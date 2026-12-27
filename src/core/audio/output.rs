//! Sorties audio : partagée (cpal) ou exclusive (WASAPI direct).

use super::mixer::Mixer;
use super::wasapi_exclusive::ExclusiveOutput;
use crate::{CoreError, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct OutputConfig {
    /// Identifiant du périphérique ; `None` suit la sortie par défaut de Windows.
    pub device: Option<String>,
    pub exclusive: bool,
    /// Envoyer le DSD tel quel, en mode exclusif seulement.
    pub dop: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DeviceInfo {
    pub id: String,
    pub name: String,
}

fn out_err(e: impl std::fmt::Display) -> CoreError {
    CoreError::Output(e.to_string())
}

fn host() -> cpal::Host {
    #[cfg(feature = "asio")]
    if let Ok(h) = cpal::host_from_id(cpal::HostId::Asio) {
        return h;
    }
    cpal::default_host()
}

/// Périphériques de sortie présents.
pub fn devices() -> Vec<DeviceInfo> {
    let Ok(list) = host().output_devices() else { return Vec::new() };
    list.filter_map(|d| {
        let id = d.id().ok()?.to_string();
        let name = d.description().map_or_else(|_| id.clone(), |x| x.name().to_string());
        Some(DeviceInfo { id, name })
    })
    .collect()
}

pub fn default_device_id() -> Option<String> {
    host().default_output_device()?.id().ok().map(|i| i.to_string())
}

enum Backend {
    Shared(#[allow(dead_code)] cpal::Stream),
    Exclusive(#[allow(dead_code)] ExclusiveOutput),
}

/// Une sortie ouverte. La fermer = la laisser tomber.
pub struct Output {
    backend: Backend,
    pub rate: u32,
    pub device_id: String,
    pub description: String,
    lost: Arc<AtomicBool>,
}

impl Output {
    /// `wanted_rate` ne sert qu'au mode exclusif ; en partagé, Windows impose la sienne.
    pub fn open(cfg: &OutputConfig, wanted_rate: u32, mixer: &Arc<Mutex<Mixer>>) -> Result<Self> {
        let host = host();
        let device = match &cfg.device {
            Some(id) => {
                let id = id.parse().map_err(out_err)?;
                host.device_by_id(&id)
            }
            None => host.default_output_device(),
        }
        .ok_or_else(|| CoreError::Output("aucun périphérique de sortie".into()))?;
        let device_id = device.id().map_err(out_err)?.to_string();
        let name = device.description().map_or_else(|_| device_id.clone(), |d| d.name().into());
        let lost = Arc::new(AtomicBool::new(false));

        if cfg.exclusive {
            let endpoint = device_id.split_once(':').map_or(device_id.as_str(), |(_, id)| id);
            let ex = ExclusiveOutput::open(endpoint, wanted_rate, mixer.clone(), lost.clone())?;
            return Ok(Self {
                rate: ex.rate,
                description: format!("{name} · exclusif {} bits", ex.bits),
                backend: Backend::Exclusive(ex),
                device_id,
                lost,
            });
        }

        let supported = device.default_output_config().map_err(out_err)?;
        let config: cpal::StreamConfig = supported.into();
        let (rate, channels) = (config.sample_rate, usize::from(config.channels));
        mixer.lock().set_rate(rate);
        let (mix, flag) = (mixer.clone(), lost.clone());
        let mut stereo = vec![0f32; 16_384];
        let stream = device
            .build_output_stream::<f32, _, _>(
                config,
                move |data: &mut [f32], _| {
                    // Le verrou n'est pris ailleurs que lorsque la sortie est fermée.
                    let Some(mut m) = mix.try_lock() else {
                        data.fill(0.0);
                        return;
                    };
                    if channels == 2 {
                        m.render(data);
                        return;
                    }
                    for part in data.chunks_mut(8192 * channels) {
                        let frames = part.len() / channels;
                        let s = &mut stereo[..frames * 2];
                        m.render(s);
                        for (o, f) in part.chunks_mut(channels).zip(s.as_chunks::<2>().0) {
                            if channels == 1 {
                                o[0] = (f[0] + f[1]) * 0.5;
                            } else {
                                o.fill(0.0);
                                o[..2].copy_from_slice(f);
                            }
                        }
                    }
                },
                move |e| match e.kind() {
                    cpal::ErrorKind::Xrun
                    | cpal::ErrorKind::RealtimeDenied
                    | cpal::ErrorKind::DeviceChanged => tracing::debug!("sortie audio : {e}"),
                    _ => {
                        tracing::warn!("sortie audio perdue : {e}");
                        flag.store(true, Ordering::Release);
                    }
                },
                None,
            )
            .map_err(out_err)?;
        stream.play().map_err(out_err)?;
        Ok(Self {
            backend: Backend::Shared(stream),
            rate,
            device_id,
            description: format!("{name} · partagé"),
            lost,
        })
    }

    pub fn is_lost(&self) -> bool {
        self.lost.load(Ordering::Acquire)
    }

    pub fn is_exclusive(&self) -> bool {
        matches!(self.backend, Backend::Exclusive(_))
    }
}
