//! Ce que l'application consomme, lu aux mêmes sources que le Gestionnaire des tâches, et le moyen
//! de savoir si une autre fenêtre la cache.

use std::time::Instant;
use windows::Wdk::Graphics::Direct3D as km;
use windows::Win32::Foundation::{FILETIME, HANDLE, HWND, LUID, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2,
};
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
use windows::Win32::UI::WindowsAndMessaging as wm;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Usage {
    /// Part de la carte graphique et du processeur entier, de 0 à 1.
    pub gpu: f32,
    pub cpu: f32,
    /// Durée couverte par la mesure, en secondes.
    pub secs: f32,
}

/// Unité de calcul d'une carte graphique.
type Node = (LUID, u32);

pub struct Meter {
    nodes: Vec<Node>,
    cores: f32,
    last: Option<(Instant, Vec<i64>, u64)>,
    pub usage: Usage,
}

impl Default for Meter {
    fn default() -> Self {
        let cores = std::thread::available_parallelism().map_or(1.0, |n| n.get() as f32);
        Self { nodes: nodes(), cores, last: None, usage: Usage::default() }
    }
}

impl Meter {
    /// Nouvelle mesure si la précédente a plus de `every` secondes. Coûte quelques microsecondes.
    pub fn read(&mut self, every: f32) -> Option<Usage> {
        let now = Instant::now();
        if self.last.as_ref().is_some_and(|l| (now - l.0).as_secs_f32() < every) {
            return None;
        }
        let ran: Vec<i64> = self.nodes.iter().map(|n| running(*n)).collect();
        let cpu = processor();
        let (at, old, was) = self.last.replace((now, ran.clone(), cpu))?;
        let secs = (now - at).as_secs_f32();
        // Une longue absence ne dit rien de l'instant présent.
        if secs > every * 4.0 + 1.0 {
            return None;
        }
        let share = |d: f32| d / 1e7 / secs;
        // Comme Windows : l'unité la plus occupée fait le total.
        let gpu = ran.iter().zip(&old).map(|(a, b)| share((a - b).max(0) as f32)).fold(0.0, f32::max);
        self.usage = Usage { gpu, cpu: share(cpu.saturating_sub(was) as f32) / self.cores, secs };
        Some(self.usage)
    }
}

fn nodes() -> Vec<Node> {
    let mut list = [km::D3DKMT_ADAPTERINFO::default(); 16];
    let mut all = km::D3DKMT_ENUMADAPTERS2 { NumAdapters: 16, pAdapters: list.as_mut_ptr() };
    // SAFETY : `list` a la place annoncée et vit pendant l'appel.
    if unsafe { km::D3DKMTEnumAdapters2(&mut all) }.is_err() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for a in list.iter().take(all.NumAdapters as usize) {
        let q = km::D3DKMT_QUERYSTATISTICS {
            Type: km::D3DKMT_QUERYSTATISTICS_ADAPTER,
            AdapterLuid: a.AdapterLuid,
            ..Default::default()
        };
        // SAFETY : la demande est complète ; le système remplit la réponse prévue pour ce type.
        unsafe {
            if km::D3DKMTQueryStatistics(&q).is_ok() {
                let n = q.QueryResult.AdapterInformation.NodeCount.min(64);
                out.extend((0..n).map(|i| (a.AdapterLuid, i)));
            }
            let _ = km::D3DKMTCloseAdapter(&km::D3DKMT_CLOSEADAPTER { hAdapter: a.hAdapter });
        }
    }
    out
}

/// Temps de travail de cette unité pour nous, en dixièmes de microseconde.
fn running((luid, node): Node) -> i64 {
    let mut q = km::D3DKMT_QUERYSTATISTICS {
        Type: km::D3DKMT_QUERYSTATISTICS_PROCESS_NODE,
        AdapterLuid: luid,
        hProcess: process(),
        ..Default::default()
    };
    q.Anonymous.QueryProcessNode = km::D3DKMT_QUERYSTATISTICS_QUERY_NODE { NodeId: node };
    // SAFETY : la demande est complète ; la réponse lue est celle de ce type de demande.
    unsafe {
        if km::D3DKMTQueryStatistics(&q).is_ok() {
            q.QueryResult.ProcessNodeInformation.RunningTime
        } else {
            0
        }
    }
}

fn process() -> HANDLE {
    // SAFETY : sans condition ; rend un repère vers notre propre programme.
    unsafe { GetCurrentProcess() }
}

/// Temps de processeur consommé depuis le lancement, en dixièmes de microseconde.
fn processor() -> u64 {
    let mut t = [FILETIME::default(); 4];
    let [a, b, kernel, user] = &mut t;
    // SAFETY : quatre emplacements valides.
    if unsafe { GetProcessTimes(process(), a, b, kernel, user) }.is_err() {
        return 0;
    }
    let long = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
    long(t[2]) + long(t[3])
}

/// Mémoire vive propre à l'application, en Mo : la colonne « Mémoire » du Gestionnaire des tâches.
pub fn memory() -> f32 {
    let mut m = PROCESS_MEMORY_COUNTERS_EX2::default();
    let size = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
    let place = (&raw mut m).cast::<PROCESS_MEMORY_COUNTERS>();
    // SAFETY : la structure vit pendant l'appel et sa taille est exacte.
    if unsafe { GetProcessMemoryInfo(process(), place, size) }.is_ok() {
        return m.PrivateWorkingSetSize as f32 / 1_048_576.0;
    }
    // Avant Windows 10 22H2, seule la mémoire totale est connue.
    let mut m = PROCESS_MEMORY_COUNTERS::default();
    let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    // SAFETY : la structure vit pendant l'appel et sa taille est exacte.
    let ok = unsafe { GetProcessMemoryInfo(process(), &mut m, size) }.is_ok();
    if ok { m.WorkingSetSize as f32 / 1_048_576.0 } else { 0.0 }
}

/// Vrai si une seule autre fenêtre, opaque, recouvre entièrement la nôtre.
pub fn covered(own: HWND) -> bool {
    // SAFETY : une fenêtre fermée entre-temps rend une erreur, jamais un accès invalide.
    unsafe {
        let Some(mine) = bounds(own) else { return false };
        let mut at = own;
        for _ in 0..400 {
            let Ok(above) = wm::GetWindow(at, wm::GW_HWNDPREV) else { return false };
            at = above;
            if !wm::IsWindowVisible(at).as_bool() || wm::IsIconic(at).as_bool() {
                continue;
            }
            // Les surcouches transparentes (barres de jeu, enregistreurs) ne cachent rien.
            let style = wm::GetWindowLongW(at, wm::GWL_EXSTYLE) as u32;
            let clear = wm::WS_EX_LAYERED.0 | wm::WS_EX_TRANSPARENT.0 | wm::WS_EX_NOREDIRECTIONBITMAP.0;
            if style & clear != 0 || cloaked(at) {
                continue;
            }
            if bounds(at).is_some_and(|b| inside(mine, b)) {
                return true;
            }
        }
    }
    false
}

/// Un pixel de bord de fenêtre ne compte pas.
fn inside(a: RECT, b: RECT) -> bool {
    a.left >= b.left - 2 && a.top >= b.top - 2 && a.right <= b.right + 2 && a.bottom <= b.bottom + 2
}

/// # Safety
/// Aucune condition : une fenêtre disparue rend `None`.
unsafe fn bounds(w: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    let size = size_of::<RECT>() as u32;
    // SAFETY : la place donnée a la taille annoncée.
    unsafe { DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut r).cast(), size) }.ok()?;
    (r.right > r.left && r.bottom > r.top).then_some(r)
}

/// Fenêtre d'un autre bureau virtuel, ou application endormie.
///
/// # Safety
/// Aucune condition : une fenêtre disparue rend `false`.
unsafe fn cloaked(w: HWND) -> bool {
    let mut v = 0u32;
    // SAFETY : la place donnée a la taille annoncée.
    let r = unsafe { DwmGetWindowAttribute(w, DWMWA_CLOAKED, (&raw mut v).cast(), 4) };
    r.is_ok() && v != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_and_memory_are_measured() {
        let mut m = Meter::default();
        assert_eq!(m.read(0.0), None);
        let until = Instant::now() + std::time::Duration::from_millis(200);
        let mut n = 0u64;
        while Instant::now() < until {
            n = std::hint::black_box(n.wrapping_mul(31).wrapping_add(7));
        }
        let u = m.read(0.0).unwrap();
        // Un cœur plein, partagé entre tous ; aucun dessin.
        assert!(u.cpu * m.cores > 0.5 && u.cpu <= 1.0, "{u:?}");
        assert!(u.gpu < 0.05, "{u:?}");
        assert!(memory() > 1.0 && memory() < 2000.0);
        assert_eq!(m.read(60.0), None, "une mesure récente suffit");
    }

    #[test]
    fn covering_needs_the_whole_window() {
        let r = |left, top, right, bottom| RECT { left, top, right, bottom };
        let own = r(100, 100, 900, 700);
        assert!(inside(own, r(0, 0, 1920, 1080)) && inside(own, r(101, 100, 900, 699)));
        assert!(!inside(own, r(0, 0, 850, 1080)));
        assert!(!covered(HWND::default()));
    }
}
