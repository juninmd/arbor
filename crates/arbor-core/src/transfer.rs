//! Motor de cópia e exclusão de árvores: planeja a árvore uma vez e copia os arquivos em paralelo.
//!
//! Muitos arquivos pequenos são limitados pela latência por arquivo (open, create, rename), não pela
//! banda; várias threads sobrepõem essa espera. A ordem alterna entre pastas porque threads escrevendo na
//! mesma pasta disputam o lock dela.

use crate::ops::{cancelled_err, Ctx};
use rayon::prelude::*;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// Até aqui o arquivo vai numa chamada só do sistema (caminho rápido do kernel); acima, em blocos com progresso.
const SMALL: u64 = 8 << 20;

pub(crate) fn cancelled(cancel: &AtomicBool, pause: &AtomicBool) -> bool {
    while pause.load(Ordering::Relaxed) && !cancel.load(Ordering::Relaxed) {
        std::thread::sleep(std::time::Duration::from_millis(80));
    }
    cancel.load(Ordering::Relaxed)
}

#[derive(Default)]
struct Plan {
    dirs: Vec<PathBuf>,
    files: Vec<(PathBuf, PathBuf)>,
    links: Vec<(PathBuf, PathBuf)>,
}

fn plan(src: &Path, dst: &Path, plan: &mut Plan) -> io::Result<()> {
    let meta = fs::symlink_metadata(src)?;
    if meta.file_type().is_symlink() {
        plan.links.push((src.to_path_buf(), dst.to_path_buf()));
    } else if meta.is_dir() {
        plan.dirs.push(dst.to_path_buf());
        for entry in fs::read_dir(src)? {
            let entry = entry?;
            self::plan(&entry.path(), &dst.join(entry.file_name()), plan)?;
        }
    } else {
        plan.files.push((src.to_path_buf(), dst.to_path_buf()));
    }
    Ok(())
}

/// Alterna os arquivos entre as pastas de destino: vizinhos na fila vão para pastas diferentes.
type Job = (PathBuf, PathBuf);

fn interleave(files: Vec<Job>) -> Vec<Job> {
    let mut groups: Vec<(Option<PathBuf>, Vec<Job>)> = Vec::new();
    for f in files {
        let parent = f.1.parent().map(Path::to_path_buf);
        match groups.last_mut() {
            Some((p, v)) if *p == parent => v.push(f),
            _ => groups.push((parent, vec![f])),
        }
    }
    let mut iters: Vec<_> = groups.into_iter().map(|(_, v)| v.into_iter()).collect();
    let mut out = Vec::new();
    loop {
        let before = out.len();
        for it in &mut iters {
            out.extend(it.next());
        }
        if out.len() == before {
            return out;
        }
    }
}

pub(crate) fn copy_tree(src: &Path, dst: &Path, ctx: &mut Ctx) -> io::Result<()> {
    let (cancel, pause) = ctx.flags();
    if cancelled(&cancel, &pause) {
        return Err(cancelled_err());
    }
    let mut p = Plan::default();
    plan(src, dst, &mut p)?;
    for d in &p.dirs {
        fs::create_dir(d)?;
    }
    for (from, to) in &p.links {
        if copy_symlink(from, to).is_err() {
            // Sem permissão para recriar o link: copia o conteúdo para o qual ele aponta.
            if from.is_dir() {
                return Err(io::Error::other(format!("não consegui recriar o link {}", crate::ops::name(from))));
            }
            p.files.push((from.clone(), to.clone()));
        }
    }
    if p.files.len() == 1 {
        let (from, to) = &p.files[0];
        return copy_file(from, to, &cancel, &pause, &mut |n| ctx.advance(n, from));
    }
    let files = interleave(std::mem::take(&mut p.files));
    let failed = AtomicBool::new(false);
    let first_err: Mutex<Option<io::Error>> = Mutex::new(None);
    let shared = Mutex::new(ctx);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(workers())
        .thread_name(|i| format!("arbor-copy-{i}"))
        .build()
        .map_err(io::Error::other)?;
    pool.install(|| {
        files.par_iter().for_each(|(from, to)| {
            if failed.load(Ordering::Relaxed) {
                return;
            }
            let r = copy_file(from, to, &cancel, &pause, &mut |n| {
                if let Ok(mut c) = shared.lock() {
                    c.advance(n, from);
                }
            });
            if let Err(e) = r {
                failed.store(true, Ordering::Relaxed);
                let mut slot = first_err.lock().unwrap();
                if slot.is_none() {
                    *slot = Some(e);
                }
            }
        });
    });
    first_err.into_inner().unwrap().map_or(Ok(()), Err)
}

fn workers() -> usize {
    std::thread::available_parallelism().map_or(4, |n| n.get() * 2).clamp(4, 16)
}

#[cfg(unix)]
fn copy_symlink(src: &Path, dst: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(fs::read_link(src)?, dst)
}

#[cfg(windows)]
fn copy_symlink(src: &Path, dst: &Path) -> io::Result<()> {
    let target = fs::read_link(src)?;
    if src.is_dir() {
        std::os::windows::fs::symlink_dir(target, dst)
    } else {
        std::os::windows::fs::symlink_file(target, dst)
    }
}

#[cfg(not(any(unix, windows)))]
fn copy_symlink(_src: &Path, _dst: &Path) -> io::Result<()> {
    Err(io::Error::other("sem suporte a links"))
}

fn copy_file(src: &Path, dst: &Path, cancel: &AtomicBool, pause: &AtomicBool, advance: &mut dyn FnMut(u64)) -> io::Result<()> {
    let name = |p: &Path| crate::ops::name(p);
    let part = dst.with_file_name(format!(".{}.arbor-part", name(dst)));
    let result = (|| {
        let mut input = fs::File::open(src).map_err(|e| crate::lockers::explain(e, src))?;
        let meta = input.metadata()?;
        if cancelled(cancel, pause) {
            return Err(cancelled_err());
        }
        if meta.len() <= SMALL {
            // Uma chamada só: o kernel copia sem passar os dados pelo programa (copy_file_range, clonefile, CopyFileEx).
            drop(input);
            fs::copy(src, &part).map_err(|e| crate::lockers::explain(e, src))?;
            advance(meta.len().max(1));
            let out = fs::OpenOptions::new().write(true).open(&part)?;
            if out.metadata()?.len() != meta.len() {
                return Err(io::Error::other(format!("{}: tamanho diferente depois de copiar", name(src))));
            }
            if let Ok(modified) = meta.modified() {
                let _ = out.set_modified(modified);
            }
        } else {
            let mut output = fs::File::create(&part)?;
            let mut buf = vec![0u8; 1 << 20];
            let mut written = 0u64;
            loop {
                if cancelled(cancel, pause) {
                    return Err(cancelled_err());
                }
                let n = input.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                output.write_all(&buf[..n])?;
                written += n as u64;
                advance(n as u64);
            }
            output.sync_all()?;
            if written != meta.len() {
                return Err(io::Error::other(format!("{}: copiados {written} de {} bytes", name(src), meta.len())));
            }
            if let Ok(modified) = meta.modified() {
                let _ = output.set_modified(modified);
            }
            drop(output);
            fs::set_permissions(&part, meta.permissions())?;
        }
        if fs::symlink_metadata(dst).is_ok() {
            return Err(io::Error::new(io::ErrorKind::AlreadyExists, format!("{} já existe", name(dst))));
        }
        fs::rename(&part, dst)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result
}

/// Apaga a árvore (ou o arquivo) de vez: arquivos em paralelo, depois as pastas do fundo para cima.
/// Links são removidos como links; o destino deles nunca é visitado.
pub fn remove_tree(path: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_dir() {
        return fs::remove_file(path);
    }
    let mut dirs = vec![path.to_path_buf()];
    let mut files = Vec::new();
    let mut i = 0;
    while i < dirs.len() {
        for entry in fs::read_dir(&dirs[i])? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                dirs.push(entry.path());
            } else {
                files.push(entry.path());
            }
        }
        i += 1;
    }
    let pool = rayon::ThreadPoolBuilder::new().num_threads(workers()).build().map_err(io::Error::other)?;
    // O que falhar aqui (somente leitura, em uso) fica para o remove_dir_all do fim, que dá o erro de verdade.
    pool.install(|| files.par_iter().for_each(|f| drop(fs::remove_file(f))));
    for d in dirs.iter().rev() {
        let _ = fs::remove_dir(d);
    }
    if path.exists() {
        fs::remove_dir_all(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::{run, Conflict, Op};
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;

    fn tree(root: &Path, dirs: usize, per: usize) {
        for d in 0..dirs {
            let sub = root.join(format!("d{d}"));
            fs::create_dir_all(&sub).unwrap();
            for f in 0..per {
                fs::write(sub.join(format!("f{f}.txt")), format!("{d}-{f}")).unwrap();
            }
        }
    }

    #[test]
    fn copia_muitos_arquivos_com_conteudo_igual() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("src");
        tree(&src, 6, 25);
        fs::write(src.join("grande.bin"), vec![3u8; 9 << 20]).unwrap();
        let dest = d.path().join("dest");
        fs::create_dir(&dest).unwrap();
        let mut ctx = Ctx::new(Arc::new(AtomicBool::new(false)), |_, _, _| {});
        run(Op::Copy { sources: vec![src.clone()], dest: dest.clone(), conflict: Conflict::KeepBoth }, &mut ctx).unwrap();
        for dd in 0..6 {
            for f in 0..25 {
                assert_eq!(fs::read_to_string(dest.join(format!("src/d{dd}/f{f}.txt"))).unwrap(), format!("{dd}-{f}"));
            }
        }
        assert_eq!(fs::metadata(dest.join("src/grande.bin")).unwrap().len(), 9 << 20);
        let leftovers = walk(&dest).into_iter().filter(|p| p.to_string_lossy().ends_with(".arbor-part")).count();
        assert_eq!(leftovers, 0);
    }

    #[test]
    fn cancelar_nao_deixa_arquivo_pela_metade() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("src");
        tree(&src, 4, 50);
        let cancel = Arc::new(AtomicBool::new(true));
        let mut ctx = Ctx::new(cancel, |_, _, _| {});
        let r = copy_tree(&src, &d.path().join("out"), &mut ctx);
        assert_eq!(r.unwrap_err().kind(), io::ErrorKind::Interrupted);
        assert!(!d.path().join("out").exists());
    }

    #[test]
    fn alterna_pastas_na_fila() {
        let f = |d: &str, n: &str| (PathBuf::from("s").join(n), PathBuf::from(d).join(n));
        let out = interleave(vec![f("a", "1"), f("a", "2"), f("b", "3"), f("b", "4")]);
        let parents: Vec<_> = out.iter().map(|(_, to)| to.parent().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(parents, ["a", "b", "a", "b"]);
    }

    #[test]
    fn apaga_arvore_com_links_sem_seguir() {
        let d = tempfile::tempdir().unwrap();
        let keep = d.path().join("keep");
        fs::create_dir(&keep).unwrap();
        fs::write(keep.join("x"), "x").unwrap();
        let t = d.path().join("t");
        tree(&t, 3, 10);
        #[cfg(unix)]
        std::os::unix::fs::symlink(&keep, t.join("d0/link")).unwrap();
        remove_tree(&t).unwrap();
        assert!(!t.exists());
        assert!(keep.join("x").exists(), "o alvo do link não pode ser apagado");
    }

    fn walk(p: &Path) -> Vec<PathBuf> {
        let mut out = vec![];
        for e in fs::read_dir(p).unwrap().flatten() {
            out.push(e.path());
            if e.file_type().unwrap().is_dir() {
                out.extend(walk(&e.path()));
            }
        }
        out
    }
}
