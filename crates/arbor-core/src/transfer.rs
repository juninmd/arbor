//! Motor de cópia e exclusão de árvores: planeja a árvore uma vez e copia os arquivos em paralelo.
//!
//! Muitos arquivos pequenos são limitados pela latência por arquivo (open, create, rename), não pela
//! banda; várias threads sobrepõem essa espera. A ordem alterna entre pastas porque threads escrevendo na
//! mesma pasta disputam o lock dela.

use crate::journal::{self, Journal};
use crate::limiter::Limiter;
use crate::ops::{cancelled_err, Ctx};
use rayon::prelude::*;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// Ajustes de uma cópia (vêm das configurações do app).
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// Depois de copiar, relê origem e cópia e compara byte a byte antes de dar o nome final.
    pub verify: bool,
    /// Teto da velocidade total, em bytes por segundo.
    pub limit_bps: Option<u64>,
    /// Pasta dos diários que permitem retomar uma cópia grande depois de uma queda.
    pub journal_dir: Option<PathBuf>,
}

struct Env<'a> {
    cancel: &'a AtomicBool,
    pause: &'a AtomicBool,
    verify: bool,
    limiter: Option<Limiter>,
}

/// Até aqui o arquivo vai numa chamada só do sistema (caminho rápido do kernel); acima, em blocos com progresso.
const SMALL: u64 = 8 << 20;

pub(crate) fn cancelled(cancel: &AtomicBool, pause: &AtomicBool) -> bool {
    while pause.load(Ordering::Relaxed) && !cancel.load(Ordering::Relaxed) {
        std::thread::sleep(std::time::Duration::from_millis(80));
    }
    cancel.load(Ordering::Relaxed)
}

type Job = (usize, PathBuf, PathBuf);

#[derive(Default)]
struct Plan {
    dirs: Vec<PathBuf>,
    files: Vec<(PathBuf, PathBuf)>,
    links: Vec<(PathBuf, PathBuf)>,
    biggest: u64,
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
        plan.biggest = plan.biggest.max(meta.len());
        plan.files.push((src.to_path_buf(), dst.to_path_buf()));
    }
    Ok(())
}

/// Alterna os arquivos entre as pastas de destino: vizinhos na fila vão para pastas diferentes.
fn interleave(files: Vec<Job>) -> Vec<Job> {
    let mut groups: Vec<(Option<PathBuf>, Vec<Job>)> = Vec::new();
    for f in files {
        let parent = f.2.parent().map(Path::to_path_buf);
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
    let big = p.files.len() >= journal::MIN_FILES || p.biggest >= journal::MIN_BYTES;
    let journal = ctx.opts.journal_dir.as_deref().filter(|_| big).and_then(|d| Journal::create(d, &p.dirs, &p.files).ok());
    let jobs = p.files.into_iter().enumerate().map(|(i, (a, b))| (i, a, b)).collect();
    run_files(jobs, journal, ctx)
}

/// Retoma uma cópia interrompida: o que já chegou ao destino fica, o resto é copiado com as mesmas decisões.
/// Devolve quantos arquivos foram copiados agora.
pub fn resume(journal_file: &Path, ctx: &mut Ctx) -> io::Result<usize> {
    let pending = journal::read(journal_file)?;
    for d in &pending.dirs {
        fs::create_dir_all(d)?;
    }
    let mut jobs = Vec::new();
    for (i, (from, to)) in pending.files.iter().enumerate() {
        let part = to.with_file_name(format!(".{}.arbor-part", crate::ops::name(to)));
        let _ = fs::remove_file(part);
        // O arquivo só ganha o nome final depois de copiado inteiro: se existe, terminou.
        if pending.done.contains(&i) || fs::symlink_metadata(to).is_ok() {
            continue;
        }
        if let Some(dir) = to.parent() {
            fs::create_dir_all(dir)?;
        }
        jobs.push((jobs.len(), from.clone(), to.clone()));
    }
    ctx.total = jobs.iter().map(|(_, from, _)| fs::metadata(from).map_or(0, |m| m.len())).sum();
    let n = jobs.len();
    let fresh = ctx.opts.journal_dir.as_deref().and_then(|d| {
        let files: Vec<_> = jobs.iter().map(|(_, a, b)| (a.clone(), b.clone())).collect();
        Journal::create(d, &[], &files).ok()
    });
    let _ = fs::remove_file(&pending.path);
    run_files(jobs, fresh, ctx)?;
    Ok(n)
}

/// Copia os arquivos em paralelo e fecha o diário, qualquer que seja o resultado (só uma queda o deixa para trás).
fn run_files(jobs: Vec<Job>, journal: Option<Journal>, ctx: &mut Ctx) -> io::Result<()> {
    let (cancel, pause) = ctx.flags();
    let env = Env { cancel: &cancel, pause: &pause, verify: ctx.opts.verify, limiter: ctx.opts.limit_bps.map(Limiter::new) };
    let journal = Mutex::new(journal);
    let done = |i: usize| {
        if let Some(j) = journal.lock().unwrap().as_mut() {
            j.mark_done(i);
        }
    };
    let result = if jobs.len() == 1 {
        let (i, from, to) = &jobs[0];
        copy_file(from, to, &env, &mut |n| ctx.advance(n, from)).map(|()| done(*i))
    } else {
        let failed = AtomicBool::new(false);
        let first_err: Mutex<Option<io::Error>> = Mutex::new(None);
        let shared = Mutex::new(ctx);
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(workers())
            .thread_name(|i| format!("arbor-copy-{i}"))
            .build()
            .map_err(io::Error::other)?;
        pool.install(|| {
            interleave(jobs).par_iter().for_each(|(i, from, to)| {
                if failed.load(Ordering::Relaxed) {
                    return;
                }
                let r = copy_file(from, to, &env, &mut |n| {
                    if let Ok(mut c) = shared.lock() {
                        c.advance(n, from);
                    }
                });
                match r {
                    Ok(()) => done(*i),
                    Err(e) => {
                        failed.store(true, Ordering::Relaxed);
                        let mut slot = first_err.lock().unwrap();
                        if slot.is_none() {
                            *slot = Some(e);
                        }
                    }
                }
            });
        });
        first_err.into_inner().unwrap().map_or(Ok(()), Err)
    };
    if let Some(j) = journal.into_inner().unwrap() {
        j.finish();
    }
    result
}

fn workers() -> usize {
    std::thread::available_parallelism().map_or(4, |n| n.get() * 2).clamp(4, 16)
}

#[cfg(unix)]
fn copy_symlink(src: &Path, dst: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(fs::read_link(src)?, dst)
}

/// `read_link` devolve o alvo de uma junção como `\\?\C:\...`, que não serve de alvo para outra.
#[cfg(windows)]
fn plain(target: &Path) -> PathBuf {
    match target.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => target.to_path_buf(),
    }
}

#[cfg(windows)]
fn copy_symlink(src: &Path, dst: &Path) -> io::Result<()> {
    let target = fs::read_link(src)?;
    if src.is_dir() {
        // Link de pasta exige administrador ou modo de desenvolvedor; a junção não, mas só guarda caminho absoluto.
        std::os::windows::fs::symlink_dir(&target, dst)
            .or_else(|_| junction::create(plain(&dst.parent().unwrap_or(dst).join(&target)), dst))
    } else {
        std::os::windows::fs::symlink_file(target, dst)
    }
}

#[cfg(not(any(unix, windows)))]
fn copy_symlink(_src: &Path, _dst: &Path) -> io::Result<()> {
    Err(io::Error::other("sem suporte a links"))
}

fn copy_file(src: &Path, dst: &Path, env: &Env, advance: &mut dyn FnMut(u64)) -> io::Result<()> {
    let name = |p: &Path| crate::ops::name(p);
    let part = dst.with_file_name(format!(".{}.arbor-part", name(dst)));
    let throttle = |n: u64| {
        if let Some(l) = &env.limiter {
            l.throttle(n);
        }
    };
    let result = (|| {
        let mut input = fs::File::open(src).map_err(|e| crate::lockers::explain(e, src))?;
        let meta = input.metadata()?;
        if cancelled(env.cancel, env.pause) {
            return Err(cancelled_err());
        }
        // Remove sobra antiga sem seguir link; create_new garante que um link criado na corrida não seja seguido.
        let _ = fs::remove_file(&part);
        let mut output = fs::OpenOptions::new().write(true).create_new(true).open(&part)?;
        if meta.len() <= SMALL {
            // O `io::copy` entre arquivos usa copy_file_range/clonefile quando o sistema oferece.
            let written = io::copy(&mut input, &mut output)?;
            throttle(meta.len());
            advance(meta.len().max(1));
            if written != meta.len() || output.metadata()?.len() != meta.len() {
                return Err(io::Error::other(format!("{}: tamanho diferente depois de copiar", name(src))));
            }
            if let Ok(modified) = meta.modified() {
                let _ = output.set_modified(modified);
            }
        } else {
            let mut buf = vec![0u8; 1 << 20];
            let mut written = 0u64;
            loop {
                if cancelled(env.cancel, env.pause) {
                    return Err(cancelled_err());
                }
                let n = input.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                output.write_all(&buf[..n])?;
                written += n as u64;
                throttle(n as u64);
                advance(n as u64);
            }
            output.sync_all()?;
            if written != meta.len() {
                return Err(io::Error::other(format!("{}: copiados {written} de {} bytes", name(src), meta.len())));
            }
            if let Ok(modified) = meta.modified() {
                let _ = output.set_modified(modified);
            }
        }
        fs::set_permissions(&part, meta.permissions())?;
        drop(output);
        if env.verify && !same_content(src, &part, env)? {
            return Err(io::Error::other(format!("{}: a cópia não confere com o original", name(src))));
        }
        if fs::symlink_metadata(dst).is_ok() {
            return Err(io::Error::new(io::ErrorKind::AlreadyExists, crate::msg::f("{} já existe", &[&name(dst)])));
        }
        fs::rename(&part, dst)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result
}

/// Compara dois arquivos byte a byte, sem carregar nenhum inteiro.
fn same_content(a: &Path, b: &Path, env: &Env) -> io::Result<bool> {
    let (mut fa, mut fb) = (fs::File::open(a)?, fs::File::open(b)?);
    if fa.metadata()?.len() != fb.metadata()?.len() {
        return Ok(false);
    }
    let (mut ba, mut bb) = (vec![0u8; 256 << 10], vec![0u8; 256 << 10]);
    loop {
        if cancelled(env.cancel, env.pause) {
            return Err(cancelled_err());
        }
        let n = fa.read(&mut ba)?;
        if n == 0 {
            return Ok(true);
        }
        fb.read_exact(&mut bb[..n])?;
        if ba[..n] != bb[..n] {
            return Ok(false);
        }
    }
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

    #[cfg(windows)]
    #[test]
    fn folder_with_a_junction_copies_without_admin() {
        let d = tempfile::tempdir().unwrap();
        let (real, src) = (d.path().join("real"), d.path().join("src"));
        fs::create_dir(&real).unwrap();
        fs::create_dir(&src).unwrap();
        fs::write(real.join("a.txt"), "a").unwrap();
        junction::create(&real, src.join("link")).unwrap();
        copy_tree(&src, &d.path().join("dst"), &mut ctx_with(Options::default())).unwrap();
        assert_eq!(fs::read_to_string(d.path().join("dst/link/a.txt")).unwrap(), "a");
        assert!(fs::symlink_metadata(d.path().join("dst/link")).unwrap().file_type().is_symlink(), "continua um link");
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

    #[cfg(unix)]
    #[test]
    fn parte_pre_existente_como_link_nao_sobrescreve_o_alvo() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("origem.txt");
        let dst = d.path().join("destino.txt");
        let victim = d.path().join("vitima.txt");
        fs::write(&src, "conteudo novo").unwrap();
        fs::write(&victim, "nao me toque").unwrap();
        let part = dst.with_file_name(format!(".{}.arbor-part", crate::ops::name(&dst)));
        std::os::unix::fs::symlink(&victim, &part).unwrap();
        let mut ctx = Ctx::new(Arc::new(AtomicBool::new(false)), |_, _, _| {});
        copy_tree(&src, &dst, &mut ctx).unwrap();
        assert_eq!(fs::read_to_string(&victim).unwrap(), "nao me toque");
        assert_eq!(fs::read_to_string(&dst).unwrap(), "conteudo novo");
        assert!(!fs::symlink_metadata(&dst).unwrap().file_type().is_symlink());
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
        let f = |d: &str, n: &str| (0, PathBuf::from("s").join(n), PathBuf::from(d).join(n));
        let out = interleave(vec![f("a", "1"), f("a", "2"), f("b", "3"), f("b", "4")]);
        let parents: Vec<_> = out.iter().map(|(_, _, to)| to.parent().unwrap().to_string_lossy().into_owned()).collect();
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

    fn ctx_with(opts: Options) -> Ctx<'static> {
        let mut c = Ctx::new(Arc::new(AtomicBool::new(false)), |_, _, _| {});
        c.opts = opts;
        c
    }

    #[test]
    fn copia_grande_com_diario_e_verificacao_nao_deixa_diario() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("src");
        tree(&src, 4, 20);
        let jdir = d.path().join("jobs");
        let mut ctx = ctx_with(Options { verify: true, limit_bps: None, journal_dir: Some(jdir.clone()) });
        copy_tree(&src, &d.path().join("out"), &mut ctx).unwrap();
        assert_eq!(fs::read_to_string(d.path().join("out/d3/f19.txt")).unwrap(), "3-19");
        assert!(journal::interrupted(&jdir).is_empty());
    }

    #[test]
    fn retoma_so_o_que_falta() {
        let d = tempfile::tempdir().unwrap();
        let (src, out, jdir) = (d.path().join("src"), d.path().join("out"), d.path().join("jobs"));
        tree(&src, 1, 4);
        fs::create_dir(&out).unwrap();
        let files: Vec<_> = (0..4).map(|i| (src.join(format!("d0/f{i}.txt")), out.join(format!("f{i}.txt")))).collect();
        // A queda aconteceu depois do arquivo 0; um .arbor-part do 1 ficou pela metade.
        let mut j = Journal::create(&jdir, std::slice::from_ref(&out), &files).unwrap();
        fs::copy(&files[0].0, &files[0].1).unwrap();
        j.mark_done(0);
        drop(j);
        fs::write(out.join(".f1.txt.arbor-part"), "meio").unwrap();
        let pending = journal::interrupted(&jdir);
        assert_eq!((pending.len(), pending[0].remaining()), (1, 3));
        let mut ctx = ctx_with(Options::default());
        assert_eq!(resume(&pending[0].path, &mut ctx).unwrap(), 3);
        for i in 0..4 {
            assert_eq!(fs::read_to_string(out.join(format!("f{i}.txt"))).unwrap(), format!("0-{i}"));
        }
        assert!(!out.join(".f1.txt.arbor-part").exists());
        assert!(journal::interrupted(&jdir).is_empty());
    }

    #[test]
    fn limite_de_velocidade_atrasa_a_copia() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("a.bin"), vec![1u8; 200_000]).unwrap();
        let mut ctx = ctx_with(Options { limit_bps: Some(400_000), ..Options::default() });
        let t = std::time::Instant::now();
        copy_tree(&d.path().join("a.bin"), &d.path().join("b.bin"), &mut ctx).unwrap();
        assert!(t.elapsed() >= std::time::Duration::from_millis(450), "{:?}", t.elapsed());
    }
}
