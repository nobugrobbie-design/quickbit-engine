# QuickBit Engine

Reescrita incremental do QuickBit em Rust. O objetivo central é uma **engine
independente**: ela não conhece HTTP, banco, autenticação, workspaces, nem o
QuickBit Live. Qualquer projeto Rust pode embutir a engine; qualquer site pode
rodar o servidor standalone com o widget.

## Princípios

1. **A engine não depende de API.** O núcleo recebe `Signal` + `ScopeId` e
   devolve inteligência. LLM, embeddings, storage, clock e IDs são portas
   (traits), não dependências fixas.
2. **Offline por padrão.** Sem LLM, sem modelo e sem rede, a engine funciona
   com regras determinísticas e um embedding de hash. Qualidade menor, porém
   executável em qualquer lugar.
3. **Multi-tenant por escopo.** Toda leitura/escrita é isolada por `ScopeId`
   opaco. O host decide se o escopo é projeto, workspace, site ou cliente.
4. **Migração sem quebrar.** O Python continua rodando. Cada peça só é
   substituída quando os testes de paridade passam.
5. **Regra de dependência.** `quickbit-engine` não pode depender de
   `actix-web`, `sqlx`, `reqwest` ou qualquer crate de host.
6. **Decisão determinística.** Scores, ranking, evidência e narrativa são
   reproduzíveis. O LLM é opcional e só complementa chat/narrativa.

## Crates

| Crate | Papel |
|---|---|
| `quickbit-engine` | Núcleo puro: domínio, portas, regras e pipeline de inteligência |
| `quickbit-engine-memory` | `SignalStore` + `IntelligenceStore` em memória (zero config) |
| `quickbit-engine-offline` | Embedding hash, detecção de idioma, LLM no-op, clock/IDs determinísticos |
| `quickbit-engine-postgres` | Storage Postgres com migrations embutidas |
| `quickbit-engine-llm` | Adapter OpenAI-compatible opcional |
| `quickbit-engine-server` | Servidor standalone (actix-web) + widget |

## Quickstart (engine offline)

```rust
use std::sync::Arc;
use quickbit_engine::{Engine, ScopeId, SignalInput};
use quickbit_engine_memory::MemoryStore;
use quickbit_engine_offline::{HashEmbedding, WhatlangDetector};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let engine = Engine::builder()
        .store(Arc::new(MemoryStore::new()))
        .embedder(Arc::new(HashEmbedding::default()))
        .language_detector(Arc::new(WhatlangDetector))
        .build()?;

    let scope = ScopeId::new("my-project");
    let outcome = engine
        .ingest(&scope, SignalInput::new("Checkout is broken"))
        .await?;

    let intelligence = engine.intelligence(&scope).await?;
    println!("{} decisions", intelligence.decisions.len());
    println!("{} {:?}", outcome.signal.signal_type.as_str(), outcome.signal.category);
    Ok(())
}
```

## Servidor standalone

```bash
cargo run -p quickbit-engine-server
# demo: http://127.0.0.1:8080/demo (chave pública: qb_demo_widget)
```

Sem configuração, o servidor usa o tenant demo e o storage em memória. Para
uso standalone, defina `QUICKBIT_TENANTS` e `DATABASE_URL` — veja
[`docs/standalone-server.md`](docs/standalone-server.md).
Para resolver projetos e chaves da QuickBit Live, configure
`QUICKBIT_LIVE_API_URL`; veja a seção QuickBit Live no mesmo guia.

```bash
curl -s http://127.0.0.1:8080/v1/signals \
  -H 'X-QuickBit-Server-Key: qb_demo_server' \
  -H 'Content-Type: application/json' \
  -d '{"content":"The checkout page is broken"}'
```

## Comandos

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
./scripts/check-boundary.sh
```

## Documentação

- [`docs/architecture.md`](docs/architecture.md) — regra de dependência e pipeline
- [`docs/engine-embedding.md`](docs/engine-embedding.md) — embedding offline
- [`docs/http-contract.md`](docs/http-contract.md) — contrato HTTP
- [`docs/standalone-server.md`](docs/standalone-server.md) — configuração e deploy
- [`docs/widget-integration.md`](docs/widget-integration.md) — widget embutido
- [`docs/postgres.md`](docs/postgres.md) — schema e migrations

## Status

- [x] Workspace + engine core + portas
- [x] Regras determinísticas offline (enriquecimento v2)
- [x] Embedding hash offline
- [x] Storage em memória + testes
- [x] Clusterização / casos / insights / recomendações / decisões
- [x] Snapshot, eventos e memórias aprendidas
- [x] Servidor standalone + contrato novo + widget
- [x] Adapter Postgres + migrations
- [x] LLM opcional (chat/narrativa)
- [x] Resolução dinâmica de projetos via QuickBit Live API
- [ ] Testes de paridade com a engine Python
