//! Scènes disponibles, scène montrée, et leurs modifications enregistrées toutes seules.

use crate::app::App;
use m36_core::config::VisualLook;
use m36_core::library::organize::sanitize;
use m36_visuals::deal::Among;
use m36_visuals::engine::rules::{Director, Rota};
use m36_visuals::engine::scene::{self, Layer, Mirror, Scene};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Réglages communs à toutes les scènes, rangés avec ceux des visualiseurs.
pub const LOOK: &str = "scene";

pub struct Stages {
    pub all: Vec<Arc<Scene>>,
    /// Fichier de chaque scène de l'utilisateur.
    files: HashMap<String, PathBuf>,
    dir: PathBuf,
    /// Le visualiseur choisi, vu comme une scène d'une couche.
    single: Arc<Scene>,
    director: Director,
    /// Scène choisie par la musique.
    chosen: Option<String>,
    /// Variante du moment, pour l'animation dont elles alternent.
    rota: Rota,
    dirty: Option<(String, Instant)>,
    pub errors: Vec<String>,
}

impl Stages {
    pub fn load(dir: PathBuf) -> Self {
        let mut all: Vec<Arc<Scene>> = scene::builtin().into_iter().map(Arc::new).collect();
        let (own, errors) = scene::load_dir(&dir);
        let mut files = HashMap::new();
        for (path, s) in own {
            files.insert(s.name.clone(), path);
            match all.iter_mut().find(|x| x.name == s.name) {
                Some(x) => *x = Arc::new(s),
                None => all.push(Arc::new(s)),
            }
        }
        Self {
            all,
            files,
            dir,
            single: Arc::default(),
            director: Director::default(),
            chosen: None,
            rota: Rota::default(),
            dirty: None,
            errors,
        }
    }

    pub fn get(&self, name: &str) -> Option<&Arc<Scene>> {
        self.all.iter().find(|s| s.name == name)
    }

    pub fn is_custom(&self, name: &str) -> bool {
        self.files.contains_key(name)
    }

    /// Nom libre : « Ma scène », « Ma scène 2 »…
    fn free_name(&self, base: &str) -> String {
        (1..)
            .map(|i| if i == 1 { base.to_string() } else { format!("{base} {i}") })
            .find(|n| self.get(n).is_none())
            .unwrap_or_default()
    }

    fn touch(&mut self, name: &str) {
        if let Some((old, _)) = &self.dirty
            && old != name
        {
            self.flush();
        }
        let file = self.dir.join(format!("{}.ron", sanitize(name)));
        self.files.entry(name.into()).or_insert(file);
        self.dirty = Some((name.into(), Instant::now()));
    }

    /// Écrit la scène modifiée.
    pub fn flush(&mut self) {
        let Some((name, _)) = self.dirty.take() else { return };
        let (Some(s), Some(path)) = (self.get(&name), self.files.get(&name)) else { return };
        let r = s.write().and_then(|text| {
            std::fs::create_dir_all(&self.dir)
                .and_then(|_| std::fs::write(path, text))
                .map_err(|e| e.to_string())
        });
        if let Err(e) = r {
            self.errors.push(format!("Scène « {name} » non enregistrée : {e}"));
        }
    }

    /// Écrit une fois les curseurs relâchés depuis un moment.
    pub fn save_when_idle(&mut self) {
        if self.dirty.as_ref().is_some_and(|d| d.1.elapsed() > Duration::from_millis(900)) {
            self.flush();
        }
    }

    pub fn add(&mut self, mut s: Scene) -> String {
        s.name = self.free_name(&s.name);
        let name = s.name.clone();
        self.all.push(Arc::new(s));
        self.touch(&name);
        name
    }

    /// Retire la version de l'utilisateur. Une scène fournie retrouve son origine.
    pub fn forget(&mut self, name: &str) {
        self.dirty = self.dirty.take().filter(|d| d.0 != name);
        if let Some(p) = self.files.remove(name)
            && p.exists()
            && let Err(e) = std::fs::remove_file(&p)
        {
            self.errors.push(format!("{} : {e}", p.display()));
        }
        let original = scene::builtin().into_iter().find(|s| s.name == name).map(Arc::new);
        match (original, self.all.iter().position(|s| s.name == name)) {
            (Some(o), Some(i)) => self.all[i] = o,
            (None, Some(i)) => {
                self.all.remove(i);
            }
            _ => {}
        }
    }

    fn change(&mut self, name: &str, f: impl FnOnce(&mut Scene)) {
        if let Some(s) = self.all.iter_mut().find(|s| s.name == name) {
            f(Arc::make_mut(s));
            self.touch(name);
        }
    }
}

/// Un visualiseur seul, avec ses réglages.
fn single_layer(id: &str, look: &VisualLook, variant: usize) -> Layer {
    Layer {
        variant,
        mirror: Mirror::ALL.get(look.mirror).map_or(Mirror::None, |m| m.0),
        invert: look.invert,
        ..Layer::new(id)
    }
}

impl App {
    /// Nom de la scène à l'écran, `None` si c'est un visualiseur simple.
    pub fn scene_name(&self) -> Option<&str> {
        let ui = &self.config.ui;
        if ui.scene_auto { self.vue.stages.chosen.as_deref() } else { ui.scene.as_deref() }
            .filter(|n| self.vue.stages.get(n).is_some())
    }

    pub fn scene(&self) -> Option<Arc<Scene>> {
        self.scene_name().and_then(|n| self.vue.stages.get(n)).cloned()
    }

    /// Choix automatique : à appeler une fois par image quand la vue est affichée.
    pub fn direct(&mut self) {
        self.alternate();
        if !self.config.ui.scene_auto || (self.held() && self.vue.stages.chosen.is_some()) {
            return;
        }
        let dt = self.dt * self.flow();
        let v = &mut self.vue;
        let s = &mut v.stages;
        let name = s.director.choose(&s.all, &v.sound.frame, v.map.as_deref(), &v.moment, dt);
        if name != s.chosen.as_deref() {
            s.chosen = name.map(String::from);
        }
    }

    /// La scène à dessiner. `forced` : ce visualiseur seul, quoi que dise le réglage.
    pub fn staged(&mut self, forced: Option<&str>) -> Arc<Scene> {
        if forced.is_none()
            && let Some(s) = self.scene()
        {
            return s;
        }
        let id = forced.unwrap_or(&self.config.ui.visual).to_string();
        let look = self.look(&id);
        let layer = single_layer(&id, &look, self.variant_now(&id));
        // En automatique, une autre variante est une autre scène : elle arrive en fondu.
        let turn = if look.auto { format!(" {}", layer.variant) } else { String::new() };
        let single = &mut self.vue.stages.single;
        // Deux tirets : aucun fichier de scène ne peut porter ce nom par accident.
        let name = format!("--{id}{turn}");
        if single.layers.first() != Some(&layer) || single.name != name {
            *single = Arc::new(Scene { name, layers: vec![layer], ..Default::default() });
        }
        single.clone()
    }

    /// En automatique, la variante change avec les passages du morceau.
    fn alternate(&mut self) {
        let id = self.config.ui.visual.clone();
        if self.scene_name().is_some() || !self.look(&id).auto {
            return;
        }
        let (among, beat) = (self.among(&id), (self.dt * self.flow(), self.held()));
        let v = &mut self.vue;
        v.stages.rota.step(&id, among, &v.sound.frame, v.map.as_deref(), &v.moment, beat);
    }

    /// Variante à l'écran : celle de l'auditeur, ou celle du moment.
    pub fn variant_now(&self, id: &str) -> usize {
        let look = self.look(id);
        let turn = self.vue.stages.rota.of(id).filter(|_| look.auto);
        turn.unwrap_or(look.variant)
    }

    /// Vrai si l'animation choisit seule ses effets : la première variante est alors ce choix.
    pub fn varies(&self, id: &str) -> bool {
        self.engine.find(id).is_some_and(|i| self.engine.visuals[i].varies())
    }

    /// Effets cochés d'office, puis ceux que l'auditeur a cochés, pour le choix automatique.
    pub fn usual(&self, id: &str) -> Among {
        self.engine.find(id).map_or(0, |i| self.engine.visuals[i].usual())
    }

    pub fn among(&self, id: &str) -> Among {
        crate::words::ticks(&self.look(id), self.usual(id))
    }

    pub fn choose_scene(&mut self, name: Option<String>) {
        self.config.ui.scene_auto = false;
        self.config.ui.scene = name;
    }

    /// Scène suivante, dans l'ordre du menu : simple, puis chacune.
    pub fn next_scene(&mut self) {
        let names: Vec<_> = self.vue.stages.all.iter().map(|s| s.name.clone()).collect();
        let at = self.scene_name().and_then(|n| names.iter().position(|x| x == n));
        let next = at.map_or(0, |i| i + 1);
        let name = names.get(next).cloned();
        self.hint(name.as_ref().map_or("Animation simple".into(), |n| format!("Scène : {n}")));
        self.choose_scene(name);
    }

    /// Modifie la scène à l'écran. Un visualiseur simple devient d'abord une scène.
    pub fn edit_scene(&mut self, f: impl FnOnce(&mut Scene)) {
        let name = match self.scene_name() {
            Some(n) => n.to_string(),
            None => {
                let mut s = (*self.staged(None)).clone();
                (s.name, s.crossfade) = ("Ma scène".into(), 1.0);
                self.vue.stages.add(s)
            }
        };
        self.vue.stages.change(&name, f);
        self.choose_scene(Some(name));
    }

    pub fn copy_scene(&mut self) {
        let mut s = (*self.staged(None)).clone();
        s.family = m36_visuals::Family::Own;
        s.name = if s.name.starts_with("--") { "Ma scène".into() } else { format!("{} (copie)", s.name) };
        let name = self.vue.stages.add(s);
        self.info(format!("Scène « {name} » enregistrée"));
        self.choose_scene(Some(name));
    }

    pub fn toggle_layer(&mut self, i: usize) {
        if self.scene().is_some_and(|s| i < s.layers.len()) {
            self.edit_scene(|s| s.layers[i].mute ^= true);
        }
    }

    /// Variante suivante ou précédente : du visualiseur, ou de la première couche.
    pub fn step_variant(&mut self, step: isize) {
        let stage = self.staged(None);
        let Some(first) = stage.layers.first() else { return };
        let names = self.variants_of(&first.animation);
        if names.is_empty() {
            return;
        }
        let count = names.len() as isize;
        let mut next = (first.variant as isize + step).rem_euclid(count) as usize;
        // Un nom vide est la place d'une variante retirée.
        while names[next].is_empty() {
            next = (next as isize + step.signum()).rem_euclid(count) as usize;
        }
        self.set_variant(next);
        self.hint(names[next]);
    }

    pub fn set_variant(&mut self, i: usize) {
        if self.scene().is_some() {
            self.edit_scene(|s| s.layers[0].variant = i);
        } else {
            self.change_look(|l| (l.variant, l.auto) = (i, false));
        }
    }

    /// Réglages d'apparence de ce qui est à l'écran : la scène entière, ou le visualiseur.
    pub fn look_id(&self) -> &str {
        if self.scene_name().is_some() { LOOK } else { &self.config.ui.visual }
    }

    pub fn change_look(&mut self, f: impl FnOnce(&mut VisualLook)) {
        let id = self.look_id().to_string();
        let mut l = self.look(&id);
        f(&mut l);
        self.config.ui.looks.insert(id, l);
    }

    pub fn variants_of(&self, id: &str) -> &'static [&'static str] {
        self.engine.find(id).map_or(&[], |i| self.engine.visuals[i].variants())
    }

    pub fn name_of(&self, id: &str) -> &'static str {
        self.engine.find(id).map_or("?", |i| self.engine.visuals[i].info().name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenes_are_saved_then_restored() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("scenes");
        let mut s = Stages::load(dir.clone());
        let given = s.all.len();
        assert!(given >= 12 && s.errors.is_empty());
        // Une scène fournie, modifiée : la version de l'utilisateur la remplace.
        s.change("Aurore", |x| x.layers[0].opacity = 0.25);
        let own =
            s.add(Scene { name: "Aurore".into(), layers: vec![Layer::new("ondes")], ..Default::default() });
        assert_eq!(own, "Aurore 2");
        s.flush();
        let mut again = Stages::load(dir.clone());
        assert_eq!(again.all.len(), given + 1);
        assert_eq!(again.get("Aurore").unwrap().layers[0].opacity, 0.25);
        assert!(again.is_custom("Aurore") && !again.is_custom("Cristal"));
        again.forget("Aurore");
        again.forget("Aurore 2");
        assert_eq!(again.get("Aurore").unwrap().layers[0].opacity, 1.0);
        assert_eq!((again.all.len(), std::fs::read_dir(dir).unwrap().count()), (given, 0));
        assert!(again.errors.is_empty());
    }

    /// Un curseur déplacé n'écrit pas à chaque image.
    #[test]
    fn writing_waits_for_the_end_of_a_gesture() {
        let d = tempfile::tempdir().unwrap();
        let mut s = Stages::load(d.path().into());
        s.change("Cristal", |x| x.glow = 0.9);
        s.save_when_idle();
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 0);
        // Passer à une autre scène enregistre la première.
        s.change("Aurore", |x| x.glow = 0.9);
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 1);
    }
}
