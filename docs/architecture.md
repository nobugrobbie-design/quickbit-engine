te# Arquitetura

## Regra de dependência

```
┌──────────────────────────────────────────────────────────────────┐
│ Hosts                                                            │
│  quickbit-engine-server   quickbit-live-api   seu app Rust       │
└───────────────┬───────────────────┬──────────────────┬───────────┘
                │                   │                  │
                ▼                   ▼                  ▼
┌──────────────────────────────────────────────────────────────────┐
│ quickbit-engine (núcleo puro)                                    │
│  domínio · portas · regras · pipeline de inteligência            │
│  SEM actix-web · SEM sqlx · SEM reqwest · SEM auth               │
└──────────────────────────────────────────────────────────────────┘
                ▲                   ▲                  ▲
                │                   │                  │
     ┌──────────┴─────┐   ┌─────────┴──────┐  ┌────────┴─────────┐
     │ memory adapter │   │ offline adapters│  │ postgres · LLM  │
     └────────────────┘   └────────────────┘  └──────────────────┘
```

O núcleo não importa nenhum adapter. Os adapters importam o núcleo. Isso é
verificado por `scripts/check-boundary.sh` e deve rodar no CI.

## Portas

| Porta | Responsabilidade | Adapter offline |
|---|---|---|
| `SignalStore` | persistir e ler sinais por escopo | `MemoryStore` / `PgStore` |
| `IntelligenceStore` | carregar e salvar a inteligência derivada por escopo | `MemoryStore` / `PgStore` |
| `EmbeddingProvider` | transformar texto em vetor | `HashEmbedding` |
| `LlmProvider` | complementar linguagem ambígua | `NoopLlm` / `OpenAiCompatibleLlm` |
| `LanguageDetector` | detectar idioma | `WhatlangDetector` |
| `Clock` | tempo injetável | `FixedClock` / `SystemClock` |
| `IdGenerator` | IDs injetáveis | `SequentialIds` / `UuidGenerator` |

`Store` combina `SignalStore + IntelligenceStore`; o host escolhe a
implementação e a engine só enxerga `Arc<dyn Store>`.

## Escopo

`ScopeId` é uma string opaca. A engine nunca interpreta o valor. Um host pode
mapear:

- QuickBit Live → `project_id`
- site standalone → domínio ou chave de projeto
- biblioteca embutida → qualquer identificador do chamador

Todas as operações são isoladas por escopo. Não existe estado global mutável.

## Pipeline de ingestão

```
SignalInput
  → normalize      (lowercase, whitespace, pontuação repetida)
  → validate       (3..5000 chars; sinal inválido é persistido com erros)
  → rules enrich   (coarse + detailed, 100% determinístico)
  → embed          (provider injetado; hash offline por padrão)
  → store.save
  → rebuild intelligence
```

`ingest_many` aplica o lote inteiro e faz um único rebuild. O LLM é opcional e
nunca substitui fatos técnicos determinísticos.

## Pipeline de inteligência

```
sinais válidos
  → clusters        (cosine + categoria/failure_mode/signal_type/intent)
  → cases           (métricas, layers, padrão, correlação, hipóteses)
  → insights        (score breakdown + confiança + urgência)
  → recommendations (ação, evidência, predição, esforço/risco)
  → decisions       (ranking, prioridade, root cause, narrativa)
  → snapshot        (contadores, trends e patterns)
```

- O threshold de similaridade é configurável. O default da engine é `0.72`
  para paridade com o Python; o servidor standalone usa `0.35` porque o
  `HashEmbedding` tem escala diferente.
- IDs são preservados entre rebuilds: cluster por overlap de sinais, case por
  cluster, insight por case, recommendation por insight, decision por
  recommendation. Apenas `version` avança.
- Eventos são deduplicados por `(entity_id, version)` e limitados a 100.
- Memórias aprendidas via `record_outcome` sobrevivem aos rebuilds.

## Persistência

| Adapter | Sinais | Inteligência | Outcomes |
|---|---|---|---|
| `MemoryStore` | `HashMap` por escopo | documento em memória | memórias derivadas |
| `PgStore` | `qb_signals` normalizado | `qb_intelligence` JSONB | `qb_decision_outcomes` |

No Postgres, a inteligência é reconstruída a partir dos sinais e gravada como
um documento JSONB por escopo. O histórico de outcomes fica em tabela própria,
pois é a fonte durável para aprendizado e auditoria.

## Papel do LLM

O LLM é usado apenas para chat do widget e, futuramente, narrativa. Scores,
ranking, evidência, root cause e ações continuam determinísticos. Quando não há
LLM configurado, o servidor responde com os textos do tenant e a engine segue
funcionando normalmente.

## Integração com QuickBit Live

A API de controle é mantida separadamente em `robbienobug/quickbit-live-api`.
O servidor standalone pode resolver projetos e credenciais por HTTP sem
adicionar dependências da API ao núcleo; `quickbit-engine` continua sem HTTP,
autenticação ou lógica de workspaces. O widget standalone cobre feedback,
erros de página e chat.

Os testes de paridade com a engine Python continuam pendentes.

## Organização dos módulos

Os arquivos grandes foram quebrados por responsabilidade. O orquestrador não
contém regra de negócio; cada etapa e cada adapter tem seu próprio módulo.

```
crates/quickbit-engine/src/
  intelligence/
    mod.rs            orquestração do rebuild
    clustering.rs     clusters e similaridade lexical
    case.rs           métricas, camadas e padrão do caso
    correlation.rs    correlação temporal/operacional
    agreements.rs     concordância entre sinais
    relationships.rs  relações par a par e hipóteses
    titles.rs         títulos de cluster/caso/evento
    evidence.rs       evidências
    insight.rs        insight e confiança
    recommendation.rs predição e recomendação
    decision.rs       score, prioridade e ranking
    snapshot.rs       snapshot, trends e eventos
    scoring.rs        funções de score compartilhadas
    util.rs           helpers sem decisão de domínio
  enrichment/rules/
    mod.rs            orquestração do enricher
    lexicon/          dados (coarse/detailed)
    matchers.rs       regex compiladas e matching
    technical.rs      detecção técnica
    quality.rs        severidade, keywords e confiança
    impact.rs         impacto no usuário e no negócio

crates/quickbit-engine-server/src/
  api/                handlers por recurso
  widget/             eventos, ação, decisão e chat
  config/             tenant, registry e widget settings
```

Regra prática: arquivos de lógica devem ficar abaixo de ~300 linhas. Tabelas de
dados (léxicos) e testes podem ser maiores, pois não concentram fluxo de
controle. O `static/widget.js` continua sendo um único arquivo por decisão de
deploy: ele precisa funcionar com uma única tag `<script>` e sem bundler no
site hospedeiro.
