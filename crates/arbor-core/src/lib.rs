//! Núcleo do arbor, sem dependência de interface: listagem, ordenação, busca fuzzy e operações de arquivo.
//! Tudo aqui é testável sem janela e é o que o `arbor-bench` mede.

pub mod archive;
pub mod compare;
pub mod du;
pub mod dupes;
pub mod entry;
pub mod filename;
pub mod frecency;
pub mod fuzzy;
pub mod group;
pub mod index;
pub mod iso;
pub mod journal;
pub mod limiter;
pub mod lockers;
pub mod materialize;
pub mod msg;
pub mod ops;
pub mod rename;
pub mod scan;
pub mod search;
pub mod transfer;
pub mod treemap;
pub mod undo_log;
pub mod zip_peek;

pub use entry::{compare, count_of, human_count, human_size, human_time, sort_entries, Entry, Ext, Sort, SortKey};
pub use scan::{scan, scan_all, Snapshot};
