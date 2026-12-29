//! Operações de arquivo em segundo plano (copiar, mover, lixeira, renomear, nova pasta) e o desfazer.
//!
//! A cópia é feita num arquivo temporário `.nome.arbor-part`, conferida pelo tamanho e só então renomeada
//! para o nome final: uma falha ou cancelamento nunca deixa um arquivo pela metade com o nome certo.

use futures_channel::mpsc;
use futures_core::Stream;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;

/// O que fazer quando já existe um item com o mesmo nome no destino.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Conflict {
    /// Cria "nome (2).ext" ao lado (o padrão, nunca perde nada).
    #[default]
    KeepBoth,
    /// Manda o item que já existe para a lixeira e põe o novo no lugar.
    Replace,
    /// Deixa o que já existe e não copia/move esse item.
    Skip,
}

#[derive(Debug, Clone)]
pub enum Op {
    Copy {
        sources: Vec<PathBuf>,
        dest: PathBuf,
        conflict: Conflict,
    },
    Move {
        sources: Vec<PathBuf>,
        dest: PathBuf,
        conflict: Conflict,
    },
    Trash {
        paths: Vec<PathBuf>,
    },
    Rename {
        from: PathBuf,
        to: PathBuf,
    },
    /// Renomear em lote: pares (origem, destino) já conferidos por [`crate::rename::plan`].
    RenameMany {
        pairs: Vec<(PathBuf, PathBuf)>,
    },
    Mkdir {
        path: PathBuf,
    },
    /// Extrai membros de um compactado (`members` internos; vazio = tudo) para dentro de `dest`.
    Extract {
        archive: PathBuf,
        members: Vec<PathBuf>,
        dest: PathBuf,
    },
    /// Cria o zip `dest` com `sources`.
    Compress {
        sources: Vec<PathBuf>,
        dest: PathBuf,
    },
    /// Retoma uma cópia interrompida por uma queda, a partir do diário (`crate::journal`).
    Resume {
        journal: PathBuf,
    },
    Undo(Undo),
}

impl Op {
    /// Copiar e mover vão para a fila (um por vez); o resto roda na hora.
    pub fn is_transfer(&self) -> bool {
        matches!(self, Op::Copy { .. } | Op::Move { .. } | Op::Resume { .. })
    }

    pub fn label(&self) -> String {
        let n = |v: &Vec<PathBuf>| if v.len() == 1 { name(&v[0]) } else { count(v.len()) };
        match self {
            Op::Copy { sources, dest, .. } => crate::msg::f("Copiando {} para {}", &[&n(sources), &name(dest)]),
            Op::Move { sources, dest, .. } => crate::msg::f("Movendo {} para {}", &[&n(sources), &name(dest)]),
            Op::Trash { paths } => crate::msg::f("Enviando {} para a lixeira", &[&n(paths)]),
            Op::Rename { from, .. } => crate::msg::f("Renomeando {}", &[&name(from)]),
            Op::RenameMany { pairs } => crate::msg::f("Renomeando {}", &[&count(pairs.len())]),
            Op::Mkdir { path } => crate::msg::f("Criando {}", &[&name(path)]),
            Op::Extract { archive, .. } => crate::msg::f("Extraindo {}", &[&name(archive)]),
            Op::Compress { dest, .. } => crate::msg::f("Compactando {}", &[&name(dest)]),
            Op::Resume { .. } => crate::msg::t("Retomando a cópia interrompida").into(),
            Op::Undo(_) => crate::msg::t("Desfazendo").into(),
        }
    }
}

/// O que é preciso para reverter uma operação concluída.
#[derive(Debug, Clone, PartialEq)]
pub enum Undo {
    /// Itens criados (cópia, nova pasta): desfazer manda para a lixeira.
    Created(Vec<PathBuf>),
    /// Pares (origem, destino): desfazer move de volta.
    Moved(Vec<(PathBuf, PathBuf)>),
    /// Itens enviados para a lixeira: desfazer restaura.
    Trashed(Vec<PathBuf>),
    /// Renomeação em lote (origem, destino): desfazer renomeia de volta, em duas etapas.
    Renamed(Vec<(PathBuf, PathBuf)>),
}

#[derive(Debug, Clone)]
pub struct Outcome {
    pub summary: String,
    pub undo: Option<Undo>,
    /// Itens que devem ficar selecionados depois (o arquivo copiado, a pasta criada...).
    pub created: Vec<PathBuf>,
}

#[derive(Debug, Clone)]
pub enum JobEvent {
    Progress { done: u64, total: u64, current: String },
    Finished(Result<Outcome, String>),
}

pub fn name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.to_string_lossy().into_owned())
}

/// Roda `op` numa thread e transmite o progresso.
pub fn spawn(op: Op, cancel: Arc<AtomicBool>, pause: Arc<AtomicBool>, opts: crate::transfer::Options) -> impl Stream<Item = JobEvent> {
    let (tx, rx) = mpsc::unbounded();
    std::thread::Builder::new()
        .name("arbor-job".into())
        .spawn(move || {
            let progress_tx = tx.clone();
            let mut ctx = Ctx::new(cancel, move |done, total, current: &str| {
                let _ = progress_tx.unbounded_send(JobEvent::Progress { done, total, current: current.to_string() });
            });
            ctx.pause = pause;
            ctx.opts = opts;
            let result = run(op, &mut ctx).map_err(|e| e.to_string());
            let _ = tx.unbounded_send(JobEvent::Finished(result));
        })
        .expect("thread de operação");
    rx
}

type Report<'a> = Box<dyn FnMut(u64, u64, &str) + Send + 'a>;

pub struct Ctx<'a> {
    cancel: Arc<AtomicBool>,
    /// Enquanto `true`, a cópia espera entre um bloco e outro (o cancelar continua valendo).
    pub pause: Arc<AtomicBool>,
    /// Verificar, limitar velocidade e registrar diário (veja [`crate::transfer::Options`]).
    pub opts: crate::transfer::Options,
    done: u64,
    pub(crate) total: u64,
    last: Instant,
    report: Report<'a>,
}

impl<'a> Ctx<'a> {
    pub fn new(cancel: Arc<AtomicBool>, report: impl FnMut(u64, u64, &str) + Send + 'a) -> Self {
        Ctx { cancel, pause: Arc::default(), opts: Default::default(), done: 0, total: 0, last: Instant::now(), report: Box::new(report) }
    }

    fn cancelled(&self) -> bool {
        crate::transfer::cancelled(&self.cancel, &self.pause)
    }

    pub(crate) fn flags(&self) -> (Arc<AtomicBool>, Arc<AtomicBool>) {
        (self.cancel.clone(), self.pause.clone())
    }

    pub(crate) fn advance(&mut self, bytes: u64, current: &Path) {
        self.done += bytes;
        if self.last.elapsed().as_millis() >= 60 {
            self.last = Instant::now();
            (self.report)(self.done, self.total, &name(current));
        }
    }
}

pub(crate) fn cancelled_err() -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, "cancelado")
}

pub fn run(op: Op, ctx: &mut Ctx) -> io::Result<Outcome> {
    match op {
        Op::Copy { sources, dest, conflict } => {
            ctx.total = sources.iter().map(|s| tree_size(s)).sum();
            let mut created = Vec::new();
            let mut skipped = 0;
            let result = (|| {
                for src in &sources {
                    check_not_inside(src, &dest)?;
                    let Some(target) = resolve(&dest, src, conflict)? else {
                        skipped += 1;
                        continue;
                    };
                    crate::transfer::copy_tree(src, &target, ctx)?;
                    created.push(target);
                }
                Ok(())
            })();
            let out = finish(result, created.len(), ("{} copiado", "{} copiados"), Undo::Created(created.clone()), created);
            with_skipped(out, skipped)
        }
        Op::Move { sources, dest, conflict } => {
            ctx.total = sources.len() as u64;
            let mut moved = Vec::new();
            let mut skipped = 0;
            let result = (|| {
                for src in &sources {
                    if src.parent() == Some(dest.as_path()) {
                        continue;
                    }
                    check_not_inside(src, &dest)?;
                    let Some(target) = resolve(&dest, src, conflict)? else {
                        skipped += 1;
                        continue;
                    };
                    move_item(src, &target, ctx)?;
                    moved.push((src.clone(), target));
                }
                Ok(())
            })();
            let created = moved.iter().map(|(_, to)| to.clone()).collect();
            let out = finish(result, moved.len(), ("{} movido", "{} movidos"), Undo::Moved(moved), created);
            with_skipped(out, skipped)
        }
        Op::Trash { paths } => {
            trash::delete_all(&paths).map_err(|e| {
                if no_recycle_bin(&e) {
                    return trash_error(e);
                }
                // Diz quem está segurando, se for isso (a lixeira não devolve o código do sistema).
                match paths.iter().map(|p| (p, crate::lockers::who_uses(p))).find(|(_, w)| !w.is_empty()) {
                    Some((p, who)) => io::Error::other(crate::msg::f(
                        "{} está em uso por {}. Feche e tente de novo.",
                        &[&name(p), &crate::lockers::describe(&who)],
                    )),
                    None => trash_error(e),
                }
            })?;
            Ok(Outcome {
                summary: crate::msg::f("{} na lixeira. Ctrl+Z desfaz.", &[&count(paths.len())]),
                undo: Some(Undo::Trashed(paths)),
                created: vec![],
            })
        }
        Op::Rename { from, to } => {
            if fs::symlink_metadata(&to).is_ok() && !same_file_ignoring_case(&to, &from) {
                return Err(io::Error::new(io::ErrorKind::AlreadyExists, crate::msg::f("{} já existe", &[&name(&to)])));
            }
            fs::rename(&from, &to).map_err(|e| crate::lockers::explain(e, &from))?;
            Ok(Outcome {
                summary: crate::msg::f("Renomeado para {}", &[&name(&to)]),
                undo: Some(Undo::Moved(vec![(from, to.clone())])),
                created: vec![to],
            })
        }
        Op::RenameMany { pairs } => {
            rename_all(&pairs, ctx)?;
            let created = pairs.iter().map(|(_, to)| to.clone()).collect();
            Ok(Outcome {
                summary: crate::msg::f("{} renomeado(s). Ctrl+Z desfaz.", &[&count(pairs.len())]),
                undo: Some(Undo::Renamed(pairs)),
                created,
            })
        }
        Op::Mkdir { path } => {
            fs::create_dir(&path)?;
            Ok(Outcome {
                summary: crate::msg::f("Pasta {} criada", &[&name(&path)]),
                undo: Some(Undo::Created(vec![path.clone()])),
                created: vec![path],
            })
        }
        Op::Extract { archive, members, dest } => {
            // Pasta nova criada para a extração: ela é o "item criado" (desfazer a manda inteira para a lixeira).
            let fresh = fs::symlink_metadata(&dest).is_err();
            fs::create_dir_all(&dest)?;
            let created = crate::archive::extract(&archive, &members, &dest, |done, total| {
                ctx.total = total;
                ctx.done = 0;
                ctx.advance(done, &archive);
                !ctx.cancelled()
            });
            match created {
                Ok(created) => {
                    let n = created.len();
                    let created = if fresh { vec![dest] } else { created };
                    Ok(Outcome {
                        summary: crate::msg::f("{} extraído(s) de {}", &[&count(n), &name(&archive)]),
                        undo: Some(Undo::Created(created.clone())),
                        created,
                    })
                }
                Err(e) => {
                    if fresh {
                        let _ = fs::remove_dir_all(&dest);
                    }
                    Err(e)
                }
            }
        }
        Op::Compress { sources, dest } => {
            crate::archive::compress_zip(&sources, &dest, |done, total| {
                ctx.total = total;
                ctx.done = 0;
                ctx.advance(done, &dest);
                !ctx.cancelled()
            })?;
            Ok(Outcome {
                summary: crate::msg::f("{} criado", &[&name(&dest)]),
                undo: Some(Undo::Created(vec![dest.clone()])),
                created: vec![dest],
            })
        }
        Op::Resume { journal } => {
            let n = crate::transfer::resume(&journal, ctx)?;
            Ok(Outcome { summary: crate::msg::f("Cópia retomada: {} copiado(s)", &[&count(n)]), undo: None, created: vec![] })
        }
        Op::Undo(undo) => run_undo(undo, ctx),
    }
}

/// Erro de mandar para a lixeira num local que não tem uma (pasta como `C:\tmp`, alguns pendrives e redes no Windows).
/// O app reconhece este texto e oferece excluir de vez.
pub const NO_TRASH: &str = "Este local não tem Lixeira.";

/// HRESULT do Windows para "the Recycle Bin is not available on this drive".
const E_NO_RECYCLE_BIN: i32 = 0x8027_0036_u32 as i32;

fn no_recycle_bin(e: &trash::Error) -> bool {
    matches!(e, trash::Error::Os { code, .. } if *code == E_NO_RECYCLE_BIN)
}

/// Texto legível no lugar do `Debug` que o `Display` do crate `trash` imprime.
fn trash_error(e: trash::Error) -> io::Error {
    if no_recycle_bin(&e) {
        return io::Error::other(NO_TRASH);
    }
    match e {
        trash::Error::Os { description, .. } | trash::Error::Unknown { description } => {
            io::Error::other(description.trim_start_matches("windows error: ").to_string())
        }
        e => io::Error::other(e),
    }
}

/// Para onde vai `src` dentro de `dest`, seguindo a regra de conflito. `None` = pular.
fn resolve(dest: &Path, src: &Path, conflict: Conflict) -> io::Result<Option<PathBuf>> {
    let target = dest.join(name(src));
    if fs::symlink_metadata(&target).is_err() {
        return Ok(Some(target));
    }
    match conflict {
        Conflict::KeepBoth => Ok(Some(unique_dest(dest, &name(src)))),
        Conflict::Skip => Ok(None),
        // Colar na própria pasta (inclusive por link/..): "substituir" apagaria a origem antes da cópia.
        Conflict::Replace if same_file(&target, src) => Ok(Some(unique_dest(dest, &name(src)))),
        Conflict::Replace => {
            trash::delete(&target).map_err(trash_error)?;
            Ok(Some(target))
        }
    }
}

/// Caminhos distintos que apontam para o mesmo arquivo físico (links no caminho, `..`, bind mounts).
fn same_file(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

fn with_skipped(out: io::Result<Outcome>, skipped: usize) -> io::Result<Outcome> {
    out.map(|mut o| {
        if skipped > 0 {
            o.summary.push_str(&crate::msg::f(" ({} pulado(s))", &[&skipped]));
        }
        o
    })
}

/// Nomes de `sources` que já existem em `dest` (o que o diálogo de conflito pergunta).
pub fn conflicts(sources: &[PathBuf], dest: &Path) -> Vec<String> {
    sources.iter().filter(|s| s.parent() != Some(dest)).map(|s| name(s)).filter(|n| fs::symlink_metadata(dest.join(n)).is_ok()).collect()
}

fn count(n: usize) -> String {
    if n == 1 {
        crate::msg::t("1 item").into()
    } else {
        crate::msg::f("{} itens", &[&n])
    }
}

/// Mesmo cancelada ou com erro no meio, a parte que deu certo continua desfazível.
fn finish(result: io::Result<()>, n: usize, (one, many): (&str, &str), undo: Undo, created: Vec<PathBuf>) -> io::Result<Outcome> {
    let what = crate::msg::f(if n == 1 { one } else { many }, &[&count(n)]);
    let undo = if n > 0 { Some(undo) } else { None };
    match result {
        Ok(()) => Ok(Outcome { summary: what, undo, created }),
        Err(e) if e.kind() == io::ErrorKind::Interrupted => {
            Ok(Outcome { summary: crate::msg::f("Cancelado: {} antes de parar", &[&what]), undo, created })
        }
        Err(e) if n > 0 => Ok(Outcome { summary: crate::msg::f("Parou com erro depois de {}: {}", &[&what, &e]), undo, created }),
        Err(e) => Err(e),
    }
}

/// Caminhos que ainda estão no disco. symlink_metadata: link quebrado também existe (exists() seguiria o link).
fn still_there(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    paths.into_iter().filter(|p| fs::symlink_metadata(p).is_ok()).collect()
}

fn run_undo(undo: Undo, ctx: &mut Ctx) -> io::Result<Outcome> {
    match undo {
        Undo::Created(paths) => {
            let existing = still_there(paths);
            if !existing.is_empty() {
                trash::delete_all(&existing).map_err(trash_error)?;
            }
            Ok(Outcome { summary: crate::msg::f("Desfeito: {} na lixeira", &[&count(existing.len())]), undo: None, created: vec![] })
        }
        Undo::Moved(pairs) => {
            let mut back = Vec::new();
            for (from, to) in pairs.iter().rev() {
                if fs::symlink_metadata(from).is_ok() && !same_file_ignoring_case(from, to) {
                    return Err(io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        crate::msg::f("{} já existe no lugar original", &[&name(from)]),
                    ));
                }
                move_item(to, from, ctx)?;
                back.push(from.clone());
            }
            Ok(Outcome { summary: crate::msg::f("Desfeito: {} de volta", &[&count(back.len())]), undo: None, created: back })
        }
        Undo::Trashed(paths) => restore(paths),
        Undo::Renamed(pairs) => {
            let back: Vec<_> = pairs.into_iter().map(|(from, to)| (to, from)).collect();
            rename_all(&back, ctx)?;
            let created = back.iter().map(|(_, to)| to.clone()).collect();
            Ok(Outcome { summary: crate::msg::f("Desfeito: {} com o nome antigo", &[&count(back.len())]), undo: None, created })
        }
    }
}

/// Renomeia em duas etapas (primeiro para nomes temporários, depois para os finais), para que trocas
/// dentro do lote (a→b e b→a) funcionem. Se algo falha no meio, desfaz o que já tinha feito.
fn rename_all(pairs: &[(PathBuf, PathBuf)], ctx: &mut Ctx) -> io::Result<()> {
    ctx.total = pairs.len() as u64 * 2;
    let tag = std::process::id();
    let temps: Vec<PathBuf> =
        pairs.iter().enumerate().map(|(i, (from, _))| from.with_file_name(format!(".arbor-rename-{tag}-{i}"))).collect();
    let mut staged = 0;
    let result = (|| {
        for ((from, _), tmp) in pairs.iter().zip(&temps) {
            fs::rename(from, tmp)?;
            staged += 1;
            ctx.advance(1, from);
        }
        Ok(())
    })();
    if let Err(e) = result {
        let stuck: Vec<_> = pairs
            .iter()
            .zip(&temps)
            .take(staged)
            .filter(|((from, _), tmp)| fs::rename(tmp, from).is_err())
            .map(|(_, tmp)| tmp.clone())
            .collect();
        return Err(with_leftovers(e, &stuck));
    }
    let mut done = 0;
    let result = (|| {
        for ((_, to), tmp) in pairs.iter().zip(&temps) {
            if fs::symlink_metadata(to).is_ok() {
                return Err(io::Error::new(io::ErrorKind::AlreadyExists, crate::msg::f("{} já existe", &[&name(to)])));
            }
            fs::rename(tmp, to)?;
            done += 1;
            ctx.advance(1, to);
        }
        Ok(())
    })();
    if let Err(e) = result {
        let stuck: Vec<_> = pairs
            .iter()
            .zip(&temps)
            .enumerate()
            .filter_map(|(i, ((from, to), tmp))| {
                let (src, leftover) = if i < done { (to, to) } else { (tmp, tmp) };
                fs::rename(src, from).is_err().then(|| leftover.clone())
            })
            .collect();
        return Err(with_leftovers(e, &stuck));
    }
    Ok(())
}

/// Acrescenta ao erro os itens que a reversão não conseguiu devolver, para o usuário saber onde estão.
fn with_leftovers(e: io::Error, stuck: &[PathBuf]) -> io::Error {
    if stuck.is_empty() {
        return e;
    }
    let list = stuck.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(", ");
    io::Error::new(e.kind(), crate::msg::f("{}; a reversão falhou em {} item(ns), que ficaram em: {}", &[&e, &stuck.len(), &list]))
}

#[cfg(any(windows, all(unix, not(target_os = "macos"), not(target_os = "ios"), not(target_os = "android"))))]
fn restore(paths: Vec<PathBuf>) -> io::Result<Outcome> {
    let items = trash::os_limited::list().map_err(io::Error::other)?;
    let mut wanted = Vec::new();
    for p in &paths {
        // O mais recente com o mesmo caminho original.
        if let Some(item) = items.iter().filter(|i| i.original_path() == *p).max_by_key(|i| i.time_deleted) {
            wanted.push(item.clone());
        }
    }
    let n = wanted.len();
    trash::os_limited::restore_all(wanted).map_err(|e| io::Error::other(e.to_string()))?;
    Ok(Outcome { summary: crate::msg::f("Desfeito: {} restaurado(s) da lixeira", &[&count(n)]), undo: None, created: paths })
}

#[cfg(not(any(windows, all(unix, not(target_os = "macos"), not(target_os = "ios"), not(target_os = "android")))))]
fn restore(_paths: Vec<PathBuf>) -> io::Result<Outcome> {
    Err(io::Error::other(
        crate::msg::t("restaurar da lixeira ainda não é suportado no macOS; use \"Colocar de volta\" no Finder").to_string(),
    ))
}

/// `existing` só "existe" porque o disco ignora maiúsculas e ele é o próprio `other` (renomear `a` para `A`
/// no Windows/macOS). Num disco que diferencia (Linux), `A` com essa grafia exata é outro arquivo.
fn same_file_ignoring_case(existing: &Path, other: &Path) -> bool {
    existing.parent() == other.parent() && name(existing).to_lowercase() == name(other).to_lowercase() && !has_entry_spelled(existing)
}

fn has_entry_spelled(p: &Path) -> bool {
    let (Some(dir), Some(file)) = (p.parent(), p.file_name()) else { return false };
    fs::read_dir(dir).map(|mut it| it.any(|e| e.is_ok_and(|e| e.file_name() == file))).unwrap_or(false)
}

fn check_not_inside(src: &Path, dest: &Path) -> io::Result<()> {
    if src.is_dir() && dest.starts_with(src) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, crate::msg::f("não dá para colocar {} dentro dela mesma", &[&name(src)])));
    }
    Ok(())
}

/// `pasta/nome` se estiver livre; senão `nome (2).ext`, `nome (3).ext`...
pub fn unique_dest(dir: &Path, file_name: &str) -> PathBuf {
    unique_dest_where(dir, file_name, &[])
}

/// Como [`unique_dest`], mas também evita `taken`: destinos já escolhidos e ainda não criados no disco.
pub fn unique_dest_where(dir: &Path, file_name: &str, taken: &[PathBuf]) -> PathBuf {
    let free = |c: &Path| fs::symlink_metadata(c).is_err() && !taken.iter().any(|t| t == c);
    let first = dir.join(file_name);
    if free(&first) {
        return first;
    }
    let p = Path::new(file_name);
    let (stem, ext) = match (p.file_stem(), p.extension()) {
        (Some(s), Some(e)) if !file_name.starts_with('.') || s.to_string_lossy().contains('.') => {
            (s.to_string_lossy().into_owned(), format!(".{}", e.to_string_lossy()))
        }
        _ => (file_name.to_string(), String::new()),
    };
    (2..).map(|i| dir.join(format!("{stem} ({i}){ext}"))).find(|c| free(c)).expect("sempre há um nome livre")
}

fn tree_size(p: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(p) else { return 0 };
    if meta.is_dir() {
        fs::read_dir(p).map(|rd| rd.flatten().map(|e| tree_size(&e.path())).sum()).unwrap_or(0)
    } else {
        meta.len()
    }
}

fn move_item(src: &Path, dst: &Path, ctx: &mut Ctx) -> io::Result<()> {
    if ctx.cancelled() {
        return Err(cancelled_err());
    }
    match fs::rename(src, dst) {
        Ok(()) => {
            ctx.advance(1, src);
            Ok(())
        }
        Err(e) if e.kind() == io::ErrorKind::CrossesDevices || is_cross_device(&e) => {
            // Outro disco: copia com conferência e só então apaga a origem.
            crate::transfer::copy_tree(src, dst, ctx)?;
            crate::transfer::remove_tree(src)
        }
        Err(e) => Err(crate::lockers::explain(e, src)),
    }
}

fn is_cross_device(e: &io::Error) -> bool {
    #[cfg(unix)]
    const CODE: i32 = 18; // EXDEV
    #[cfg(windows)]
    const CODE: i32 = 17; // ERROR_NOT_SAME_DEVICE
    #[cfg(not(any(unix, windows)))]
    const CODE: i32 = -1;
    e.raw_os_error() == Some(CODE)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> Ctx<'static> {
        Ctx::new(Arc::new(AtomicBool::new(false)), |_, _, _| {})
    }

    #[test]
    fn lixeira_ausente_vira_aviso_que_o_app_reconhece_sem_o_dump_do_crate() {
        // O erro real do print: C:\tmp no Windows, HRESULT 0x80270036.
        let desc = "windows error: C:\\tmp: the Recycle Bin is not available on this drive (0x80270036)".to_string();
        let e = trash::Error::Os { code: -2144927690, description: desc };
        assert_eq!(trash_error(e).to_string(), NO_TRASH);
        // Outro erro do sistema: só a descrição, sem "Error during a `trash` operation: Os { ... }".
        let e = trash::Error::Os { code: 5, description: "windows error: Acesso negado".into() };
        assert_eq!(trash_error(e).to_string(), "Acesso negado");
        assert!(!no_recycle_bin(&trash::Error::Unknown { description: "0x80270036".into() }));
    }

    #[test]
    fn nome_unico() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("a.txt"), "1").unwrap();
        fs::write(d.path().join("a (2).txt"), "1").unwrap();
        assert_eq!(unique_dest(d.path(), "a.txt"), d.path().join("a (3).txt"));
        assert_eq!(unique_dest(d.path(), "b.txt"), d.path().join("b.txt"));
        fs::create_dir(d.path().join(".config")).unwrap();
        assert_eq!(unique_dest(d.path(), ".config"), d.path().join(".config (2)"));
    }

    #[cfg(unix)]
    #[test]
    fn desfazer_nao_sobrescreve_link_quebrado_no_lugar_original() {
        let d = tempfile::tempdir().unwrap();
        let from = d.path().join("origem");
        let to = d.path().join("movido");
        std::os::unix::fs::symlink(d.path().join("nao-existe"), &from).unwrap();
        fs::write(&to, "conteudo").unwrap();
        let err = run(Op::Undo(Undo::Moved(vec![(from.clone(), to.clone())])), &mut ctx()).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
        assert!(fs::symlink_metadata(&from).unwrap().file_type().is_symlink());
        assert_eq!(fs::read_to_string(&to).unwrap(), "conteudo");
    }

    #[cfg(unix)]
    #[test]
    fn renomear_nao_sobrescreve_link_quebrado() {
        // exists() dá false para link quebrado: o rename trocava o link sem avisar.
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a.txt");
        fs::write(&a, "x").unwrap();
        let b = d.path().join("b");
        std::os::unix::fs::symlink(d.path().join("nao-existe"), &b).unwrap();
        let err = run(Op::Rename { from: a.clone(), to: b.clone() }, &mut ctx()).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
        assert!(a.exists());
        assert!(fs::symlink_metadata(&b).unwrap().file_type().is_symlink());
    }

    #[cfg(unix)]
    #[test]
    fn substituir_por_caminho_alias_nao_apaga_a_origem() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("d");
        fs::create_dir(&dir).unwrap();
        let src = dir.join("f.txt");
        fs::write(&src, "original").unwrap();
        let alias = d.path().join("link");
        std::os::unix::fs::symlink(&dir, &alias).unwrap();
        let mut c = ctx();
        run(Op::Copy { sources: vec![src.clone()], dest: alias.clone(), conflict: Conflict::Replace }, &mut c).unwrap();
        assert_eq!(fs::read_to_string(&src).unwrap(), "original");
        assert_eq!(fs::read_to_string(alias.join("f (2).txt")).unwrap(), "original");
    }

    #[test]
    fn lote_que_falha_volta_ao_estado_inicial() {
        let d = tempfile::tempdir().unwrap();
        let (a, b, ocupado) = (d.path().join("a"), d.path().join("b"), d.path().join("ocupado"));
        for p in [&a, &b, &ocupado] {
            fs::write(p, "x").unwrap();
        }
        let pairs = vec![(a.clone(), d.path().join("a2")), (b.clone(), ocupado)];
        let err = rename_all(&pairs, &mut ctx()).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
        assert!(!err.to_string().contains("reversão"), "reversão completa não deve alarmar: {err}");
        assert!(a.exists() && b.exists() && !d.path().join("a2").exists());
    }

    #[test]
    fn erro_lista_itens_que_a_reversao_nao_devolveu() {
        let e = with_leftovers(io::Error::new(io::ErrorKind::PermissionDenied, "negado"), &[PathBuf::from("/x/.arbor-rename-1-0")]);
        assert_eq!(e.kind(), io::ErrorKind::PermissionDenied);
        let msg = e.to_string();
        assert!(msg.contains("negado") && msg.contains("1 item(ns)") && msg.contains(".arbor-rename-1-0"), "{msg}");
        assert_eq!(with_leftovers(io::Error::other("só"), &[]).to_string(), "só");
    }

    #[test]
    fn copia_arvore_e_desfaz() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("src");
        fs::create_dir_all(src.join("sub")).unwrap();
        fs::write(src.join("sub/x.bin"), vec![7u8; 3 << 20]).unwrap();
        let dest = d.path().join("dest");
        fs::create_dir(&dest).unwrap();
        let out = run(Op::Copy { sources: vec![src.clone()], dest: dest.clone(), conflict: Conflict::KeepBoth }, &mut ctx()).unwrap();
        assert_eq!(fs::read(dest.join("src/sub/x.bin")).unwrap().len(), 3 << 20);
        assert!(!dest.join("src/sub/.x.bin.arbor-part").exists());
        assert_eq!(out.undo, Some(Undo::Created(vec![dest.join("src")])));
        // Copiar de novo gera "src (2)".
        run(Op::Copy { sources: vec![src.clone()], dest: dest.clone(), conflict: Conflict::KeepBoth }, &mut ctx()).unwrap();
        assert!(dest.join("src (2)/sub/x.bin").exists());
    }

    #[cfg(unix)]
    #[test]
    fn link_quebrado_continua_contando_para_desfazer() {
        // exists() seguia o link e tirava o link quebrado da lista da lixeira. Sem tocar a lixeira aqui:
        // no macOS o trash passa pelo Finder e o teste estoura no CI.
        let d = tempfile::tempdir().unwrap();
        let solto = d.path().join("solto");
        std::os::unix::fs::symlink(d.path().join("nao-existe"), &solto).unwrap();
        let sumiu = d.path().join("sumiu");
        assert_eq!(still_there(vec![solto.clone(), sumiu]), vec![solto]);
    }

    #[test]
    fn nao_copia_pasta_para_dentro_dela() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("a");
        fs::create_dir_all(src.join("b")).unwrap();
        assert!(run(Op::Copy { sources: vec![src.clone()], dest: src.join("b"), conflict: Conflict::KeepBoth }, &mut ctx()).is_err());
    }

    #[test]
    fn move_e_desfaz() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f.txt");
        fs::write(&f, "oi").unwrap();
        let dest = d.path().join("dest");
        fs::create_dir(&dest).unwrap();
        let out = run(Op::Move { sources: vec![f.clone()], dest: dest.clone(), conflict: Conflict::KeepBoth }, &mut ctx()).unwrap();
        assert!(!f.exists() && dest.join("f.txt").exists());
        run(Op::Undo(out.undo.unwrap()), &mut ctx()).unwrap();
        assert!(f.exists() && !dest.join("f.txt").exists());
    }

    #[test]
    fn renomeia_e_desfaz() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a");
        fs::write(&a, "").unwrap();
        let out = run(Op::Rename { from: a.clone(), to: d.path().join("b") }, &mut ctx()).unwrap();
        run(Op::Undo(out.undo.unwrap()), &mut ctx()).unwrap();
        assert!(a.exists());
    }

    #[test]
    fn renomear_so_maiusculas_nao_sobrescreve_outro_arquivo() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("nota.txt");
        fs::write(&a, "minúsculo").unwrap();
        let out = run(Op::Rename { from: a.clone(), to: d.path().join("Nota.txt") }, &mut ctx()).unwrap();
        assert!(has_entry_spelled(&d.path().join("Nota.txt")) && !has_entry_spelled(&a));
        run(Op::Undo(out.undo.unwrap()), &mut ctx()).unwrap();
        assert!(has_entry_spelled(&a));
        // Disco que diferencia maiúsculas: "Nota.txt" é outro arquivo e não pode ser apagado pelo rename.
        let other = d.path().join("Nota.txt");
        if fs::write(&other, "MAIÚSCULO").is_ok() && has_entry_spelled(&a) && has_entry_spelled(&other) {
            assert!(run(Op::Rename { from: a.clone(), to: other.clone() }, &mut ctx()).is_err());
            assert_eq!(fs::read_to_string(&other).unwrap(), "MAIÚSCULO");
            assert_eq!(fs::read_to_string(&a).unwrap(), "minúsculo");
        }
    }

    #[test]
    fn conflito_pular_e_substituir() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("src");
        let dest = d.path().join("dest");
        fs::create_dir_all(&src).unwrap();
        fs::create_dir_all(&dest).unwrap();
        fs::write(src.join("a.txt"), "novo").unwrap();
        fs::write(src.join("b.txt"), "b").unwrap();
        fs::write(dest.join("a.txt"), "velho").unwrap();
        let sources = vec![src.join("a.txt"), src.join("b.txt")];
        assert_eq!(conflicts(&sources, &dest), ["a.txt"]);
        let out = run(Op::Copy { sources: sources.clone(), dest: dest.clone(), conflict: Conflict::Skip }, &mut ctx()).unwrap();
        assert!(out.summary.contains("1 pulado"));
        assert_eq!(fs::read_to_string(dest.join("a.txt")).unwrap(), "velho");
        assert!(dest.join("b.txt").exists());
        // Substituir: o antigo vai para a lixeira e o novo fica no lugar, sem "(2)".
        let out = run(Op::Copy { sources: sources[..1].to_vec(), dest: dest.clone(), conflict: Conflict::Replace }, &mut ctx()).unwrap();
        assert_eq!(fs::read_to_string(dest.join("a.txt")).unwrap(), "novo");
        assert_eq!(out.created, vec![dest.join("a.txt")]);
        assert!(!dest.join("a (2).txt").exists());
    }

    #[test]
    fn copiar_na_mesma_pasta_com_substituir_nao_perde_a_origem() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("a.txt");
        fs::write(&f, "dados").unwrap();
        let out =
            run(Op::Copy { sources: vec![f.clone()], dest: d.path().to_path_buf(), conflict: Conflict::Replace }, &mut ctx()).unwrap();
        assert_eq!(fs::read_to_string(&f).unwrap(), "dados");
        assert_eq!(out.created, vec![d.path().join("a (2).txt")]);
        assert_eq!(fs::read_to_string(d.path().join("a (2).txt")).unwrap(), "dados");
    }

    #[test]
    fn cancelar_nao_deixa_arquivo_parcial() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("big");
        fs::write(&src, vec![1u8; 4 << 20]).unwrap();
        let dest = d.path().join("dest");
        fs::create_dir(&dest).unwrap();
        let cancel = Arc::new(AtomicBool::new(true));
        let mut c = Ctx::new(cancel, |_, _, _| {});
        let out = run(Op::Copy { sources: vec![src], dest: dest.clone(), conflict: Conflict::KeepBoth }, &mut c).unwrap();
        assert!(out.summary.starts_with("Cancelado"));
        assert_eq!(fs::read_dir(&dest).unwrap().count(), 0);
    }
}
