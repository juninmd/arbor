//! Todos os comandos do app: o mesmo catálogo serve atalhos, paleta (Ctrl+Shift+P) e dicas na interface.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmd {
    Open,
    OpenInNewTab,
    OpenDefault,
    OpenWith,
    Preview,
    Up,
    CursorUp,
    CursorDown,
    Back,
    Forward,
    Refresh,
    NewTab,
    CloseTab,
    ReopenTab,
    LockTab,
    DuplicateTab,
    CloseOtherTabs,
    CloseTabsLeft,
    CloseTabsRight,
    MoveTabLeft,
    MoveTabRight,
    NextTab,
    PrevTab,
    ToggleDual,
    SwitchPane,
    SyncNav,
    CompareDirs,
    SyncDirs,
    CopyToOther,
    MoveToOther,
    Copy,
    Cut,
    Paste,
    Undo,
    Redo,
    SelectAll,
    Rename,
    NewFolder,
    Extract,
    Compress,
    NewTextFile,
    NewZip,
    CreateShortcut,
    RunAsAdmin,
    NewWindow,
    InvertSelection,
    SelectMask,
    DeselectMask,
    SelectSameKind,
    Trash,
    DeleteNow,
    Restore,
    Purge,
    EmptyTrash,
    Filter,
    Search,
    ContentSearch,
    SaveSearch,
    FlatView,
    FindDuplicates,
    GlobalSearch,
    AddToShelf,
    ShowShelf,
    RemoveFromShelf,
    GoTo,
    Jump,
    ToggleHidden,
    ToggleExtensions,
    FolderSizes,
    NameIndex,
    Language,
    ToggleGrid,
    ColKind,
    ColSize,
    ColModified,
    ColCreated,
    ColDims,
    ZoomIn,
    ZoomOut,
    SortName,
    SortSize,
    SortModified,
    SortKind,
    GroupNone,
    GroupKind,
    GroupModified,
    GroupSize,
    ToggleTheme,
    ThemeArbor,
    ThemeAurora,
    ThemeLight,
    ThemeMidnight,
    ThemeGraphite,
    ThemeOcean,
    ThemeSunset,
    ThemeCanto,
    ThemeHuecoMundo,
    ThemeDracula,
    ThemeVidro,
    ThemeAuroraCanto,
    ThemeClaroCanto,
    ThemeExplorerClaro,
    ThemeExplorerEscuro,
    ThemeFinderClaro,
    ThemeFinderEscuro,
    ThemeAdwaitaClaro,
    ThemeAdwaitaEscuro,
    VerticalTabs,
    SidebarAutoHide,
    CopyPath,
    /// Pasta aberta (ou degrau clicado na barra de endereço), ignorando a seleção.
    CopyAddress,
    CopyAsMenu,
    CopyQuoted,
    CopyName,
    CopyStem,
    CopyDir,
    CopyRelative,
    CopyUrl,
    OpenInEditor,
    CopyListing,
    Terminal,
    OpenRemote,
    Reveal,
    WhoUses,
    CreateChecksums,
    CompareFiles,
    RotateRight,
    RotateLeft,
    SetWallpaper,
    VerifyChecksums,
    Pin,
    Eject,
    MapDrive,
    Details,
    Properties,
    DiskUsage,
    ToggleFps,
    Settings,
    SpeedTest,
    ToggleCopyVerify,
    CycleCopyLimit,
    ResumeCopy,
    CheckUpdates,
    ToggleAutoUpdate,
    EditKeys,
    ReloadKeys,
    EditColors,
    EditOpenRules,
    ReloadColors,
    SetDefault,
    UnsetDefault,
    ToggleRestore,
    SaveLayout,
    OpenLayout,
    Palette,
    /// Abrem o menu respectivo no mesmo lugar (usados como submenu dentro de outros menus).
    NewMenu,
    SortMenu,
    ViewMenu,
    ThemeMenu,
    ShortcutList,
    WindowMinimize,
    WindowMaximize,
    WindowClose,
}

pub const ALL: &[Cmd] = &[
    Cmd::Open,
    Cmd::OpenInNewTab,
    Cmd::OpenDefault,
    Cmd::OpenWith,
    Cmd::Preview,
    Cmd::Up,
    Cmd::CursorUp,
    Cmd::CursorDown,
    Cmd::Back,
    Cmd::Forward,
    Cmd::Refresh,
    Cmd::NewTab,
    Cmd::CloseTab,
    Cmd::ReopenTab,
    Cmd::LockTab,
    Cmd::DuplicateTab,
    Cmd::CloseOtherTabs,
    Cmd::CloseTabsLeft,
    Cmd::CloseTabsRight,
    Cmd::MoveTabLeft,
    Cmd::MoveTabRight,
    Cmd::NextTab,
    Cmd::PrevTab,
    Cmd::ToggleDual,
    Cmd::SwitchPane,
    Cmd::SyncNav,
    Cmd::CompareDirs,
    Cmd::SyncDirs,
    Cmd::CopyToOther,
    Cmd::MoveToOther,
    Cmd::Copy,
    Cmd::Cut,
    Cmd::Paste,
    Cmd::Undo,
    Cmd::Redo,
    Cmd::SelectAll,
    Cmd::Rename,
    Cmd::NewFolder,
    Cmd::Extract,
    Cmd::Compress,
    Cmd::NewTextFile,
    Cmd::NewZip,
    Cmd::CreateShortcut,
    Cmd::RunAsAdmin,
    Cmd::NewWindow,
    Cmd::InvertSelection,
    Cmd::SelectMask,
    Cmd::DeselectMask,
    Cmd::SelectSameKind,
    Cmd::Trash,
    Cmd::DeleteNow,
    Cmd::Restore,
    Cmd::Purge,
    Cmd::EmptyTrash,
    Cmd::Filter,
    Cmd::Search,
    Cmd::ContentSearch,
    Cmd::SaveSearch,
    Cmd::FlatView,
    Cmd::FindDuplicates,
    Cmd::GlobalSearch,
    Cmd::AddToShelf,
    Cmd::ShowShelf,
    Cmd::RemoveFromShelf,
    Cmd::GoTo,
    Cmd::Jump,
    Cmd::ToggleHidden,
    Cmd::ToggleExtensions,
    Cmd::FolderSizes,
    Cmd::NameIndex,
    Cmd::Language,
    Cmd::ToggleGrid,
    Cmd::ColKind,
    Cmd::ColSize,
    Cmd::ColModified,
    Cmd::ColCreated,
    Cmd::ColDims,
    Cmd::ZoomIn,
    Cmd::ZoomOut,
    Cmd::SortName,
    Cmd::SortSize,
    Cmd::SortModified,
    Cmd::SortKind,
    Cmd::GroupNone,
    Cmd::GroupKind,
    Cmd::GroupModified,
    Cmd::GroupSize,
    Cmd::ToggleTheme,
    Cmd::ThemeArbor,
    Cmd::ThemeAurora,
    Cmd::ThemeLight,
    Cmd::ThemeMidnight,
    Cmd::ThemeGraphite,
    Cmd::ThemeOcean,
    Cmd::ThemeSunset,
    Cmd::ThemeCanto,
    Cmd::ThemeHuecoMundo,
    Cmd::ThemeDracula,
    Cmd::ThemeVidro,
    Cmd::ThemeAuroraCanto,
    Cmd::ThemeClaroCanto,
    Cmd::ThemeExplorerClaro,
    Cmd::ThemeExplorerEscuro,
    Cmd::ThemeFinderClaro,
    Cmd::ThemeFinderEscuro,
    Cmd::ThemeAdwaitaClaro,
    Cmd::ThemeAdwaitaEscuro,
    Cmd::VerticalTabs,
    Cmd::SidebarAutoHide,
    Cmd::CopyPath,
    Cmd::CopyAddress,
    Cmd::CopyAsMenu,
    Cmd::CopyQuoted,
    Cmd::CopyName,
    Cmd::CopyStem,
    Cmd::CopyDir,
    Cmd::CopyRelative,
    Cmd::CopyUrl,
    Cmd::OpenInEditor,
    Cmd::CopyListing,
    Cmd::Terminal,
    Cmd::OpenRemote,
    Cmd::Reveal,
    Cmd::WhoUses,
    Cmd::CreateChecksums,
    Cmd::CompareFiles,
    Cmd::RotateRight,
    Cmd::RotateLeft,
    Cmd::SetWallpaper,
    Cmd::VerifyChecksums,
    Cmd::Pin,
    Cmd::Eject,
    Cmd::MapDrive,
    Cmd::Details,
    Cmd::Properties,
    Cmd::DiskUsage,
    Cmd::ToggleFps,
    Cmd::Settings,
    Cmd::SpeedTest,
    Cmd::ToggleCopyVerify,
    Cmd::CycleCopyLimit,
    Cmd::ResumeCopy,
    Cmd::CheckUpdates,
    Cmd::ToggleAutoUpdate,
    Cmd::EditKeys,
    Cmd::ReloadKeys,
    Cmd::EditColors,
    Cmd::EditOpenRules,
    Cmd::ReloadColors,
    Cmd::SetDefault,
    Cmd::UnsetDefault,
    Cmd::ToggleRestore,
    Cmd::SaveLayout,
    Cmd::OpenLayout,
    Cmd::ThemeMenu,
    Cmd::ShortcutList,
    Cmd::WindowMinimize,
    Cmd::WindowMaximize,
    Cmd::WindowClose,
];

impl Cmd {
    /// Cria, apaga ou muda algo na pasta aberta: não vale onde ela é só leitura (dentro de um compactado).
    pub fn writes_here(self) -> bool {
        matches!(
            self,
            Cmd::Cut
                | Cmd::Paste
                | Cmd::Rename
                | Cmd::NewFolder
                | Cmd::NewTextFile
                | Cmd::NewZip
                | Cmd::Trash
                | Cmd::DeleteNow
                | Cmd::MoveToOther
                | Cmd::Compress
                | Cmd::CreateShortcut
                | Cmd::CreateChecksums
        )
    }

    /// Rótulo no idioma atual (ver `i18n`).
    pub fn label(self) -> &'static str {
        crate::i18n::tr(self.mac_label().unwrap_or_else(|| self.pt_label()))
    }

    /// Nomes que o macOS usa para a mesma coisa (Finder, Lixo, Obter informações).
    fn mac_label(self) -> Option<&'static str> {
        if !crate::platform::mac() {
            return None;
        }
        Some(match self {
            Cmd::Reveal => "Mostrar no Finder",
            Cmd::Trash => "Mover para o Lixo",
            Cmd::Properties => "Obter informações",
            _ => return None,
        })
    }

    /// Rótulo em português, que é também a chave das traduções.
    pub fn pt_label(self) -> &'static str {
        match self {
            Cmd::Open => "Abrir",
            Cmd::OpenInNewTab => "Abrir em nova aba",
            Cmd::OpenDefault => "Abrir com o app do sistema",
            Cmd::OpenWith => "Abrir com…",
            Cmd::Preview => "Preview rápido",
            Cmd::Up => "Pasta acima",
            Cmd::CursorUp => "Mover o cursor para cima",
            Cmd::CursorDown => "Mover o cursor para baixo",
            Cmd::Back => "Voltar",
            Cmd::Forward => "Avançar",
            Cmd::Refresh => "Atualizar",
            Cmd::NewTab => "Nova aba",
            Cmd::CloseTab => "Fechar aba",
            Cmd::ReopenTab => "Reabrir aba fechada",
            Cmd::LockTab => "Travar/destravar aba",
            Cmd::DuplicateTab => "Duplicar aba",
            Cmd::CloseOtherTabs => "Fechar as outras abas",
            Cmd::CloseTabsLeft => "Fechar abas à esquerda",
            Cmd::CloseTabsRight => "Fechar abas à direita",
            Cmd::MoveTabLeft => "Mover aba para a esquerda",
            Cmd::MoveTabRight => "Mover aba para a direita",
            Cmd::NextTab => "Próxima aba",
            Cmd::PrevTab => "Aba anterior",
            Cmd::ToggleDual => "Painel duplo",
            Cmd::SwitchPane => "Trocar de painel",
            Cmd::SyncNav => "Navegação sincronizada nos dois painéis",
            Cmd::CompareDirs => "Comparar pastas (marca o que difere nos dois painéis)",
            Cmd::SyncDirs => "Sincronizar com o outro painel (copia o que falta ou é mais novo)",
            Cmd::CopyToOther => "Copiar para o outro painel",
            Cmd::MoveToOther => "Mover para o outro painel",
            Cmd::Copy => "Copiar",
            Cmd::Cut => "Recortar",
            Cmd::Paste => "Colar",
            Cmd::Undo => "Desfazer",
            Cmd::Redo => "Refazer",
            Cmd::SelectAll => "Selecionar tudo",
            Cmd::Rename => "Renomear",
            Cmd::NewFolder => "Nova pasta",
            Cmd::Extract => "Extrair (zip, 7z, tar)",
            Cmd::Compress => "Compactar em zip",
            Cmd::NewTextFile => "Novo documento de texto",
            Cmd::NewZip => "Nova pasta compactada (.zip)",
            Cmd::CreateShortcut => "Criar atalho",
            Cmd::RunAsAdmin => "Executar como administrador",
            Cmd::NewWindow => "Nova janela",
            Cmd::InvertSelection => "Inverter seleção",
            Cmd::SelectMask => "Selecionar por máscara (*.jpg)…",
            Cmd::DeselectMask => "Tirar da seleção por máscara…",
            Cmd::SelectSameKind => "Selecionar todos do mesmo tipo",
            Cmd::Trash => "Mover para a lixeira",
            Cmd::DeleteNow => "Excluir permanentemente",
            Cmd::Restore => "Restaurar",
            Cmd::Purge => "Excluir da Lixeira",
            Cmd::EmptyTrash => "Esvaziar Lixeira",
            Cmd::Filter => "Filtrar pasta (fuzzy)",
            Cmd::Search => "Buscar nesta pasta e subpastas",
            Cmd::ContentSearch => "Buscar dentro dos arquivos (conteúdo) desta pasta e subpastas",
            Cmd::SaveSearch => "Salvar esta busca na barra lateral",
            Cmd::FlatView => "Visão plana (todos os arquivos das subpastas)",
            Cmd::FindDuplicates => "Procurar arquivos duplicados nesta pasta e subpastas",
            Cmd::GlobalSearch => "Buscar no computador (Everything, Spotlight, locate)",
            Cmd::AddToShelf => "Pôr na cesta",
            Cmd::ShowShelf => "Abrir cesta",
            Cmd::RemoveFromShelf => "Tirar da cesta (fora dela: esvaziar)",
            Cmd::GoTo => "Ir para caminho",
            Cmd::Jump => "Pular para pasta frequente",
            Cmd::ToggleHidden => "Mostrar/ocultar arquivos ocultos",
            Cmd::ToggleExtensions => "Mostrar/ocultar extensões",
            Cmd::FolderSizes => "Ligar/desligar tamanho das pastas",
            Cmd::NameIndex => "Ligar/desligar índice de nomes (busca no computador)",
            Cmd::Language => "Idioma: alternar",
            Cmd::ToggleGrid => "Alternar lista/miniaturas",
            Cmd::ColKind => "Coluna Tipo",
            Cmd::ColSize => "Coluna Tamanho",
            Cmd::ColModified => "Coluna Modificado",
            Cmd::ColCreated => "Coluna Criado",
            Cmd::ColDims => "Coluna Dimensões",
            Cmd::ZoomIn => "Visualização maior",
            Cmd::ZoomOut => "Visualização menor",
            Cmd::SortName => "Ordenar por nome",
            Cmd::SortSize => "Ordenar por tamanho",
            Cmd::SortModified => "Ordenar por data",
            Cmd::SortKind => "Ordenar por tipo",
            Cmd::GroupNone => "Agrupar por: nenhum",
            Cmd::GroupKind => "Agrupar por tipo",
            Cmd::GroupModified => "Agrupar por data de modificação",
            Cmd::GroupSize => "Agrupar por tamanho",
            Cmd::ToggleTheme => "Próximo tema",
            Cmd::ThemeArbor => "Tema: Arbor",
            Cmd::ThemeAurora => "Tema: Aurora",
            Cmd::ThemeLight => "Tema: Alvorada",
            Cmd::ThemeMidnight => "Tema: Meia-noite",
            Cmd::ThemeGraphite => "Tema: Grafite",
            Cmd::ThemeOcean => "Tema: Marinho",
            Cmd::ThemeSunset => "Tema: Crepúsculo",
            Cmd::ThemeCanto => "Tema: Floresta",
            Cmd::ThemeHuecoMundo => "Tema: Obsidiana",
            Cmd::ThemeDracula => "Tema: Drácula",
            Cmd::ThemeVidro => "Tema: Cristal",
            Cmd::ThemeAuroraCanto => "Tema: Ametista",
            Cmd::ThemeClaroCanto => "Tema: Menta",
            Cmd::ThemeExplorerClaro => "Tema: Fluent Claro",
            Cmd::ThemeExplorerEscuro => "Tema: Fluent Escuro",
            Cmd::ThemeFinderClaro => "Tema: Finder Claro",
            Cmd::ThemeFinderEscuro => "Tema: Finder Escuro",
            Cmd::ThemeAdwaitaClaro => "Tema: Adwaita Claro",
            Cmd::ThemeAdwaitaEscuro => "Tema: Adwaita Escuro",
            Cmd::VerticalTabs => "Abas verticais",
            Cmd::SidebarAutoHide => "Ocultar barra lateral automaticamente",
            Cmd::CopyPath => "Copiar caminho",
            Cmd::CopyAddress => "Copiar endereço",
            Cmd::CopyAsMenu => "Copiar como",
            Cmd::CopyQuoted => "Copiar caminho entre aspas",
            Cmd::CopyName => "Copiar nome",
            Cmd::CopyStem => "Copiar nome sem extensão",
            Cmd::CopyDir => "Copiar caminho da pasta",
            Cmd::CopyRelative => "Copiar caminho relativo ao repositório",
            Cmd::CopyUrl => "Copiar como URL file://",
            Cmd::OpenInEditor => "Abrir no editor",
            Cmd::CopyListing => "Copiar listagem (tabela para planilha)",
            Cmd::Terminal => "Abrir terminal aqui",
            Cmd::OpenRemote => "Abrir repositório remoto no navegador",
            Cmd::Reveal => "Mostrar no gerenciador do sistema",
            Cmd::WhoUses => "Quem está usando este arquivo?",
            Cmd::CreateChecksums => "Criar soma SHA-256 dos arquivos",
            Cmd::CompareFiles => "Comparar dois arquivos (conteúdo)",
            Cmd::RotateRight => "Girar imagem para a direita",
            Cmd::RotateLeft => "Girar imagem para a esquerda",
            Cmd::SetWallpaper => "Definir como papel de parede",
            Cmd::VerifyChecksums => "Conferir somas SHA-256 (arquivo .sha256)",
            Cmd::Pin => "Fixar/desafixar na barra lateral",
            Cmd::Details => "Painel de detalhes",
            Cmd::Eject => "Ejetar",
            Cmd::MapDrive => "Mapear unidade de rede…",
            Cmd::Properties => "Propriedades",
            Cmd::DiskUsage => "Mapa de uso de disco desta pasta",
            Cmd::ToggleFps => "Mostrar/ocultar medidor de fps",
            Cmd::Settings => "Configurações…",
            Cmd::SpeedTest => "Teste de velocidade desta pasta",
            Cmd::ToggleCopyVerify => "Conferir cópias byte a byte (liga/desliga)",
            Cmd::CycleCopyLimit => "Limite de velocidade da cópia (alterna)",
            Cmd::ResumeCopy => "Retomar cópia interrompida",
            Cmd::CheckUpdates => "Procurar atualizações",
            Cmd::ToggleAutoUpdate => "Ligar/desligar atualização automática",
            Cmd::EditKeys => "Editar atalhos",
            Cmd::ReloadKeys => "Recarregar atalhos",
            Cmd::EditColors => "Editar filtros de cor (pintar nomes por máscara)",
            Cmd::EditOpenRules => "Editar abrir com por tipo (programa de cada extensão)",
            Cmd::ReloadColors => "Recarregar filtros de cor",
            Cmd::SetDefault => "Usar o arbor para abrir pastas (explorer padrão)",
            Cmd::UnsetDefault => "Voltar a abrir pastas no gerenciador do sistema",
            Cmd::ToggleRestore => "Ligar/desligar restaurar abas ao abrir",
            Cmd::SaveLayout => "Salvar layout (abas e painéis com um nome)",
            Cmd::OpenLayout => "Abrir layout salvo",
            Cmd::Palette => "Paleta de comandos",
            Cmd::NewMenu => "Novo",
            Cmd::SortMenu => "Classificar por",
            Cmd::ViewMenu => "Visualizar",
            Cmd::ThemeMenu => "Tema",
            Cmd::ShortcutList => "Atalhos do teclado",
            Cmd::WindowMinimize => "Minimizar janela",
            Cmd::WindowMaximize => "Maximizar ou restaurar",
            Cmd::WindowClose => "Fechar janela",
        }
    }

    /// Atalho mostrado na interface: o personalizado (arquivo `keys`), se houver, senão o de fábrica.
    pub fn shortcut(self) -> String {
        let sc = crate::keymap::custom(self).unwrap_or_else(|| self.default_shortcut());
        if crate::platform::mac() {
            crate::platform::glyphs(&sc)
        } else {
            sc
        }
    }

    /// Atalhos do macOS que diferem dos do Windows/Linux (o Finder usa ⌘⌫, ⌘↑, ⌘[ e ⌘⇧.).
    fn mac_shortcut(self) -> Option<String> {
        if !crate::platform::mac() {
            return None;
        }
        Some(
            match self {
                Cmd::Trash => "⌘+Backspace",
                Cmd::Purge => "⌘+Backspace",
                Cmd::DeleteNow => "⌘+Alt+Backspace",
                Cmd::Up => "⌘+↑",
                Cmd::Back => "⌘+[",
                Cmd::Forward => "⌘+]",
                Cmd::ToggleHidden => "⌘+Shift+.",
                Cmd::Properties => "⌘+I",
                Cmd::Open => "⌘+O",
                Cmd::Rename => "Enter",
                _ => return None,
            }
            .to_string(),
        )
    }

    pub fn default_shortcut(self) -> String {
        let m = if crate::platform::mac() { "⌘" } else { "Ctrl" };
        if let Some(sc) = self.mac_shortcut() {
            return sc;
        }
        match self {
            Cmd::Open => "Enter".into(),
            Cmd::OpenDefault => "Shift+Enter".into(),
            Cmd::Preview => "Espaço".into(),
            Cmd::Up => "Backspace".into(),
            Cmd::CursorUp | Cmd::CursorDown => String::new(),
            Cmd::Back => "Alt+←".into(),
            Cmd::Forward => "Alt+→".into(),
            Cmd::Refresh => "F5".into(),
            Cmd::NewTab => format!("{m}+T"),
            Cmd::CloseTab => format!("{m}+W"),
            Cmd::ReopenTab => format!("{m}+Shift+T"),
            Cmd::LockTab | Cmd::CloseOtherTabs | Cmd::CloseTabsLeft | Cmd::CloseTabsRight => String::new(),
            Cmd::DuplicateTab => format!("{m}+Shift+D"),
            Cmd::MoveTabLeft => "Alt+Shift+←".into(),
            Cmd::MoveTabRight => "Alt+Shift+→".into(),
            Cmd::NextTab => "Ctrl+Tab".into(),
            Cmd::PrevTab => "Ctrl+Shift+Tab".into(),
            Cmd::ToggleDual => "F3".into(),
            Cmd::SwitchPane => "Tab".into(),
            Cmd::SyncNav | Cmd::SyncDirs => String::new(),
            Cmd::CompareDirs => "Shift+F2".into(),
            Cmd::CopyToOther => "Shift+F5".into(),
            Cmd::MoveToOther => "Shift+F6".into(),
            Cmd::Copy => format!("{m}+C"),
            Cmd::Cut => format!("{m}+X"),
            Cmd::Paste => format!("{m}+V"),
            Cmd::Undo => format!("{m}+Z"),
            Cmd::Redo => format!("{m}+Y"),
            Cmd::SelectAll => format!("{m}+A"),
            Cmd::Rename => "F2".into(),
            Cmd::NewFolder => "F7".into(),
            Cmd::Extract => format!("{m}+E"),
            Cmd::Compress => format!("{m}+Shift+E"),
            Cmd::NewTextFile | Cmd::NewZip | Cmd::CreateShortcut | Cmd::RunAsAdmin | Cmd::SelectSameKind => String::new(),
            Cmd::InvertSelection => "Num *".into(),
            Cmd::SelectMask => "Num +".into(),
            Cmd::DeselectMask => "Num −".into(),
            Cmd::NewWindow => format!("{m}+N"),
            Cmd::Trash => "Delete".into(),
            Cmd::DeleteNow => "Shift+Delete".into(),
            Cmd::Restore | Cmd::EmptyTrash => String::new(),
            Cmd::Purge => "Delete".into(),
            Cmd::Filter => format!("{m}+F"),
            Cmd::Search => format!("{m}+Shift+F"),
            Cmd::ContentSearch => format!("{m}+Shift+G"),
            Cmd::SaveSearch => String::new(),
            Cmd::FlatView => format!("{m}+B"),
            Cmd::FindDuplicates => String::new(),
            Cmd::GlobalSearch => format!("{m}+Alt+F"),
            Cmd::AddToShelf | Cmd::ShowShelf | Cmd::RemoveFromShelf => String::new(),
            Cmd::GoTo => format!("{m}+L"),
            Cmd::Jump => format!("{m}+K"),
            Cmd::ToggleHidden => format!("{m}+H"),
            Cmd::ToggleExtensions | Cmd::FolderSizes | Cmd::NameIndex | Cmd::Language => String::new(),
            Cmd::ToggleGrid => format!("{m}+G"),
            Cmd::ZoomIn => format!("{m}+= / {m}+roda"),
            Cmd::ZoomOut => format!("{m}+- / {m}+roda"),
            Cmd::SortName => format!("{m}+1"),
            Cmd::SortSize => format!("{m}+2"),
            Cmd::SortModified => format!("{m}+3"),
            Cmd::SortKind => format!("{m}+4"),
            Cmd::ToggleTheme
            | Cmd::ThemeArbor
            | Cmd::ThemeAurora
            | Cmd::ThemeLight
            | Cmd::ThemeMidnight
            | Cmd::ThemeGraphite
            | Cmd::ThemeOcean
            | Cmd::ThemeSunset
            | Cmd::ThemeCanto
            | Cmd::ThemeHuecoMundo
            | Cmd::ThemeDracula
            | Cmd::ThemeVidro
            | Cmd::ThemeAuroraCanto
            | Cmd::ThemeClaroCanto
            | Cmd::ThemeExplorerClaro
            | Cmd::ThemeExplorerEscuro
            | Cmd::ThemeFinderClaro
            | Cmd::ThemeFinderEscuro
            | Cmd::ThemeAdwaitaClaro
            | Cmd::ThemeAdwaitaEscuro
            | Cmd::VerticalTabs
            | Cmd::SidebarAutoHide => String::new(),
            Cmd::CopyPath => format!("{m}+Shift+C"),
            Cmd::CopyAddress => String::new(),
            Cmd::CopyListing => String::new(),
            Cmd::CopyAsMenu => String::new(),
            Cmd::CopyQuoted => String::new(),
            Cmd::CopyName => String::new(),
            Cmd::CopyStem => String::new(),
            Cmd::CopyDir => String::new(),
            Cmd::CopyRelative => String::new(),
            Cmd::CopyUrl => String::new(),
            Cmd::OpenInEditor => String::new(),
            Cmd::Terminal => format!("{m}+'"),
            Cmd::OpenRemote
            | Cmd::Reveal
            | Cmd::OpenInNewTab
            | Cmd::Pin
            | Cmd::Eject
            | Cmd::MapDrive
            | Cmd::OpenWith
            | Cmd::ColKind
            | Cmd::ColSize
            | Cmd::ColModified
            | Cmd::ColCreated
            | Cmd::ColDims
            | Cmd::GroupNone
            | Cmd::GroupKind
            | Cmd::GroupModified
            | Cmd::GroupSize
            | Cmd::WhoUses
            | Cmd::CreateChecksums
            | Cmd::DiskUsage
            | Cmd::CompareFiles
            | Cmd::RotateRight
            | Cmd::RotateLeft
            | Cmd::SetWallpaper
            | Cmd::VerifyChecksums => String::new(),
            Cmd::Details => "Alt+P".into(),
            Cmd::Properties => "Alt+Enter".into(),
            Cmd::ToggleFps => "F12".into(),
            Cmd::Settings => format!("{m}+,"),
            Cmd::SpeedTest
            | Cmd::ToggleCopyVerify
            | Cmd::CycleCopyLimit
            | Cmd::ResumeCopy
            | Cmd::CheckUpdates
            | Cmd::ToggleAutoUpdate
            | Cmd::SetDefault
            | Cmd::UnsetDefault
            | Cmd::ToggleRestore
            | Cmd::SaveLayout
            | Cmd::OpenLayout
            | Cmd::EditKeys
            | Cmd::ReloadKeys
            | Cmd::EditColors
            | Cmd::EditOpenRules
            | Cmd::ReloadColors => String::new(),
            Cmd::Palette => format!("{m}+Shift+P"),
            Cmd::NewMenu | Cmd::SortMenu | Cmd::ViewMenu | Cmd::ThemeMenu | Cmd::ShortcutList => String::new(),
            Cmd::WindowMinimize | Cmd::WindowMaximize | Cmd::WindowClose => String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn f5_atualiza_e_a_copia_para_o_outro_painel_fica_no_shift() {
        if crate::platform::mac() {
            return;
        }
        assert_eq!(Cmd::Refresh.shortcut(), "F5");
        assert_eq!(Cmd::CopyToOther.shortcut(), "Shift+F5");
        assert_eq!(Cmd::MoveToOther.shortcut(), "Shift+F6");
    }
}
