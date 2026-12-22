<div align="center">

**[English](README.md)** · Português

<img src="docs/readme/pt/header.webp" alt="arbor: o explorer de arquivos que nunca espera pelo disco" width="100%" />

<br/>

[![Release](https://img.shields.io/github/v/release/juninmd/arbor?style=for-the-badge&color=8fe6ff&label=release&labelColor=0b1024)](https://github.com/juninmd/arbor/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/juninmd/arbor/ci.yml?style=for-the-badge&label=ci&labelColor=0b1024)](https://github.com/juninmd/arbor/actions/workflows/ci.yml)
[![Bench](https://img.shields.io/github/actions/workflow/status/juninmd/arbor/bench.yml?branch=main&style=for-the-badge&label=bench&labelColor=0b1024)](https://github.com/juninmd/arbor/actions/workflows/bench.yml)
[![Downloads](https://img.shields.io/github/downloads/juninmd/arbor/total?style=for-the-badge&color=8ff0c0&labelColor=0b1024)](https://github.com/juninmd/arbor/releases)
<br/>
[![Rust](https://img.shields.io/badge/Rust-nativo-dea584?style=for-the-badge&logo=rust&logoColor=white&labelColor=0b1024)](https://www.rust-lang.org)
[![iced](https://img.shields.io/badge/iced-0.14-b9a2ff?style=for-the-badge&labelColor=0b1024)](https://iced.rs)
[![Plataformas](https://img.shields.io/badge/Windows%20·%20Linux%20·%20macOS-eef1ff?style=for-the-badge&labelColor=0b1024)](#instalação)
[![License: MIT](https://img.shields.io/github/license/juninmd/arbor?style=for-the-badge&color=8ff0c0&labelColor=0b1024)](LICENSE)

<br/>

<img src="docs/readme/pt/hero.webp" alt="arbor com painel duplo: documentos à esquerda e fotos à direita, abas na barra de título" width="920" />

</div>

<table align="center">
  <tr>
    <td align="center" width="25%"><h3>0,3 ms</h3>até o primeiro quadro<br><sub>pasta com 100 mil itens</sub></td>
    <td align="center" width="25%"><h3>~120 ms</h3>listar, ler tamanho e data<br>e ordenar 100 mil arquivos<br><sub>3× o jeito comum</sub></td>
    <td align="center" width="25%"><h3>~1,5 ms</h3>por tecla no filtro fuzzy<br><sub>100 mil nomes, com ranking</sub></td>
    <td align="center" width="25%"><h3>0</h3>telemetria, contas<br>ou anúncios<br><sub>MIT, Windows · Linux · macOS</sub></td>
  </tr>
</table>

> **Abra uma pasta com 100 mil arquivos e ela já está na tela.** O primeiro quadro sai em menos de 1 ms, a pasta inteira
> chega ordenada em ~100 ms e o filtro fuzzy responde em ~1 ms por tecla. O número fica na tela, em cada pasta.
> **F5** atualiza qualquer visualização, e o tema padrão *Fluent Escuro* tem o visual limpo do Windows 11, com as animações suaves do arbor.

<div align="center">
<img src="docs/readme/pt/explorer.webp" alt="Tema padrão Fluent Escuro, inspirado no Windows 11: abas na barra de título, lista de arquivos e barra lateral" width="920" />
</div>

### Um app, três sistemas

| | Windows 10/11 | Linux | macOS 11+ |
|---|---|---|---|
| Download | `.zip` (portátil) | `.tar.gz` (x64, arm64) | `.zip` com `arbor.app` (Apple Silicon, Intel) |
| Atalhos | `Ctrl` | `Ctrl` | `⌘` e teclas do Finder |
| Busca no computador | Everything | `plocate` / `locate` | Spotlight |
| Lixeira | Lixeira do Windows | lixeira freedesktop | `~/.Trash` |
| Vidro | Aurora (Mica opcional) | Aurora + desfoque do compositor | Aurora (vibrancy opcional) |

Os três são compilados, testados e medidos pelo mesmo CI a cada push.

### Fluido por construção

As abas crescem e encolhem, o conteúdo surge ao trocar de aba, o painel de detalhes, os diálogos e os menus se
desdobram numa curva suave de desaceleração, e o relógio de quadros só roda enquanto algo se mexe (`ARBOR_NO_ANIM=1` ou a
chave *Animações* nas Configurações desliga tudo). O menu de contexto é moderno: uma fileira de ações rápidas
(recortar, copiar, renomear, lixeira) no topo, com os itens destrutivos em vermelho.

<div align="center">
<img src="docs/readme/pt/context-menu.webp" alt="Menu de contexto moderno: fileira de ícones de ações rápidas no topo e itens com atalhos" width="720" />
</div>

---

## O que é

arbor é um explorer de arquivos nativo e multiplataforma, escrito em Rust com [iced](https://iced.rs): **Windows, Linux e macOS**, com os mesmos recursos e a mesma velocidade.
Ele ataca o que mais irrita nos explorers de hoje: a barra lateral que demora 10 s, a pasta grande que congela a janela,
o F5 que não atualiza. A regra que guia tudo: **a interface nunca espera pelo disco.** Nada de I/O, decodificação ou
ordenação de lista grande roda na thread de interface.

O visual vem do protótipo *arbor Glass*: aurora ao fundo, cartões de vidro, uma cor por tipo de arquivo, a pílula de
seleção em gelo e íris e a velocidade visível ("N itens em X ms"). A janela é de vidro de verdade onde o sistema
deixa: transparência com desfoque do compositor no Linux; no macOS e no Windows o vidro é o da aurora, e o material do sistema (vibrancy, Mica) é experimental (`ARBOR_GLASS=1`; no macOS ainda cobre a interface, não use). `ARBOR_NO_GLASS=1` desliga o vidro no Linux. O escopo é enxuto de propósito, a lição do
Spacedrive: nada de nuvem, sincronização ou tags.

## Índice

[Telas](#telas) · [Funcionalidades](#funcionalidades) · [Desempenho](#desempenho) · [Instalação](#instalação) ·
[Atualização automática](#atualização-automática) · [Atalhos](#atalhos) · [Arquitetura](#arquitetura) ·
[Desenvolvimento](#desenvolvimento) · [Releases](#releases) · [Roteiro](#roteiro) · [Licença](#licença)

## Telas

Todas as imagens saem do arbor de verdade, com `scripts/readme-shots/run.sh`. Clique para ampliar.

### Pastas, visualizações e lugares

| **Este Computador**: pastas do usuário e discos com espaço livre | **Início**: fixados, frequentes e recentes |
|---|---|
| ![Este Computador: pastas do usuário e discos com espaço livre](docs/readme/pt/this-pc.webp) | ![Início: fixados, frequentes e recentes](docs/readme/pt/home.webp) |
| **Miniaturas** (`Ctrl+G`) | **Ícones extra grandes** (`Ctrl+roda`) |
| ![Miniaturas (Ctrl+G)](docs/readme/pt/thumbnails.webp) | ![Ícones extra grandes (Ctrl+roda)](docs/readme/pt/view-large.webp) |
| **Blocos** | **Conteúdo** |
| ![Blocos](docs/readme/pt/view-tiles.webp) | ![Conteúdo](docs/readme/pt/view-content.webp) |
| **Pastas abrem no lugar** (`→` / `←`) | **Agrupar por** tipo, data ou tamanho |
| ![Pastas abrem no lugar (→ / ←)](docs/readme/pt/nested.webp) | ![Agrupar por tipo, data ou tamanho](docs/readme/pt/groups.webp) |
| **Colunas** à escolha, com dimensões e data de criação | **Painel de detalhes** (`Alt+P`) |
| ![Colunas à escolha, com dimensões e data de criação](docs/readme/pt/columns.webp) | ![Painel de detalhes (Alt+P)](docs/readme/pt/details-pane.webp) |
| **Barra lateral** com fixados, buscas salvas e grupos recolhíveis | **Abas verticais** |
| ![Barra lateral com fixados, buscas salvas e grupos recolhíveis](docs/readme/pt/sidebar.webp) | ![Abas verticais](docs/readme/pt/vertical-tabs.webp) |
| **Tamanho das pastas** na coluna Tamanho | **Mapa de uso de disco** |
| ![Tamanho das pastas na coluna Tamanho](docs/readme/pt/folder-sizes.webp) | ![Mapa de uso de disco](docs/readme/pt/disk-map.webp) |
| **Filtros de cor** por máscara | **Compactados abrem como pasta** (zip, 7z, rar, tar, iso) |
| ![Filtros de cor por máscara](docs/readme/pt/color-filters.webp) | ![Compactados abrem como pasta (zip, 7z, rar, tar, iso)](docs/readme/pt/archive.webp) |

### Encontre qualquer coisa

| **Filtro fuzzy**: é só digitar | **Curinga** no filtro (`*.jpg;*.log`) |
|---|---|
| ![Filtro fuzzy: é só digitar](docs/readme/pt/filter-fuzzy.webp) | ![Curinga no filtro (.jpg;.log)](docs/readme/pt/filter-wildcard.webp) |
| **Busca na pasta e subpastas** (`Ctrl+Shift+F`) | **Busca no conteúdo** (`Ctrl+Shift+G`) |
| ![Busca na pasta e subpastas (Ctrl+Shift+F)](docs/readme/pt/search-folder.webp) | ![Busca no conteúdo (Ctrl+Shift+G)](docs/readme/pt/search-content.webp) |
| **Busca no computador** (`Ctrl+Alt+F`) | **Procurar duplicados**, comparados byte a byte |
| ![Busca no computador (Ctrl+Alt+F)](docs/readme/pt/search-computer.webp) | ![Procurar duplicados, comparados byte a byte](docs/readme/pt/duplicates.webp) |
| **Visão plana** (`Ctrl+B`) | **Cesta**: arquivos de várias pastas numa aba |
| ![Visão plana (Ctrl+B)](docs/readme/pt/flat-view.webp) | ![Cesta: arquivos de várias pastas numa aba](docs/readme/pt/basket.webp) |
| **Pastas frequentes** (`Ctrl+K`) | **Ir para caminho** com sugestões e comandos (`Ctrl+L`) |
| ![Pastas frequentes (Ctrl+K)](docs/readme/pt/jump.webp) | ![Ir para caminho com sugestões e comandos (Ctrl+L)](docs/readme/pt/address.webp) |

### Dois painéis

| **Comparar pastas** (`Shift+F2`) | **Sincronizar pastas**, sem apagar nada |
|---|---|
| ![Comparar pastas (Shift+F2)](docs/readme/pt/compare.webp) | ![Sincronizar pastas, sem apagar nada](docs/readme/pt/sync.webp) |
| **Navegação sincronizada** | **Arrastar e soltar** entre painéis, pastas e barra lateral |
| ![Navegação sincronizada](docs/readme/pt/sync-nav.webp) | ![Arrastar e soltar entre painéis, pastas e barra lateral](docs/readme/pt/drag.webp) |

### Preview com Espaço

| **Fotos**, com EXIF e tira de miniaturas | **Vídeo** |
|---|---|
| ![Fotos, com EXIF e tira de miniaturas](docs/readme/pt/preview-photo.webp) | ![Vídeo](docs/readme/pt/preview-video.webp) |
| **Áudio**, com capa, tags e forma de onda | **Mini player** com a pasta como playlist (`Shift+Espaço`) |
| ![Áudio, com capa, tags e forma de onda](docs/readme/pt/preview-audio.webp) | ![Mini player com a pasta como playlist (Shift+Espaço)](docs/readme/pt/mini-player.webp) |
| **Diff** de dois arquivos selecionados | **Código** com realce de sintaxe |
| ![Diff de dois arquivos selecionados](docs/readme/pt/diff.webp) | ![Código com realce de sintaxe](docs/readme/pt/preview-code.webp) |
| **Markdown** formatado | **PDF** |
| ![Markdown formatado](docs/readme/pt/preview-markdown.webp) | ![PDF](docs/readme/pt/preview-pdf.webp) |
| **Planilhas** e CSV | **Conteúdo de compactados** |
| ![Planilhas e CSV](docs/readme/pt/preview-sheet.webp) | ![Conteúdo de compactados](docs/readme/pt/preview-archive.webp) |
| **Fontes** | Esquema de **SQLite** |
| ![Fontes](docs/readme/pt/preview-font.webp) | ![Esquema de SQLite](docs/readme/pt/preview-database.webp) |

### Git, comandos e menus

| **Git na pasta**: branch, mudanças e marca por arquivo | **Paleta de comandos** (`Ctrl+Shift+P`) |
|---|---|
| ![Git na pasta: branch, mudanças e marca por arquivo](docs/readme/pt/git.webp) | ![Paleta de comandos (Ctrl+Shift+P)](docs/readme/pt/palette.webp) |
| **Menu da aba**: duplicar, travar, fechar as outras | **Menu Visualizar** |
| ![Menu da aba: duplicar, travar, fechar as outras](docs/readme/pt/tab-menu.webp) | ![Menu Visualizar](docs/readme/pt/view-menu.webp) |
| **Novo**: pasta, documento de texto ou zip | **Renomear no lugar** (`F2`) |
| ![Novo: pasta, documento de texto ou zip](docs/readme/pt/new-menu.webp) | ![Renomear no lugar (F2)](docs/readme/pt/rename.webp) |
| **Selecionar por máscara** (`Num +`) | **Propriedades** (`Alt+Enter`) |
| ![Selecionar por máscara (Num +)](docs/readme/pt/select-mask.webp) | ![Propriedades (Alt+Enter)](docs/readme/pt/properties.webp) |
| **Lixeira** com restaurar, e desfazer (`Ctrl+Z`) | **Layouts**: conjuntos de abas e painéis com nome |
| ![Lixeira com restaurar, e desfazer (Ctrl+Z)](docs/readme/pt/trash.webp) | ![Layouts: conjuntos de abas e painéis com nome](docs/readme/pt/layouts.webp) |
| **Configurações** (`Ctrl+,`) | **Atalhos**, todos editáveis |
| ![Configurações (Ctrl+,)](docs/readme/pt/settings.webp) | ![Atalhos, todos editáveis](docs/readme/pt/shortcuts.webp) |
| **10 idiomas** (Configurações em japonês) | **Menu de temas** |
| ![10 idiomas (Configurações em japonês)](docs/readme/pt/language.webp) | ![Menu de temas](docs/readme/pt/theme-menu.webp) |

### Os 19 temas

| Fluent Escuro (padrão) | Fluent Claro | Arbor |
|---|---|---|
| ![Fluent Escuro (padrão)](docs/readme/pt/theme-explorer-escuro.webp) | ![Fluent Claro](docs/readme/pt/theme-explorer-claro.webp) | ![Arbor](docs/readme/pt/theme-arbor.webp) |
| Aurora | Meia-noite | Grafite |
| ![Aurora](docs/readme/pt/theme-aurora.webp) | ![Meia-noite](docs/readme/pt/theme-meia-noite.webp) | ![Grafite](docs/readme/pt/theme-grafite.webp) |
| Marinho | Crepúsculo | Cristal |
| ![Marinho](docs/readme/pt/theme-oceano.webp) | ![Crepúsculo](docs/readme/pt/theme-por-do-sol.webp) | ![Cristal](docs/readme/pt/theme-vidro.webp) |
| Ametista | Floresta | Obsidiana |
| ![Ametista](docs/readme/pt/theme-aurora-canto.webp) | ![Floresta](docs/readme/pt/theme-canto.webp) | ![Obsidiana](docs/readme/pt/theme-hueco-mundo.webp) |
| Drácula | Finder Escuro | Finder Claro |
| ![Drácula](docs/readme/pt/theme-dracula.webp) | ![Finder Escuro](docs/readme/pt/theme-finder-escuro.webp) | ![Finder Claro](docs/readme/pt/theme-finder-claro.webp) |
| Adwaita Escuro | Adwaita Claro | Alvorada |
| ![Adwaita Escuro](docs/readme/pt/theme-adwaita-escuro.webp) | ![Adwaita Claro](docs/readme/pt/theme-adwaita-claro.webp) | ![Alvorada](docs/readme/pt/theme-claro.webp) |
| Menta |   |   |
| ![Menta](docs/readme/pt/theme-claro-canto.webp) |   |   |

## Funcionalidades

* **Instantâneo.** A pasta é lida numa thread própria; os primeiros 256 itens aparecem ordenados antes do resto ser
  lido, e a lista completa chega como um snapshot imutável. A lista é virtualizada: 200 mil arquivos custam o mesmo
  que 50.
* **Bonito em movimento.** Tema *Glass* com fontes Sora, Manrope e JetBrains Mono embutidas, ícones por tipo
  (pasta, imagem, código, documento, áudio, vídeo, compactado).
* **Temas:** cores sólidas e sem gradientes em três grupos. O padrão é o *Fluent Escuro* (cinza do Windows 11, acento azul;
  o *Fluent Claro* é o par claro). O tema automático segue o visual nativo de cada sistema (Windows → Fluent, macOS →
  Finder, Linux → Adwaita). Escuros: Arbor, Aurora, Meia-noite, Grafite, Marinho, Crepúsculo, Cristal, Ametista,
  Floresta, Obsidiana, Drácula, Fluent Escuro (padrão), Finder Escuro e Adwaita Escuro. Claros: Alvorada, Menta,
  Fluent Claro, Finder Claro e Adwaita Claro. As configurações salvas com os nomes antigos continuam valendo.
  Escolha pelo botão de paleta na barra de título ou pela paleta de comandos ("Tema: …", "Próximo tema"); fica
  salvo em `~/.config/arbor/settings`.
* **Janela própria**, no jeito do Explorer do Windows 11: abas na barra de título, faixa com endereço e barra de
  comandos, minimizar/maximizar/fechar, arrastar e redimensionar pelas bordas (`ARBOR_NATIVE_FRAME=1` volta para
  a moldura do sistema). **Abas verticais** opcionais (menu do tema ou "Abas verticais" na paleta). **Grupos da barra
  lateral recolhíveis e largura ajustável** (*Acesso rápido*, *Fixados*, *Buscas salvas*, *Este Computador*, *Rede e
  sistema*), lembrando o estado entre sessões.
* **Git na pasta:** em pastas de um repositório, a barra mostra a branch (`main +1 −0`), quantos itens estão modificados ou ocultos, e cada arquivo ganha a marca do seu estado. O `git` roda em segundo plano, só dentro de repositórios, e no Windows sem abrir janela de terminal.
* **Velocidade visível.** Cada pasta mostra quantos itens tem e quanto custou listar e ordenar; `F12` liga um medidor
  de fps com o pior quadro do último segundo.
* **Abre em "Este Computador"**, como o Explorer: pastas do usuário e discos/volumes com barra de uso e espaço
  livre. Subir da raiz de um disco volta para lá. O que falta para a paridade está em
  [docs/inventario-explorer-windows.md](docs/inventario-explorer-windows.md).
* **Início**: Acesso rápido (pastas fixadas e as mais visitadas) e Recentes (os últimos 30 arquivos abertos
  pelo arbor, salvos na pasta de configuração do arbor).
* **Rede**: computadores da rede local (Windows pelo serviço Navegador; Linux pelo `avahi-browse`, com
  `smbclient` para listar compartilhamentos e `gio` para montá-los).
* **Barra de comandos e menu de contexto** como no Explorer (Nova pasta, recortar, copiar, colar, renomear,
  excluir, Classificar, Visualizar), com itens apagados quando não se aplicam. **Fixar pastas** na barra lateral.
* **Agrupar por** tipo, data de modificação ("Hoje", "Ontem", "Semana passada"…) ou tamanho, pelo menu Classificar
  ou pelo botão direito na área vazia: em Detalhes cada grupo ganha um cabeçalho com a contagem.
* **Mouse como no Explorer:** retângulo de seleção a partir da área vazia; arrastar itens para uma pasta, a barra
  lateral ou o outro painel (mesmo disco move, outro disco copia; `Ctrl` copia, `Shift` move).
* **Painel duplo e abas** (`F3`, `Ctrl+T`, `Ctrl+W`, `Ctrl+Tab`), com histórico por aba (`Alt+←` / `Alt+→`; botão direito em Voltar/Avançar lista o histórico). O `›` da barra de endereço lista as subpastas daquele nível e cada pasta lembra ordenação e lista/grade.
* **Colunas**: botão direito no cabeçalho mostra/oculta Tipo, Tamanho, Modificado, Criado e Dimensões (PNG/JPEG); Criado e Dimensões ficam desligadas por padrão e são lidas só para as linhas visíveis; arraste a divisória para mudar a largura (`~/.config/arbor/columns`).
* **Tamanho das pastas** na coluna Tamanho (paleta: "Ligar/desligar tamanho das pastas"): somado em segundo plano
  depois da listagem, em paralelo, e cancelado ao trocar de pasta; ordenar por tamanho passa a considerar as pastas.
* **Índice de nomes** opt-in (paleta: "Ligar/desligar índice de nomes"): varre a pasta pessoal numa thread e guarda só os nomes em memória (arrays compactos, ~40 bytes por item); a "Busca no computador" passa a responder dele em qualquer sistema, sem Everything, Spotlight ou plocate. Só em memória: religar reconstrói; itens criados depois da varredura só aparecem ao religar.
* **Idiomas** (*languages*): português, English, español, français, Deutsch, italiano, русский, 简体中文, 日本語 e 한국어. Escolha em Configurações (Ctrl+,) → Aparência → Idioma, com efeito na hora, ou deixe em **Automático** para seguir o `LANG` do sistema (`zh_TW` usa o chinês simplificado; sem catálogo, inglês). A paleta tem "Idioma: alternar". Comandos, cabeçalhos, botões e a janela de Configurações estão traduzidos (as traduções novas não passaram por falante nativo); o resto da interface migra aos poucos para `i18n::tr`, e os testes barram catálogo incompleto e comando sem tradução. As fontes de chinês, japonês e coreano da interface vão embutidas (subconjunto do Noto Sans); nomes de arquivo nesses idiomas usam as fontes do sistema.
* **Mapa de uso de disco** (paleta: "Mapa de uso de disco desta pasta"): um retângulo por item, com área proporcional ao tamanho (treemap squarified); clique numa pasta para entrar, "Subir" para voltar, "Ir para a pasta" para abri-la na lista. Mede em segundo plano e junta os itens pequenos em "outros".
* **Abrir com…** (diálogo nativo no Windows, programa digitado no Linux/macOS) e **Ejetar** mídia removível.
* **Filtro fuzzy** em paralelo (`nucleo`, a engine do Helix): é só digitar. Cada letra a mais filtra só o resultado
  anterior.
* **Comparar e sincronizar pastas** no painel duplo, como no Total Commander: `Shift+F2` seleciona em cada lado o
  que só existe nele ou é mais novo (`Shift+F5` copia); "Sincronizar com o outro painel" copia tudo isso de uma vez,
  depois de confirmar, substituindo as versões antigas e sem apagar nada.
* **Layouts** (paleta: "Salvar layout" / "Abrir layout salvo"): o conjunto de abas e painéis guardado com um
  nome em `~/.config/arbor/layouts/`, para alternar entre "Trabalho", "Fotos"… como no Directory Opus.
* **Navegação sincronizada** no painel duplo (paleta: "Navegação sincronizada"): entrar numa subpasta de um
  lado entra na de mesmo nome do outro, e subir sobe os dois, como no Directory Opus.
* **Menu da aba** (botão direito): duplicar (`Ctrl+Shift+D`), **travar** (a aba fica na pasta dela; navegar a
  partir dela abre outra aba, e ela não fecha junto), fechar as outras, à esquerda ou à direita.
* **Busca no computador** (`Ctrl+Alt+F`): usa o índice que o sistema já tem, sem criar outro: Everything (`es.exe`)
  no Windows, Spotlight no macOS, `plocate`/`locate` no Linux. Os resultados abrem numa aba, com a pasta de cada um.
* **Cesta** (menu do item ou paleta: "Pôr na cesta", "Abrir cesta"): junta arquivos de várias pastas numa aba só,
  para copiar, mover ou compactar tudo de uma vez, como o Shelf do Files e as coleções do Directory Opus.
* **Visão plana** (`Ctrl+B`, como no Total Commander): a aba lista todos os arquivos da pasta e das subpastas,
  com a pasta de cada um embaixo do nome; dá para ordenar, filtrar e copiar como numa pasta comum.
* **Filtros de cor** (paleta: "Editar filtros de cor"): `*.log;*.tmp = cinza`, `*.pdf = #ff6b6b`… no arquivo
  `colors` pintam o nome de quem casa, como no XYplorer. É regra visual, não tag: nada é gravado nos arquivos.
* **Curinga e seleção por máscara**, como no Total Commander: `*.jpg;*.png` no filtro mostra só o que casa;
  `Num +` / `Num −` somam ou tiram da seleção por máscara, `Num *` inverte, e "Selecionar todos do mesmo tipo"
  está na paleta.
* **Paleta de comandos** (`Ctrl+Shift+P`) com todos os comandos e atalhos, e **pastas frequentes** (`Ctrl+K`): digite parte do nome de uma pasta já visitada e pule para ela.
* **Preview com Espaço** de imagens (todos os formatos do [Vislo](https://github.com/juninmd/vislo), com EXIF),
  texto e código (mais de 300 extensões e nomes como `Makefile`; UTF-8, UTF-16 e Windows-1252; JSON indentado),
  PDF, vídeo, áudio (duração, codecs e tags pelo `ffprobe`), capa de documentos do Office e OpenDocument, EPUB e
  CBZ, conteúdo de compactados (ZIP, 7z, RAR, TAR, ISO, JAR, APK...), os primeiros bytes em hexadecimal para o
  resto e resumo de pastas. **Miniaturas** (`Ctrl+G`) de imagens (inclusive PSD e RAW), capa de áudio (MP3, FLAC,
  M4A, OGG, Opus...), vídeo, PDF e documentos, com cache em disco limitado a 512 MB. Vídeo, PDF e capas de áudio
  usam o Quick Look no macOS e, no Linux e no Windows, o `ffmpeg` e o `pdftoppm` (Poppler) se estiverem no PATH;
  sem eles, fica o ícone do tipo.
* **Mais tipos no preview:** fontes (amostra desenhada), esquema de SQLite, executáveis (sistema e arquitetura),
  modelos STL/OBJ, torrents, plist binário e arquivos comprimidos sozinhos (`.gz`, `.bz2`, `.zst`, `.xz`).
* **Tocar dentro do preview:** áudio (com forma de onda), vídeo e GIF animado, com `P` para tocar ou pausar, `J`/`L`
  para saltar 10 s e barra de posição. Precisa do `ffmpeg` (com o `ffplay`, para o som) no PATH.
* **Copiar listagem** (menu da área vazia ou paleta): os itens visíveis, ou só os selecionados, como tabela
  (nome, tipo, tamanho em bytes, data, caminho) que cola direto numa planilha.
* **Busca no conteúdo** (`Ctrl+Shift+G`): abre uma aba com os arquivos de texto da pasta e das subpastas que contêm o
  texto (sem diferenciar maiúsculas; binários e arquivos acima de 32 MB são pulados). Usa o motor do ripgrep.
* **Tamanho de pasta confiável:** a soma não entra em outro dispositivo (rede, autofs, FUSE, discos montados dentro
  da pasta) e mostra `?` ou `≥ N` quando algo não pôde ser lido.
* **`?`** abre a paleta com todos os comandos e atalhos; no arquivo `keys`, `preset = vim` liga Alt+H/J/K/L.
* **Procurar duplicados** (paleta): abre uma aba com os arquivos repetidos da pasta e das subpastas, do que mais
  desperdiça espaço para o que menos. Compara tamanho, depois hash e por fim byte a byte: nunca acusa falso positivo.
* **Diff de dois arquivos na prévia:** selecione dois arquivos de texto da mesma extensão e aperte `Espaço` para ver as
  linhas removidas e adicionadas, como no `git diff` (o mais antigo é o lado `-`; `X` inverte). O menu de contexto e a
  paleta ("Comparar dois arquivos") aceitam extensões diferentes ou um arquivo em cada painel. `E` abre o Meld, WinMerge,
  KDiff3, VS Code… (ou o programa de `diff =` em `settings`), que também recebe os binários que diferem.
* **Somas SHA-256** (paleta): "Criar soma SHA-256" grava `nome.sha256` (ou `checksums.sha256` para vários) no
  formato do `sha256sum`; "Conferir somas" diz quais arquivos mudaram ou sumiram.
* **Cópia confiável:** grava em `.nome.arbor-part`, confere o tamanho e só então renomeia. Cancelar nunca deixa
  arquivo pela metade. **Desfazer** (`Ctrl+Z`) para copiar, mover, renomear, nova pasta e lixeira.
* **Arraste as abas** na barra de título para reordená-las (`Alt+Shift+←` / `Alt+Shift+→` pelo teclado); soltar uma
  abaixo da barra abre a pasta dela numa janela nova.
* **Pastas abrem no lugar** na lista em Detalhes: a seta ao lado da pasta (ou `→` / `←`) mostra o conteúdo recuado, e o
  que estava aberto continua aberto ao voltar ou atualizar. `Enter` continua entrando na pasta.
* **Buscas salvas** (paleta: "Salvar esta busca na barra lateral"): a busca da aba vira um item da barra lateral e um
  clique a refaz. Só a consulta é gravada, em `~/.config/arbor/searches`.
* **Desfazer sobrevive ao reiniciar:** as últimas 20 operações (até 7 dias) ficam em `~/.config/arbor/undo`, então o
  `Ctrl+Z` ainda devolve o que foi para a lixeira antes de fechar o arbor. O refazer vale só na sessão.
* **Atualiza sozinho** a partir das releases deste repositório, com o SHA-256 conferido antes de trocar o executável.
* Teclas no estilo Total Commander, arrastar arquivos para a janela, pasta atualizada sozinha quando muda no disco,
  e duplo clique numa imagem abre o Vislo, se estiver instalado.

## Desempenho

As metas do [plano](https://claude.ai/artifact/6pz11DwuP4WwtAohDcULDT) são testes: o workflow
[`bench`](.github/workflows/bench.yml) roda o `arbor-bench suite --check` em Linux a cada PR (e em Windows, Linux e macOS
a cada push em `main` e em execução manual) e falha se uma meta for estourada. Os números abaixo foram medidos em
6/12/2026 (v0.42.0), num Linux de 4 núcleos (Xeon 2,3 GHz, VM de nuvem, `/tmp`), numa pasta com 100.064 itens gerada pelo
próprio `arbor-bench gen`. Faixa de 4 execuções do `suite` e mediana:

| Medida | arbor (mediana, faixa) | Meta |
|---|---:|---:|
| Primeiro quadro (256 itens ordenados) | **0,3 ms** (0,28–0,51) | < 50 ms |
| Pasta completa: listar, ler metadados e ordenar | **102 ms** (91–118) | < 400 ms |
| Reordenar 100 mil itens por tamanho | **14 ms** (13–16) | < 50 ms |
| Filtro fuzzy por tecla, 100 mil nomes | **1,1 ms** (0,99–1,24) | < 8 ms (um quadro a 120 Hz) |
| Memória da lista (100 mil itens) | **18,9 MB** | < 40 MB (app inteiro) |

O próprio `suite` mede o "jeito comum" (listar com `std::fs` e ordenar por texto) em 331–357 ms: o arbor fica 3× a 3,7× mais rápido.

### Contra as ferramentas de sempre

Mesma pasta, mesma máquina, [hyperfine](https://github.com/sharkdp/hyperfine) com aquecimento
([`scripts/bench-compare.sh`](scripts/bench-compare.sh)), média de duas execuções do script. Explorers gráficos não têm
modo de linha de comando, então a comparação justa é com quem faz o mesmo trabalho: listar, ler tamanho e data de cada
arquivo e ordenar.

| Listar 100 mil arquivos | Tempo (faixa entre 2 execuções) | |
|:---|---:|---:|
| **arbor** (listar + stat + ordem natural) | **113–140 ms** | 1,0× |
| `fd` 9.0 (só nomes, sem ler metadados) | 103–116 ms | 0,7–1,0× |
| `find -printf` tamanho e data (sem ordenar) | 227–232 ms | ~1,7–2,0× |
| `ls -l --sort=version` (GNU) | 547–556 ms | ~4–4,8× |
| `eza -l` 0.18 | 882–928 ms | ~6,6–7,8× |

| Filtrar 100 mil nomes por "vislo" (processo inteiro) | Tempo (faixa entre 2 execuções) | |
|:---|---:|---:|
| **arbor** (`nucleo` em paralelo) | **12–16 ms** | 1,0× |
| `fzf --filter` 0.44 | 29 ms | 1,9–2,5× |

O arbor lê metadados e ordena e mesmo assim fica na faixa do `fd`, que só lê nomes (numa das duas execuções o `fd`
ganhou por ~40 ms; na outra empataram). A variação entre execuções numa VM de nuvem chega a 25%: use as razões, não os
milissegundos. **Não medido aqui:** Windows e macOS (os números de cada plataforma ficam no resumo do job
[bench](https://github.com/juninmd/arbor/actions/workflows/bench.yml), que compara também com `dir` e `Get-ChildItem`),
fluidez de quadros em GPU real (a máquina de teste não tem GPU) e disco NVMe.

### Por que é rápido

* **Metadados em paralelo.** Os nomes saem do disco num passe só (`getdents` / `FindNextFile`) e o `stat` de cada
  arquivo roda em todos os núcleos (`rayon`). No Windows os metadados já vêm da enumeração.
* **Ordem natural sem comparar texto.** Cada nome ganha uma chave em bytes, calculada uma vez, em que `img2` vem antes de
  `img10`; ordenar 100 mil nomes vira `memcmp` em paralelo.
* **mimalloc.** A listagem cria centenas de milhares de alocações pequenas em várias threads; com o alocador do sistema
  elas disputam o mesmo lock e a mesma pasta levava 4× mais (360 ms contra 91 ms).
* **Snapshots imutáveis.** A interface recebe um `Arc<Vec<Entry>>` pronto, nunca uma mensagem por arquivo; ao
  atualizar uma pasta aberta, a lista antiga fica na tela até a nova estar completa.
* **Gerações.** Cada listagem carrega a geração da aba; sair da pasta descarta o resultado e para a thread.

## Linha de comando

`arbor --json ls [pasta] [--all]` imprime um objeto JSON por linha (`name`, `path`, `kind`, `size`, `modified` em segundos Unix, `hidden`; `modified` é `null` se o sistema não informa a data), na ordem natural da interface. Sem janela; sai com 1 se a pasta não abre e 2 se o uso estiver errado.

## Instalação

Baixe o arquivo da sua plataforma na [última release](https://github.com/juninmd/arbor/releases/latest):

| Sistema | Arquivo | Como abrir |
|---|---|---|
| Windows 10/11 (x64) | `arbor-<versão>-windows-x86_64.zip` | descompacte e abra `arbor.exe` (portátil) |
| macOS 11+ (Apple Silicon / Intel) | `arbor-<versão>-macos-aarch64.zip` / `-x86_64.zip` | arraste `arbor.app` para Aplicativos; na 1ª vez, botão direito → Abrir |
| Linux (x64 / arm64) | `arbor-<versão>-linux-x86_64.tar.gz` / `-aarch64.tar.gz` | descompacte e rode `./arbor`; o `.desktop` e o ícone vêm junto |

Cada release traz também os binários puros (`arbor-<versão>-<so>-<arq>`), que são o que a atualização automática
baixa, e o `SHA256SUMS.txt`. A proveniência de cada binário é assinada no CI:

```sh
gh attestation verify arbor-<versão>-linux-x86_64 --repo juninmd/arbor
```

No Linux, o sistema precisa das bibliotecas de janela de sempre (`libxkbcommon-x11`, Vulkan ou OpenGL). Para compilar:

```sh
cargo run --release            # abre na pasta pessoal
cargo run --release -- ~/Fotos # ou numa pasta específica
```

## Atualização automática

O arbor se atualiza a partir das releases deste repositório, com a mesma abordagem do Vislo:

```
abriu + 4 s / a cada 6 h ──► GET releases/latest ──► tag mais nova? ──► aviso "arbor X disponível"
                                                                            │ Atualizar e reiniciar
   arbor novo abre ◄── troca o executável ◄── SHA-256 confere? ◄── baixa arbor-X-<so>-<arq>
```

* A verificação roda alguns segundos depois da janela abrir, então nunca atrasa a abertura. A paleta tem
  *Procurar atualizações* e *Ligar/desligar atualização automática*; `ARBOR_NO_UPDATE=1` também desliga.
* Só HTTPS e só links de `github.com/juninmd/arbor/releases/download/`; o binário é comparado com o
  `SHA256SUMS.txt` da release e descartado se não bater. Com a chave de assinatura configurada
  (`scripts/update-sign.mjs keygen`, metade pública em `src/update/update-pubkey.hex`, privada no segredo
  `ARBOR_UPDATE_SIGNING_KEY`), o `SHA256SUMS.txt` também precisa de uma assinatura ed25519 válida
  (`SHA256SUMS.txt.sig`): uma release adulterada não consegue trocar o binário e a soma juntos.
* O download mostra o progresso e pode ser cancelado. Os arquivos ficam numa pasta própria com nome imprevisível no
  cache do usuário, apagada ao fim (e as esquecidas, depois de 24 h).
* A troca usa [`self-replace`](https://crates.io/crates/self-replace), que funciona com o executável aberto também no
  Windows. Cópias em pastas sem permissão de escrita (instaladas pelo sistema) recebem o link da release em vez disso.

## Atalhos

| Tecla | Ação |
|---|---|
| `Enter` / duplo clique | Abrir |
| `Shift+Enter` | Abrir com o app do sistema |
| `Espaço` | Preview (as setas trocam o arquivo); com dois arquivos da mesma extensão, o diff |
| `Shift+Espaço` | Toca áudio ou vídeo direto no mini player, com a pasta como playlist |
| `Backspace` | Pasta acima |
| digitar | Filtrar a pasta (`Esc` limpa); com `*` ou `?` vira curinga (`*.jpg;*.png`) |
| `Num +` / `Num −` / `Num *` | Selecionar / tirar da seleção por máscara / inverter seleção |
| `Ctrl+Shift+F` / `Ctrl+Enter` no filtro | Buscar nesta pasta e em todas as subpastas (palavras ou `*.pdf`) |
| `Ctrl+Alt+F` | Buscar no computador inteiro (Everything no Windows, Spotlight no macOS, plocate no Linux) |
| `Ctrl+B` | Visão plana: todos os arquivos das subpastas numa lista só (de novo volta) |
| `Ctrl+Shift+P` | Paleta de comandos |
| `Ctrl+K` | Pular para pasta frequente |
| `Ctrl+L`, `Alt+D`, `F4` (ou duplo clique no caminho) | Ir para caminho (aceita `~`; `Tab` completa a pasta). Com prefixo vira comando: `>tema` executa um comando da paleta, `?nome` busca na pasta, `??nome` no computador, `@texto` procura dentro dos arquivos, `+nota.txt` cria um arquivo e `+pasta/` uma pasta. Programas do PATH (`code .`) também rodam |
| `Ctrl+Shift+D` | Duplicar aba (botão direito na aba: travar, fechar as outras / à esquerda / à direita) |
| `Ctrl+Shift+T` | Reabrir aba fechada (a paleta tem *Restaurar abas ao abrir*) |
| `F3` / `Tab` | Painel duplo / trocar de painel |
| `Ctrl+N` | Nova janela |
| botões laterais do mouse | Voltar / avançar |
| `F5` (ou `Ctrl+R`) | Atualizar a pasta, em qualquer visualização (lista, grade, Início, Este Computador, busca, Lixeira) |
| `Shift+F5` / `Shift+F6` | Copiar / mover para o outro painel |
| `Shift+F2` | Comparar as pastas dos dois painéis (seleciona o que difere) |
| `F2` / `F7` / `Delete` | Renomear / nova pasta / lixeira |
| `Shift+Delete` | Excluir permanentemente (pede confirmação) |
| `Ctrl+Z` | Desfazer |
| `Ctrl+E` / `Ctrl+Shift+E` | Extrair compactado / compactar em zip (zip, 7z, rar, iso (só leitura) e tar abrem como pasta com `Enter`) |
| `Ctrl+G` / `Ctrl+H` | Miniaturas / ocultos |
| `Ctrl+roda`, `Ctrl+=` / `Ctrl+-` | Troca a visualização: Conteúdo ← Detalhes → Lista → Blocos → ícones pequenos, médios, grandes, extra grandes |
| `Ctrl+1` … `Ctrl+4` | Ordenar por nome, tamanho, data, tipo |
| botão direito, `Shift+F10`, tecla Menu | Menu de contexto do item ou da pasta |
| `Alt+P` (ou `Alt+Shift+P`) / `Alt+Enter` | Painel de detalhes com preview / propriedades |
| `F12` | Medidor de fps |
| `Ctrl+Shift+C` | Copiar caminho |
| ``Ctrl+' `` | Terminal nesta pasta |

No macOS, `Ctrl` vira `⌘`. Para trocar qualquer atalho, use *Editar atalhos* na paleta: abre o arquivo `keys` (uma linha `Tecla = Comando` por atalho) e *Recarregar atalhos* aplica sem reiniciar.

## Arquitetura

Um workspace em camadas. A regra: a interface só recebe snapshots prontos para desenhar.

```
crates/arbor-core    sem interface, testável: listagem, ordem natural, busca fuzzy, operações/desfazer, arquivos compactados, duplicados, treemap
crates/arbor-bench   benchmarks reproduzíveis (gen, suite --check, list, filter, dupes, copy, extract, churn)
src/                 o app iced
  main.rs            entrada da CLI, janela e encaminhamento de instância única
  cli.rs             listagem legível por máquina `--json ls`
  app.rs / app/      estado e update: navegação, seleção, atalhos, tarefas, configurações (módulos por área)
  view.rs / view/    interface: lista virtualizada, grade de miniaturas, paleta, preview, doca (views por área)
  theme.rs           tokens do protótipo Glass: cores, fontes, raios, estilos e ícones
  aurora.rs          a aurora do protótipo (manchas gelo, íris, rosa e menta) pintada numa textura
  glass.rs           vidro nativo: vibrancy no macOS, transparência no Linux
  listing.rs         ponte entre a listagem do arbor-core e o iced
  update/            atualização automática (GitHub Releases, SHA-256, assinatura ed25519, self-replace)
  media.rs / media/  pipeline de preview: texto, documentos, imagens, áudio/vídeo/PDF, fontes, SQLite, compactados
  thumbs/            miniaturas: imagens (vislo-core), capa de áudio, vídeo e PDF (ffmpeg, pdftoppm, Quick Look)
  watch.rs           pasta atualizada sozinha (notify)
  launch.rs          abrir arquivos/apps, terminal, registro como explorer padrão
  commands.rs        catálogo de comandos e atalhos
  session.rs, layouts.rs, pins.rs, folder_views.rs, saved_searches.rs  estado persistido da interface
```

Decisões tomadas a partir do plano: **ficar no iced** (o GPUI só entra se a meta de 120 fps falhar), **as três
plataformas no mesmo ritmo** e **índice global desligado por padrão** quando ele chegar.

## Desenvolvimento

A versão do Rust está fixada em [`rust-toolchain.toml`](rust-toolchain.toml): o `rustup` instala a mesma no CI e
na sua máquina, e um lint novo do Clippy só chega quando ela sobe num commit próprio.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked                         # núcleo, app e updater
cargo deny check                                        # vulnerabilidades, licenças e origens (deny.toml)
node --test scripts/*.test.mjs                          # planejador de release e assinatura da atualização
cargo run --release -p arbor-bench -- suite /tmp/bench-100k --check
scripts/bench-compare.sh /tmp/bench-100k                # contra ls, eza, find, fd, fzf
```

## Releases

Todo push em `main` vira uma release, sem passos manuais ([`release.yml`](.github/workflows/release.yml)):

1. O CI roda (fmt, clippy, cargo-deny, testes nas três plataformas).
2. A próxima versão sai dos [commits semânticos](https://www.conventionalcommits.org) desde a maior tag `vX.Y.Z`
   (`feat` → minor, `fix` e demais → patch, `!` → major).
3. Windows x64, Linux x64 e arm64, macOS Apple Silicon e Intel são construídos e empacotados; o `SHA256SUMS.txt` é
   escrito e a proveniência é assinada.
4. `chore(release): vX.Y.Z` é commitado e tagueado, e a release sai com notas agrupadas por tipo.
5. As cópias abertas veem a release e oferecem *Atualizar e reiniciar*.

## Roteiro

| Fase | Entrega | Estado |
|---|---|---|
| 0. Base | workspace, `arbor-core`, benchmark de 100 mil arquivos no CI, tema do protótipo | ✅ |
| 1. Velocidade | listagem paralela, ordem natural por bytes, filtro paralelo e incremental, mimalloc | ✅ |
| 2. Beleza | tema Glass, fontes, ícones por tipo, selo de ms e medidor de fps; vidro nativo no macOS e Linux; Mica no Windows e animações com mola | 🟡 |
| 3. Poder | fila de operações com pausa, desfazer persistente, navegar em .zip/.7z/.tar, instância única | ✅ |
| 4. Busca global | índice do sistema (Everything, Spotlight, locate) ✅; índice próprio (MFT/USN) | 🟡 |

## Licença

[MIT](LICENSE). As fontes em `assets/fonts` (Sora, Manrope, JetBrains Mono e subconjuntos de Noto Sans SC/KR para a interface em chinês, japonês e coreano) são distribuídas sob a
[SIL Open Font License](assets/fonts/OFL.txt).
