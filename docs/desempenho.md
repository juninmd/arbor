# Desempenho

Medidas reproduzíveis (máquina de 4 núcleos, Linux, Xvfb com renderizador por software: valem para comparar
antes/depois, não como número absoluto de quadros).

| Comando | O que mede |
|---|---|
| `cargo run -p arbor-bench --release -- suite <pasta> --check` | primeiro quadro, listagem, ordenação, filtro, memória (100 mil itens) |
| `cargo run -p arbor-bench --release -- extract [pasta] [n]` | extrai um .zip de n arquivos pequenos (10 mil): arbor × `unzip` |
| `cargo run -p arbor-bench --release -- churn <pasta> [s]` | pasta que muda sem parar: leituras e CPU, política antiga × atual |
| `scripts/bench-gui.sh <pasta-com-fotos>` | app real: miniaturas a frio e com cache, CPU, memória, rolagem rápida (`ARBOR_BIN` troca o binário; precisa de Xvfb e `python-xlib`) |
| `scripts/bench-ui-thread.py <arbor> <pasta>` | app real: CPU da thread da interface por movimento de mouse, seta e rolagem, com e sem seleção |

## Resultados (PR de desempenho 1)

| Cenário | Antes | Depois |
|---|---:|---:|
| 1ª tela de 1500 fotos, cache vazio: miniaturas geradas | 89 | 49 (só as visíveis) |
| Rolagem rápida (300 passos): miniaturas geradas além da 1ª tela | 136 | 59 |
| Pasta de 100 mil itens com escrita contínua (8 s): leituras | 21 | 12 |
| Idem: CPU | 84 % de 1 núcleo | 62 % |

Sob Xvfb não há GPU: o arbor cai no renderizador `tiny-skia`, que domina o CPU da thread da interface
(gradiente e imagem esticada da aurora). Medir quadros de verdade exige uma GPU.

## Duplicados (PR de desempenho 2)

`arbor-bench dupes <pasta>`: 800 conteúdos × 2 cópias de ~400 KB, cache quente, 4 núcleos, mediana de 9 rodadas.
Grupos de 2 arquivos agora são comparados direto (cada arquivo lido uma vez) em vez de hash dos dois e depois comparação.

| | Antes | Depois |
|---|---:|---:|
| Busca de duplicados | 300 ms | 120 ms |

Testado e descartado: paralelizar entre grupos de tamanho (125 → 120 ms, dentro do ruído com cache quente).

### Medidos e sem ganho a buscar (100 mil arquivos, cache quente, 4 núcleos, mediana de 9)

| Caminho | Resultado | Por quê parar |
|---|---:|---|
| Busca recursiva (`search`), 20 mil achados | 91–135 ms | ~1 µs por arquivo, variância (±25%) maior que qualquer ganho de alocação |
| Tamanho de pasta (`du::dir_size`) | 107–118 ms | `du -sb` leva 176 ms na mesma pasta |

## Cópia e exclusão paralelas (`arbor-bench copy`)

> **Não reproduzido em 6/12/2026:** em ext4 o `cp -r` copiou mais rápido que o arbor (109 ms contra 138 ms); ver a reexecução no fim deste arquivo. A tabela abaixo vale só para o ambiente em que foi medida.

10 mil arquivos de 4 KB em 100 pastas, 4 núcleos, Linux (overlayfs), mediana de 5. A árvore é planejada uma vez e os
arquivos são copiados em paralelo, alternando entre pastas; arquivos até 8 MiB vão numa chamada só ao kernel (sem `fsync`).

| | `cp -r` / `rm -rf` | arbor |
|---|---:|---:|
| Copiar | 1866 ms | 668 ms |
| Apagar | 99 ms | 54 ms |

Medido numa máquina só, sem disco NVMe; o ganho depende da latência por arquivo do sistema de arquivos.

## Detector de travada e teste de velocidade

* `ARBOR_TRACE_STALL=1` (ou um número de ms): um relógio de 10 ms entrega uma mensagem à thread da interface; o atraso
  dela é o tempo que a thread ficou presa. Cada bloqueio acima do limite (padrão 50 ms) vai para o stderr.
  Desligado, não custa nada. Use com `F12` para provar fluidez em GPU real.
* Paleta: **Teste de velocidade desta pasta** lista, ordena e filtra a pasta aberta e mostra os tempos na tela.

## Cópia segura: diário, retomar, conferir, limitar

Em `settings` (`~/.config/arbor/settings`), pela paleta:

| Comando | Chave | Efeito |
|---|---|---|
| Conferir cópias byte a byte | `copy_verify=true` | relê origem e cópia antes de dar o nome final; falha apaga o `.arbor-part` |
| Limite de velocidade da cópia | `copy_limit_mbps=10\|50\|100\|0` | teto do total entre todas as threads |
| Retomar cópia interrompida | | continua do diário em `~/.config/arbor/jobs/` |

Cópias com 50 arquivos ou mais (ou um arquivo de 64 MiB ou mais) gravam antes do 1º byte um diário (`crc32<TAB>tipo<TAB>campos`,
sincronizado no disco) com o plano e vão marcando os arquivos prontos. O diário é apagado quando a cópia acaba, com
sucesso, erro ou cancelamento: só uma queda o deixa. Linha com soma errada, e tudo depois dela, é ignorada. Ao abrir, o
arbor avisa que há uma cópia interrompida. Retomar mantém as decisões de conflito e só copia o que não tem o nome final.

## Reexecução de 6/12/2026 (v0.42.0)

Linux, 4 núcleos (Xeon 2,3 GHz, VM de nuvem), binários `--release`, `/tmp` em ext4, cache quente.
Sem GPU: nada aqui mede quadros.

| Comando | Resultado |
|---|---|
| `arbor-bench suite /tmp/bench-100k` (4 execuções) | 1º quadro 0,28–0,51 ms · pasta completa 91–118 ms · reordenar 13–16 ms · filtro 0,99–1,24 ms · lista 18,9 MB |
| `arbor-bench dupes` | mediana 122 ms (mín. 111, máx. 131), antes 120 ms: sem mudança |
| `arbor-bench churn /tmp/bench-100k 4` | 250 ms fixos: 11 leituras, 78 % de 1 núcleo · espera 4× a leitura: 8 leituras, 62 % |
| `arbor-bench copy` (10 mil × 4 KB) | arbor 138 ms copiar / 39 ms apagar · `cp -r` 109 ms / `rm -rf` 72 ms |
| `scripts/bench-compare.sh` (2 execuções) | arbor 113–140 ms · fd 103–116 ms · find 227–232 ms · `ls -l --sort=version` 547–556 ms · eza 882–928 ms; filtro: arbor 12–16 ms, fzf 29 ms |

A cópia **não reproduziu** o ganho da tabela acima (668 ms contra 1866 ms do `cp -r`): nesta máquina o `cp -r` copiou mais
rápido que o arbor, e só a exclusão ficou à frente. O resultado depende do sistema de arquivos, então o ganho de cópia
paralela não deve ser citado sem medir no disco de destino. O workflow `bench` mede a árvore no CI.

## Filtro fuzzy por consulta (`arbor-bench filter-times`)

`arbor-bench filter-times <pasta>`: mediana de 9 rodadas do ranking completo sobre os nomes de uma pasta com 100.064 itens
(4 núcleos, Linux, 8/12/2026). Mede cinco consultas de formatos diferentes.

| Consulta | Tempo |
|---|---:|
| `img` | 2,29 ms |
| `rep 20` | 1,64 ms |
| `doc pdf` | 1,95 ms |
| `^a` | 1,28 ms |
| `zzz` (sem resultado) | 1,54 ms |

Todas ficam abaixo de um quadro a 120 Hz (8 ms), com a lista inteira ranqueada por pontuação.

## Interface com itens selecionados (`scripts/bench-ui-thread.py`)

CPU da thread da interface por evento numa pasta de 100.064 itens (4 núcleos, Linux, Xvfb com llvmpipe, 28/12/2026).
Cada quadro varria a pasta inteira para somar o tamanho dos selecionados; agora a soma só é refeita quando a seleção,
a lista ou o filtro mudam.

| Cenário | 0.59.5 | Agora |
|---|---:|---:|
| Mouse sobre a lista, nada selecionado | 1,4 ms | 1,5 ms |
| Mouse sobre a lista, 1 selecionado | 8,9 ms | 1,5 ms |
| Mouse sobre a lista, tudo selecionado | 12,2 ms | 1,5 ms |
| Setas | 16,7 ms | 2,5 ms |
| Rolagem, 1 selecionado | 11,0 ms | 2,2 ms |
