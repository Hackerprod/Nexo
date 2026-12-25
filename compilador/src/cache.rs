//! Lo ya compilado de un programa grande, para no repetirlo.
//!
//! Cada archivo se llama como la huella de todo lo que decide lo que lleva: el texto del `.c`, el compilador, sus
//! opciones y la versión de Nexo. No hay nada que invalidar: si algo cambia, un trait, una promesa, un valor por
//! defecto, un tipo de otro archivo o el destino, cambia el `.c` o cambian las opciones, y se busca otro nombre.
//! `NEXO_CACHE` dice en qué carpeta, y `NEXO_CACHE=no` la quita.
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Al pasar de esto se borra lo que hace más que no se usa, hasta quedar en tres cuartos.
const MOST: u64 = 1 << 30;

pub struct Cache(Option<PathBuf>);

impl Cache {
    /// La carpeta.
    pub fn folder(&self) -> Option<&Path> { self.0.as_deref() }
    pub fn open(chosen: Option<PathBuf>) -> Cache {
        let var = |n: &str| std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from);
        let dir = match chosen.or_else(|| var("NEXO_CACHE")) {
            Some(d) if d.as_os_str() == "no" => None,
            Some(d) => Some(d),
            None if cfg!(windows) => var("LOCALAPPDATA").map(|d| d.join("nexo").join("cache")),
            None if cfg!(target_os = "macos") => var("HOME").map(|d| d.join("Library/Caches/nexo")),
            None => var("XDG_CACHE_HOME").or_else(|| var("HOME").map(|d| d.join(".cache"))).map(|d| d.join("nexo")),
        };
        // Sin sitio donde guardar se compila todo, y ya está.
        Cache(dir.filter(|d| std::fs::create_dir_all(d).is_ok()).and_then(|d| std::path::absolute(d).ok()))
    }
    fn path(&self, key: &str) -> Option<PathBuf> { self.0.as_ref().map(|d| d.join(format!("{key}.o"))) }
    /// Lo guardado con esa huella. Queda como recién usado.
    pub fn get(&self, key: &str) -> Option<PathBuf> {
        let path = self.path(key)?;
        let file = std::fs::File::options().append(true).open(&path).ok()?;
        if file.metadata().ok()?.len() == 0 { return None; }
        let _ = file.set_modified(SystemTime::now());
        Some(path)
    }
    /// Guarda un archivo entero o nada, aunque haya otro Nexo haciendo lo mismo.
    pub fn put(&self, key: &str, made: &Path) {
        let Some(path) = self.path(key) else { return };
        let temp = path.with_extension(format!("{}.tmp", std::process::id()));
        if std::fs::copy(made, &temp).is_err() || std::fs::rename(&temp, &path).is_err() { let _ = std::fs::remove_file(&temp); }
    }
    pub fn forget(&self, key: &str) { if let Some(p) = self.path(key) { let _ = std::fs::remove_file(p); } }
    /// Quita lo más viejo si ocupa demasiado.
    pub fn trim(&self) { if let Some(d) = &self.0 { trim(d, MOST); } }
}

fn trim(dir: &Path, most: u64) {
    let Ok(list) = std::fs::read_dir(dir) else { return };
    let ours = |p: &Path| p.extension().is_some_and(|e| e == "o" || e == "tmp");
    let mut files: Vec<_> = list.flatten().filter(|e| ours(&e.path())).filter_map(|e| { let m = e.metadata().ok()?; Some((m.modified().ok()?, m.len(), e.path())) }).collect();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    if total <= most { return; }
    files.sort();
    for (_, size, path) in files {
        if total <= most / 4 * 3 { return; }
        if std::fs::remove_file(path).is_ok() { total -= size; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_oldest_goes_first() {
        let dir = std::env::temp_dir().join(format!("nexo-cache-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cache = Cache(Some(dir.clone()));
        let made = dir.join("hecho");
        std::fs::write(&made, [7; 100]).unwrap();
        for (i, k) in ["a", "b", "c", "d"].iter().enumerate() {
            cache.put(k, &made);
            std::fs::File::options().append(true).open(cache.path(k).unwrap()).unwrap().set_modified(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(i as u64 + 1)).unwrap();
        }
        // `a` se acaba de usar: la más vieja es ahora `b`.
        assert!(cache.get("a").is_some() && cache.get("z").is_none());
        trim(&dir, 400);
        assert!(["a", "b", "c", "d"].iter().all(|k| cache.path(k).unwrap().exists()));
        trim(&dir, 399);
        assert_eq!(["a", "b", "c", "d"].map(|k| cache.path(k).unwrap().exists()), [true, false, false, true]);
        assert!(made.exists(), "solo borra lo suyo");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
