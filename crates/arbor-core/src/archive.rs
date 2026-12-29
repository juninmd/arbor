//! Compactados como pastas: listar, extrair e criar zip.
//!
//! Um caminho como `/Downloads/fotos.zip/2025/jan` aponta para dentro do arquivo: [`split`] separa o
//! compactado (`/Downloads/fotos.zip`) do caminho interno (`2025/jan`). A listagem lê o índice do arquivo e
//! sintetiza as pastas a partir dos caminhos dos membros (nem todo zip grava entradas de pasta).
//!
//! Formatos: zip, 7z, rar e iso (só leitura), tar, tar.gz/tgz e tar.xz/txz, todos em Rust puro. Caminhos de membros com `..` ou
//! absolutos são ignorados (proteção contra "zip slip").

use crate::entry::Entry;
use crate::ops::{name, unique_dest_where};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, BufReader, Read, Seek, Write};
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Zip,
    SevenZ,
    Rar,
    Iso,
    Tar,
    TarGz,
    TarXz,
}

/// Formato pelo nome do arquivo.
pub fn format_of(path: &Path) -> Option<Format> {
    let n = path.file_name()?.to_string_lossy().to_lowercase();
    Some(if n.ends_with(".zip") {
        Format::Zip
    } else if n.ends_with(".7z") {
        Format::SevenZ
    } else if n.ends_with(".rar") {
        Format::Rar
    } else if n.ends_with(".iso") {
        Format::Iso
    } else if n.ends_with(".tar.gz") || n.ends_with(".tgz") {
        Format::TarGz
    } else if n.ends_with(".tar.xz") || n.ends_with(".txz") {
        Format::TarXz
    } else if n.ends_with(".tar") {
        Format::Tar
    } else {
        return None;
    })
}

pub fn is_archive(path: &Path) -> bool {
    format_of(path).is_some()
}

/// Se `path` aponta para dentro de um compactado, devolve (compactado, caminho interno).
/// O próprio compactado (`a.zip`) também conta, com caminho interno vazio.
pub fn split(path: &Path) -> Option<(PathBuf, PathBuf)> {
    let mut archive = PathBuf::new();
    let mut comps = path.components();
    while let Some(c) = comps.next() {
        archive.push(c);
        if matches!(c, Component::Normal(_)) && is_archive(&archive) && archive.is_file() {
            return Some((archive, comps.as_path().to_path_buf()));
        }
    }
    None
}

/// Um membro do compactado.
#[derive(Debug, Clone)]
pub struct Member {
    /// Caminho interno, já limpo (só componentes normais).
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<SystemTime>,
    /// Permissões Unix gravadas no compactado (só os 9 bits de rwx), quando o formato as guarda.
    pub mode: Option<u32>,
}

/// Caminho interno seguro: sem raiz, sem `..`, sem `.`.
fn clean(raw: &str) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for c in Path::new(&raw.replace('\\', "/")).components() {
        match c {
            Component::Normal(n) => out.push(n),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

fn invalid(e: impl ToString) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, e.to_string())
}

fn tar_reader(archive: &Path, format: Format) -> io::Result<tar::Archive<Box<dyn Read>>> {
    let file = BufReader::new(File::open(archive)?);
    let reader: Box<dyn Read> = match format {
        Format::TarGz => Box::new(flate2::read::GzDecoder::new(file)),
        Format::TarXz => {
            // lzma-rs descompacta tudo de uma vez; tar.xz grandes ficam em memória (aceitável para navegar).
            let mut out = Vec::new();
            lzma_rs::xz_decompress(&mut BufReader::new(file), &mut out).map_err(invalid)?;
            Box::new(io::Cursor::new(out))
        }
        _ => Box::new(file),
    };
    Ok(tar::Archive::new(reader))
}

/// Data de um membro do zip. O campo estendido (0x5455) é UTC; a data MS-DOS de sempre é a hora local de quem criou o
/// arquivo, então entra no fuso deste computador, como fazem o Explorer e o Info-ZIP.
fn zip_modified<R: Read>(f: &zip::read::ZipFile<'_, R>) -> Option<SystemTime> {
    let utc = f.extra_data_fields().find_map(|x| match x {
        zip::ExtraField::ExtendedTimestamp(t) => t.mod_time(),
        _ => None,
    });
    if let Some(secs) = utc {
        return Some(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(u64::from(secs)));
    }
    let d = f.last_modified()?;
    let date = chrono::NaiveDate::from_ymd_opt(d.year().into(), d.month().into(), d.day().into())?;
    let t = date.and_hms_opt(d.hour().into(), d.minute().into(), d.second().into())?;
    t.and_local_timezone(chrono::Local).earliest().map(SystemTime::from)
}

/// Devolve aos itens extraídos a data e as permissões gravadas no compactado. Roda depois de tudo escrito, porque criar
/// um arquivo muda a data da pasta. Falha aqui não perde conteúdo, então não interrompe a extração.
fn restore_meta(all: &[Member], target_of: &(dyn Fn(&Path) -> Option<PathBuf> + Sync)) {
    use rayon::prelude::*;
    all.par_iter().filter(|m| m.modified.is_some() || m.mode.is_some()).for_each(|m| {
        let Some(to) = target_of(&m.path) else { return };
        // Nunca através de um link: só o que a extração criou aqui.
        let Ok(meta) = fs::symlink_metadata(&to) else { return };
        if meta.is_dir() != m.is_dir || !(meta.is_dir() || meta.is_file()) {
            return;
        }
        if let (Some(t), Ok(f)) = (m.modified, open_for_times(&to, meta.is_dir())) {
            let _ = f.set_modified(t);
        }
        #[cfg(unix)]
        if let Some(mode) = m.mode.filter(|m| *m != 0) {
            use std::os::unix::fs::PermissionsExt;
            let current = meta.permissions().mode() & 0o777;
            let wanted = restored_mode(current, mode, m.is_dir);
            if wanted != current {
                let _ = fs::set_permissions(&to, fs::Permissions::from_mode(wanted));
            }
        }
    });
}

/// No Unix basta leitura para mudar a data; no Windows precisa de escrita, e pastas ficam com a data de agora.
fn open_for_times(path: &Path, is_dir: bool) -> io::Result<File> {
    if cfg!(windows) && !is_dir {
        fs::OpenOptions::new().write(true).open(path)
    } else {
        File::open(path)
    }
}

/// `current` é o que o sistema deu ao arquivo novo (já com a umask). O compactado pode tirar bits e devolver o de
/// execução a quem já lê, nunca abrir para quem a umask deixou de fora. O dono sempre continua podendo ler e escrever.
#[cfg(unix)]
fn restored_mode(current: u32, stored: u32, is_dir: bool) -> u32 {
    let allowed = current | ((current & 0o444) >> 2);
    (stored & allowed) | if is_dir { 0o700 } else { 0o600 }
}

/// Todos os membros do compactado.
pub fn members(archive: &Path) -> io::Result<Vec<Member>> {
    let format = format_of(archive).ok_or_else(|| invalid("formato não suportado"))?;
    let mut out = Vec::new();
    match format {
        Format::Zip => {
            let mut zip = zip::ZipArchive::new(BufReader::new(File::open(archive)?)).map_err(invalid)?;
            for i in 0..zip.len() {
                let f = zip.by_index_raw(i).map_err(invalid)?;
                let Some(path) = f.enclosed_name().and_then(|p| clean(&p.to_string_lossy())) else { continue };
                let mode = f.unix_mode().filter(|_| !f.is_symlink()).map(|m| m & 0o777);
                out.push(Member { path, is_dir: f.is_dir(), size: f.size(), modified: zip_modified(&f), mode });
            }
        }
        Format::SevenZ => {
            let reader = sevenz_rust2::ArchiveReader::open(archive, sevenz_rust2::Password::empty()).map_err(invalid)?;
            for e in &reader.archive().files {
                let Some(path) = clean(e.name()) else { continue };
                let modified = e.has_last_modified_date.then(|| SystemTime::from(e.last_modified_date()));
                // O p7zip guarda o modo Unix nos 16 bits altos dos atributos e avisa com o bit 0x8000.
                let attrs = e.windows_attributes();
                let mode = (attrs & 0x8000 != 0).then_some((attrs >> 16) & 0o777);
                out.push(Member { path, is_dir: e.is_directory(), size: e.size(), modified, mode });
            }
        }
        Format::Rar => {
            let rar = rarchive::Archive::open(archive).map_err(invalid)?;
            for e in rar.entries() {
                let Some(path) = clean(&e.name) else { continue };
                out.push(Member { path, is_dir: e.is_dir, size: e.size, modified: e.mtime, mode: None });
            }
        }
        Format::Iso => {
            for i in crate::iso::read_index(&mut File::open(archive)?)? {
                let Some(path) = clean(&i.path) else { continue };
                out.push(Member { path, is_dir: i.is_dir, size: i.size, modified: i.modified, mode: None });
            }
        }
        Format::Tar | Format::TarGz | Format::TarXz => {
            let mut tar = tar_reader(archive, format)?;
            for e in tar.entries()? {
                let e = e?;
                let Some(path) = e.path().ok().and_then(|p| clean(&p.to_string_lossy())) else { continue };
                let h = e.header();
                let modified = h.mtime().ok().map(|s| SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(s));
                let mode = h.mode().ok().map(|m| m & 0o777);
                out.push(Member { path, is_dir: h.entry_type().is_dir(), size: h.size().unwrap_or(0), modified, mode });
            }
        }
    }
    Ok(out)
}

/// Itens diretamente dentro de `inner` (vazio = raiz), como entradas de pasta. Pastas que só existem
/// implicitamente (`a/b/c.txt` sem entrada `a/`) também aparecem.
pub fn list(archive: &Path, inner: &Path) -> io::Result<Vec<Entry>> {
    let mut children: BTreeMap<String, (bool, u64, Option<SystemTime>)> = BTreeMap::new();
    for m in members(archive)? {
        let Ok(rest) = m.path.strip_prefix(inner) else { continue };
        let mut comps = rest.components();
        let Some(first) = comps.next() else { continue };
        let first = first.as_os_str().to_string_lossy().into_owned();
        let nested = comps.next().is_some();
        let slot = children.entry(first).or_insert((false, 0, None));
        if nested || m.is_dir {
            slot.0 = true;
        } else {
            *slot = (false, m.size, m.modified);
        }
        if slot.2.is_none() {
            slot.2 = m.modified;
        }
    }
    let base = archive.join(inner);
    Ok(children.into_iter().map(|(n, (is_dir, size, modified))| Entry::virtual_entry(&n, base.join(&n), is_dir, size, modified)).collect())
}

/// Extrai `wanted` (caminhos internos; vazio = tudo) para dentro de `dest`. Pastas levam o conteúdo junto.
/// Devolve os itens de primeiro nível criados em `dest`. `progress` recebe (bytes feitos, total).
pub fn extract(archive: &Path, wanted: &[PathBuf], dest: &Path, mut progress: impl FnMut(u64, u64) -> bool) -> io::Result<Vec<PathBuf>> {
    let all = members(archive)?;
    // O que extrair e onde: o membro `a/b/c.txt`, pedido como `a/b`, vai para `dest/b/c.txt`.
    let mut renames: Vec<(PathBuf, PathBuf)> = Vec::new(); // (prefixo interno pedido, destino no disco)
                                                           // Destinos já escolhidos: dois itens com o mesmo nome não podem cair no mesmo arquivo.
    let mut taken: Vec<PathBuf> = Vec::new();
    if wanted.is_empty() {
        let mut tops: Vec<PathBuf> = all.iter().filter_map(|m| m.path.components().next().map(|c| PathBuf::from(c.as_os_str()))).collect();
        tops.sort();
        tops.dedup();
        for t in tops {
            let target = unique_dest_where(dest, &name(&t), &taken);
            taken.push(target.clone());
            renames.push((t, target));
        }
    } else {
        for w in wanted {
            let target = unique_dest_where(dest, &name(w), &taken);
            taken.push(target.clone());
            renames.push((w.clone(), target));
        }
    }
    let target_of = |p: &Path| -> Option<PathBuf> {
        renames.iter().find_map(|(prefix, to)| {
            p.strip_prefix(prefix).ok().map(|rest| if rest.as_os_str().is_empty() { to.clone() } else { to.join(rest) })
        })
    };
    let total: u64 = all.iter().filter(|m| target_of(&m.path).is_some()).map(|m| m.size).sum();
    if format_of(archive) == Some(Format::Rar) {
        extract_rar(archive, &target_of, total, &mut progress)?;
        restore_meta(&all, &target_of);
        return Ok(renames.iter().map(|(_, to)| to.clone()).filter(|p| p.exists()).collect());
    }
    let mut done = 0u64;
    let mut write = |path: &Path, is_dir: bool, size: u64, reader: &mut dyn Read| -> io::Result<()> {
        let Some(to) = target_of(path) else { return Ok(()) };
        if is_dir {
            return fs::create_dir_all(&to);
        }
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out = File::create(&to)?;
        io::copy(reader, &mut out)?;
        done += size;
        if !progress(done, total) {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelado"));
        }
        Ok(())
    };
    let format = format_of(archive).ok_or_else(|| invalid("formato não suportado"))?;
    match format {
        Format::Zip => extract_zip_parallel(archive, &target_of, total, &mut progress)?,
        // O RAR já foi extraído acima.
        Format::Rar => {}
        Format::Iso => {
            let mut file = File::open(archive)?;
            for item in crate::iso::read_index(&mut file)? {
                let Some(path) = clean(&item.path) else { continue };
                if item.is_dir {
                    write(&path, true, 0, &mut io::empty())?;
                } else {
                    let size = item.size;
                    write(&path, false, size, &mut crate::iso::open_item(&mut file, &item)?)?;
                }
            }
        }
        Format::SevenZ => {
            let mut reader = sevenz_rust2::ArchiveReader::open(archive, sevenz_rust2::Password::empty()).map_err(invalid)?;
            let mut err = None;
            reader
                .for_each_entries(|e, r| {
                    let Some(path) = clean(e.name()) else { return Ok(true) };
                    match write(&path, e.is_directory(), e.size(), r) {
                        Ok(()) => Ok(true),
                        Err(x) => {
                            err = Some(x);
                            Ok(false)
                        }
                    }
                })
                .map_err(invalid)?;
            if let Some(e) = err {
                return Err(e);
            }
        }
        Format::Tar | Format::TarGz | Format::TarXz => {
            let mut tar = tar_reader(archive, format)?;
            for e in tar.entries()? {
                let mut e = e?;
                let Some(path) = e.path().ok().and_then(|p| clean(&p.to_string_lossy())) else { continue };
                let kind = e.header().entry_type();
                if !(kind.is_dir() || kind.is_file()) {
                    continue; // links e especiais ficam de fora
                }
                let size = e.header().size().unwrap_or(0);
                write(&path, kind.is_dir(), size, &mut e)?;
            }
        }
    }
    restore_meta(&all, &target_of);
    Ok(renames.into_iter().map(|(_, to)| to).filter(|p| p.exists()).collect())
}

/// ZIP tem diretório central: cada thread abre o seu leitor e pega membros alternados. O custo de
/// muitos arquivos pequenos é latência de criar arquivo + inflar, que escala com núcleos.
fn extract_zip_parallel(
    archive: &Path,
    target_of: &(dyn Fn(&Path) -> Option<PathBuf> + Sync),
    total: u64,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> io::Result<()> {
    use std::sync::atomic::{AtomicBool, Ordering};
    let count = zip::ZipArchive::new(BufReader::new(File::open(archive)?)).map_err(invalid)?.len();
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 8).min(count.max(1));
    let stop = AtomicBool::new(false);
    let (tx, rx) = std::sync::mpsc::channel::<io::Result<u64>>();
    // Pastas antes dos arquivos, em ordem: nenhum worker disputa create_dir_all do mesmo pai.
    {
        let mut zip = zip::ZipArchive::new(BufReader::new(File::open(archive)?)).map_err(invalid)?;
        for i in 0..count {
            let f = zip.by_index_raw(i).map_err(invalid)?;
            if !f.is_dir() {
                continue;
            }
            if let Some(to) = f.enclosed_name().and_then(|p| clean(&p.to_string_lossy())).and_then(|p| target_of(&p)) {
                fs::create_dir_all(to)?;
            }
        }
    }
    std::thread::scope(|scope| {
        for w in 0..workers {
            let (tx, stop) = (tx.clone(), &stop);
            scope.spawn(move || {
                let run = || -> io::Result<()> {
                    let mut zip = zip::ZipArchive::new(BufReader::new(File::open(archive)?)).map_err(invalid)?;
                    for i in (w..count).step_by(workers) {
                        if stop.load(Ordering::Relaxed) {
                            return Ok(());
                        }
                        let mut f = zip.by_index(i).map_err(invalid)?;
                        if f.is_dir() {
                            continue;
                        }
                        let Some(path) = f.enclosed_name().and_then(|p| clean(&p.to_string_lossy())) else { continue };
                        let Some(to) = target_of(&path) else { continue };
                        if let Some(parent) = to.parent() {
                            fs::create_dir_all(parent)?;
                        }
                        let size = f.size();
                        io::copy(&mut f, &mut File::create(&to)?)?;
                        let _ = tx.send(Ok(size));
                    }
                    Ok(())
                };
                if let Err(e) = run() {
                    stop.store(true, Ordering::Relaxed);
                    let _ = tx.send(Err(e));
                }
            });
        }
        drop(tx);
        let (mut done, mut first_err) = (0u64, None);
        for msg in rx {
            match msg {
                Ok(n) => {
                    done += n;
                    if !progress(done, total) {
                        stop.store(true, Ordering::Relaxed);
                        first_err.get_or_insert_with(|| io::Error::new(io::ErrorKind::Interrupted, "cancelado"));
                    }
                }
                Err(e) => {
                    first_err.get_or_insert(e);
                }
            }
        }
        first_err.map_or(Ok(()), Err)
    })
}

/// Grava cada membro do RAR direto no destino, em blocos (nada fica inteiro na memória).
struct RarSink<'a> {
    target_of: &'a dyn Fn(&Path) -> Option<PathBuf>,
    progress: &'a mut dyn FnMut(u64, u64) -> bool,
    out: Option<File>,
    done: u64,
    total: u64,
}

impl rarchive::Sink for RarSink<'_> {
    fn begin(&mut self, e: &rarchive::Entry) -> io::Result<bool> {
        let Some(to) = clean(&e.name).and_then(|p| (self.target_of)(&p)) else { return Ok(false) };
        if e.is_link {
            return Ok(false);
        }
        if e.is_dir {
            fs::create_dir_all(&to)?;
            return Ok(false);
        }
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent)?;
        }
        self.out = Some(File::create(to)?);
        Ok(true)
    }

    fn data(&mut self, bytes: &[u8]) -> io::Result<()> {
        if let Some(f) = &mut self.out {
            f.write_all(bytes)?;
        }
        self.done += bytes.len() as u64;
        if !(self.progress)(self.done, self.total) {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelado"));
        }
        Ok(())
    }

    fn end(&mut self, _: &rarchive::Entry) -> io::Result<()> {
        self.out = None;
        Ok(())
    }
}

fn extract_rar(
    archive: &Path,
    target_of: &dyn Fn(&Path) -> Option<PathBuf>,
    total: u64,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> io::Result<()> {
    let rar = rarchive::Archive::open(archive).map_err(invalid)?;
    if let Some((entry, why)) = rar.unsupported() {
        return Err(invalid(format!("{}: {why}", entry.name)));
    }
    let mut sink = RarSink { target_of, progress, out: None, done: 0, total };
    rar.extract(&mut sink).map_err(|e| match e {
        rarchive::Error::Io(io) => io,
        other => invalid(other),
    })
}

/// Opções do membro com a data e as permissões do arquivo no disco: a data vai em UTC no campo estendido e, para
/// programas que só leem a data MS-DOS, também na hora local.
fn with_meta(opts: zip::write::SimpleFileOptions, disk: &Path) -> io::Result<zip::write::FullFileOptions<'static, 'static>> {
    use chrono::{Datelike, Timelike};
    let meta = fs::symlink_metadata(disk)?;
    let mut opts = opts.into_full_options();
    if let Ok(modified) = meta.modified() {
        let secs = modified.duration_since(SystemTime::UNIX_EPOCH).ok().and_then(|d| u32::try_from(d.as_secs()).ok());
        opts = opts.with_extended_timestamp(secs, None, None).map_err(invalid)?;
        let t = chrono::DateTime::<chrono::Local>::from(modified);
        let part = |n: u32| n as u8; // mês, dia, hora, minuto e segundo cabem em u8
        let dos = u16::try_from(t.year()).ok().and_then(|year| {
            zip::DateTime::from_date_and_time(year, part(t.month()), part(t.day()), part(t.hour()), part(t.minute()), part(t.second())).ok()
        });
        // Fora de 1980-2107 a data MS-DOS não existe; fica a padrão e vale o campo estendido.
        if let Some(dos) = dos {
            opts = opts.last_modified_time(dos);
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        opts = opts.unix_permissions(meta.permissions().mode() & 0o777);
    }
    Ok(opts)
}

/// Cria `dest` (zip) com `sources` (arquivos e pastas) na raiz do zip.
pub fn compress_zip(sources: &[PathBuf], dest: &Path, mut progress: impl FnMut(u64, u64) -> bool) -> io::Result<()> {
    let part = dest.with_file_name(format!(".{}.arbor-part", name(dest)));
    let result = (|| {
        let mut files: Vec<(PathBuf, String, bool)> = Vec::new(); // (disco, nome no zip, é pasta)
        for s in sources {
            collect(s, &name(s), &mut files)?;
        }
        let total: u64 = files.iter().filter(|f| !f.2).filter_map(|f| fs::metadata(&f.0).ok()).map(|m| m.len()).sum();
        let _ = fs::remove_file(&part);
        let file = fs::OpenOptions::new().write(true).create_new(true).open(&part)?;
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).large_file(true);
        let mut done = 0;
        let mut buf = vec![0u8; 1 << 20];
        for (disk, inner, is_dir) in files {
            let opts = with_meta(opts, &disk)?;
            if is_dir {
                zip.add_directory(inner, opts).map_err(invalid)?;
                continue;
            }
            zip.start_file(inner, opts).map_err(invalid)?;
            let mut input = File::open(&disk)?;
            loop {
                let n = input.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                zip.write_all(&buf[..n])?;
                done += n as u64;
                if !progress(done, total) {
                    return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelado"));
                }
            }
        }
        let mut file = zip.finish().map_err(invalid)?;
        file.flush()?;
        file.sync_all()?;
        let _ = file.seek(io::SeekFrom::Start(0));
        if fs::symlink_metadata(dest).is_ok() {
            return Err(io::Error::new(io::ErrorKind::AlreadyExists, crate::msg::f("{} já existe", &[&name(dest)])));
        }
        fs::rename(&part, dest)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result
}

fn collect(path: &Path, inner: &str, out: &mut Vec<(PathBuf, String, bool)>) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if meta.is_dir() {
        out.push((path.to_path_buf(), format!("{inner}/"), true));
        for e in fs::read_dir(path)? {
            let e = e?;
            collect(&e.path(), &format!("{inner}/{}", e.file_name().to_string_lossy()), out)?;
        }
    } else if meta.is_file() {
        out.push((path.to_path_buf(), inner.to_string(), false));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(dir: &Path) -> PathBuf {
        let src = dir.join("src");
        fs::create_dir_all(src.join("docs/2025")).unwrap();
        fs::write(src.join("docs/2025/a.txt"), "aaa").unwrap();
        fs::write(src.join("leia.md"), "oi").unwrap();
        let zip = dir.join("pacote.zip");
        compress_zip(&[src.join("docs"), src.join("leia.md")], &zip, |_, _| true).unwrap();
        zip
    }

    #[test]
    fn zip_ida_e_volta() {
        let d = tempfile::tempdir().unwrap();
        let zip = sample(d.path());
        let mut root: Vec<_> = list(&zip, Path::new("")).unwrap().into_iter().map(|e| (e.name, e.is_dir)).collect();
        root.sort();
        assert_eq!(root, [("docs".to_string(), true), ("leia.md".to_string(), false)]);
        let inner = list(&zip, Path::new("docs/2025")).unwrap();
        assert_eq!(inner[0].name, "a.txt");
        assert_eq!(inner[0].size, 3);
        assert_eq!(inner[0].path, zip.join("docs/2025/a.txt"));

        let out = d.path().join("out");
        fs::create_dir(&out).unwrap();
        let created = extract(&zip, &[PathBuf::from("docs/2025")], &out, |_, _| true).unwrap();
        assert_eq!(created, vec![out.join("2025")]);
        assert_eq!(fs::read_to_string(out.join("2025/a.txt")).unwrap(), "aaa");
        let all = extract(&zip, &[], &out, |_, _| true).unwrap();
        assert_eq!(all.len(), 2);
        assert!(out.join("docs/2025/a.txt").exists());
    }

    #[test]
    fn zip_paralelo_extrai_tudo_igual_e_cancela() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("src");
        for i in 0..300 {
            let sub = src.join(format!("d{}", i % 7));
            fs::create_dir_all(&sub).unwrap();
            fs::write(sub.join(format!("f{i}.bin")), vec![(i % 251) as u8; 1000 + i]).unwrap();
        }
        fs::create_dir_all(src.join("vazia")).unwrap();
        let zip = d.path().join("m.zip");
        compress_zip(std::slice::from_ref(&src), &zip, |_, _| true).unwrap();
        let out = d.path().join("out");
        fs::create_dir(&out).unwrap();
        extract(&zip, &[], &out, |_, _| true).unwrap();
        for i in 0..300 {
            let got = fs::read(out.join(format!("src/d{}/f{i}.bin", i % 7))).unwrap();
            assert_eq!(got, vec![(i % 251) as u8; 1000 + i]);
        }
        assert!(out.join("src/vazia").is_dir());
        let out2 = d.path().join("out2");
        fs::create_dir(&out2).unwrap();
        let err = extract(&zip, &[], &out2, |_, _| false).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::Interrupted);
    }

    #[test]
    fn split_acha_o_compactado_no_caminho() {
        let d = tempfile::tempdir().unwrap();
        let zip = sample(d.path());
        assert_eq!(split(&zip.join("docs/2025")), Some((zip.clone(), PathBuf::from("docs/2025"))));
        assert_eq!(split(&zip), Some((zip.clone(), PathBuf::new())));
        assert_eq!(split(d.path()), None);
    }

    #[test]
    fn tar_gz_lista_e_extrai() {
        let d = tempfile::tempdir().unwrap();
        let tgz = d.path().join("x.tar.gz");
        {
            let enc = flate2::write::GzEncoder::new(File::create(&tgz).unwrap(), flate2::Compression::fast());
            let mut b = tar::Builder::new(enc);
            let data = b"conteudo";
            let mut h = tar::Header::new_gnu();
            h.set_size(data.len() as u64);
            h.set_mode(0o644);
            h.set_cksum();
            b.append_data(&mut h, "pasta/f.txt", &data[..]).unwrap();
            b.into_inner().unwrap().finish().unwrap();
        }
        assert_eq!(list(&tgz, Path::new("")).unwrap()[0].name, "pasta");
        let out = d.path().join("out");
        fs::create_dir(&out).unwrap();
        extract(&tgz, &[], &out, |_, _| true).unwrap();
        assert_eq!(fs::read_to_string(out.join("pasta/f.txt")).unwrap(), "conteudo");
    }

    #[test]
    fn sete_z_lista_e_extrai() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("src");
        fs::create_dir_all(src.join("pasta")).unwrap();
        fs::write(src.join("pasta/f.txt"), "sete").unwrap();
        let file = d.path().join("x.7z");
        sevenz_rust2::compress_to_path(&src, &file).unwrap();
        assert_eq!(list(&file, Path::new("")).unwrap()[0].name, "pasta");
        let out = d.path().join("out");
        fs::create_dir(&out).unwrap();
        extract(&file, &[PathBuf::from("pasta/f.txt")], &out, |_, _| true).unwrap();
        assert_eq!(fs::read_to_string(out.join("f.txt")).unwrap(), "sete");
    }

    #[test]
    fn extrair_dois_itens_com_o_mesmo_nome_nao_sobrescreve() {
        let d = tempfile::tempdir().unwrap();
        let zip_path = d.path().join("dup.zip");
        {
            let mut zip = zip::ZipWriter::new(File::create(&zip_path).unwrap());
            let opts = zip::write::SimpleFileOptions::default();
            zip.start_file("a/x.txt", opts).unwrap();
            std::io::Write::write_all(&mut zip, b"AAA").unwrap();
            zip.start_file("b/x.txt", opts).unwrap();
            std::io::Write::write_all(&mut zip, b"BBB").unwrap();
            zip.finish().unwrap();
        }
        let out = d.path().join("out");
        fs::create_dir(&out).unwrap();
        let inner: Vec<PathBuf> = vec![PathBuf::from("a/x.txt"), PathBuf::from("b/x.txt")];
        extract(&zip_path, &inner, &out, |_, _| true).unwrap();
        let mut conteudos: Vec<String> = fs::read_dir(&out).unwrap().map(|e| fs::read_to_string(e.unwrap().path()).unwrap()).collect();
        conteudos.sort();
        assert_eq!(conteudos, vec!["AAA".to_string(), "BBB".to_string()], "cada item precisa de destino próprio");
    }

    fn quando() -> SystemTime {
        SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_001)
    }

    fn data(p: &Path) -> SystemTime {
        fs::metadata(p).unwrap().modified().unwrap()
    }

    #[test]
    fn zip_ida_e_volta_guarda_a_data_dos_arquivos_e_pastas() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("projeto");
        fs::create_dir(&src).unwrap();
        fs::write(src.join("nota.txt"), "oi").unwrap();
        File::options().write(true).open(src.join("nota.txt")).unwrap().set_modified(quando()).unwrap();
        #[cfg(unix)]
        File::open(&src).unwrap().set_modified(quando()).unwrap();
        let zip = d.path().join("p.zip");
        compress_zip(&[src], &zip, |_, _| true).unwrap();
        let listed = list(&zip, Path::new("projeto")).unwrap();
        assert_eq!(listed[0].modified, Some(quando()), "a lista de dentro do zip mostra a data do arquivo");
        let out = d.path().join("out");
        fs::create_dir(&out).unwrap();
        extract(&zip, &[], &out, |_, _| true).unwrap();
        assert_eq!(data(&out.join("projeto/nota.txt")), quando());
        #[cfg(unix)]
        assert_eq!(data(&out.join("projeto")), quando());
    }

    #[cfg(unix)]
    #[test]
    fn script_continua_executavel_depois_do_zip_e_do_tar() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let script = d.path().join("instalar.sh");
        fs::write(&script, "#!/bin/sh\necho ok\n").unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        let zip = d.path().join("a.zip");
        compress_zip(std::slice::from_ref(&script), &zip, |_, _| true).unwrap();
        let tgz = d.path().join("a.tar.gz");
        let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(File::create(&tgz).unwrap(), flate2::Compression::fast()));
        tar.append_path_with_name(&script, "instalar.sh").unwrap();
        tar.into_inner().unwrap().finish().unwrap();
        for archive in [zip, tgz] {
            let out = tempfile::tempdir().unwrap();
            extract(&archive, &[], out.path(), |_, _| true).unwrap();
            let run = std::process::Command::new(out.path().join("instalar.sh")).output();
            assert_eq!(run.unwrap_or_else(|e| panic!("{}: {e}", archive.display())).stdout, b"ok\n");
        }
    }

    #[cfg(unix)]
    #[test]
    fn permissao_do_compactado_nunca_abre_alem_da_umask() {
        // umask 077: arquivo novo nasce 600, e um 777 no compactado só devolve a execução do dono.
        assert_eq!(restored_mode(0o600, 0o777, false), 0o700);
        // umask 022, script 755 e chave 600.
        assert_eq!(restored_mode(0o644, 0o755, false), 0o755);
        assert_eq!(restored_mode(0o644, 0o600, false), 0o600);
        // Só leitura no compactado: o dono ainda consegue editar e apagar.
        assert_eq!(restored_mode(0o644, 0o444, false), 0o644);
        assert_eq!(restored_mode(0o755, 0o555, true), 0o755);
    }

    #[test]
    fn data_ms_dos_do_zip_e_hora_local() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("dos.zip");
        let mut zip = zip::ZipWriter::new(File::create(&path).unwrap());
        let when = zip::DateTime::from_date_and_time(2024, 6, 15, 12, 30, 10).unwrap();
        zip.start_file("a.txt", zip::write::SimpleFileOptions::default().last_modified_time(when)).unwrap();
        zip.write_all(b"a").unwrap();
        zip.finish().unwrap();
        let modified = list(&path, Path::new("")).unwrap()[0].modified;
        assert_eq!(crate::entry::human_time(modified), "15/06/2024 12:30");
    }

    #[test]
    fn caminhos_perigosos_sao_ignorados() {
        assert_eq!(clean("../../etc/passwd"), None);
        assert_eq!(clean("/abs"), None);
        assert_eq!(clean("./a\\b"), Some(PathBuf::from("a/b")));
    }
}

#[cfg(test)]
mod rar_tests {
    #[test]
    fn iso_e_reconhecida_listada_e_extraida() {
        assert_eq!(format_of(Path::new("disco.ISO")), Some(Format::Iso));
        let d = tempfile::tempdir().unwrap();
        let iso = crate::iso::tests::build(d.path());
        assert_eq!(members(&iso).unwrap().len(), 3);
        let out = d.path().join("fora");
        fs::create_dir(&out).unwrap();
        extract(&iso, &[], &out, |_, _| true).unwrap();
        assert_eq!(fs::read(out.join("A.TXT")).unwrap(), b"ola\n!");
        assert_eq!(fs::read(out.join("SUB/B.BIN")).unwrap(), [1, 2, 3]);
    }

    use super::*;

    // Gerado pelo projeto rarchive (MIT) e conferido com o UnRAR oficial; sólido, com pastas e nomes Unicode.
    fn sample() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/amostra.rar")
    }

    #[test]
    fn rar_e_reconhecido_e_listado() {
        assert_eq!(format_of(Path::new("a/B.RAR")), Some(Format::Rar));
        let m = members(&sample()).unwrap();
        assert!(m.iter().any(|m| !m.is_dir && m.size > 0), "{m:?}");
    }

    #[test]
    fn rar_extrai_com_os_tamanhos_do_indice() {
        let d = tempfile::tempdir().unwrap();
        let out = extract(&sample(), &[], d.path(), |_, _| true).unwrap();
        assert!(!out.is_empty());
        let expected: u64 = members(&sample()).unwrap().iter().filter(|m| !m.is_dir).map(|m| m.size).sum();
        fn total(p: &Path) -> u64 {
            fs::read_dir(p).unwrap().flatten().map(|e| if e.path().is_dir() { total(&e.path()) } else { e.metadata().unwrap().len() }).sum()
        }
        assert_eq!(total(d.path()), expected);
    }

    #[test]
    fn rar_estragado_da_erro_e_nao_trava() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("ruim.rar");
        fs::write(&f, b"Rar!\x1a\x07\x00lixo").unwrap();
        assert!(members(&f).is_err());
        assert!(extract(&f, &[], d.path(), |_, _| true).is_err());
    }
}
