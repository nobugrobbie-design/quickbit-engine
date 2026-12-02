# Usar a engine como biblioteca

A engine é uma crate comum: sem servidor, sem banco obrigatório, sem variáveis
de ambiente. Você injeta o que quiser.

## 1. Dependências

```toml
[dependencies]
quickbit-engine = { path = "../quickbit_live_rust_api/crates/quickbit-engine" }
quickbit-engine-memory = { path = "../quickbit_live_rust_api/crates/quickbit-engine-memory" }
quickbit-engine-offline = { path = "../quickbit_live_rust_api/crates/quickbit-engine-offline" }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

Quando as crates forem publicadas, troque `path` pela versão.

## 2. Montar a engine

```rust
use std::sync::Arc;
use quickbit_engine::Engine;
use quickbit_engine_memory::MemoryStore;
use quickbit_engine_offline::{HashEmbedding, WhatlangDetector};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let engine = Engine::builder()
        .store(Arc::new(MemoryStore::new()))
        .embedder(Arc::new(HashEmbedding::default()))
        .language_detector(Arc::new(WhatlangDetector))
        .build()?;

    Ok(())
}
```

## 3. Ingerir

```rust
use std::sync::Arc;
use quickbit_engine::{Engine, ScopeId, SignalInput, SignalSource};
use quickbit_engine_memory::MemoryStore;
use quickbit_engine_offline::{HashEmbedding, WhatlangDetector};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let engine = Engine::builder()
        .store(Arc::new(MemoryStore::new()))
        .embedder(Arc::new(HashEmbedding::default()))
        .language_detector(Arc::new(WhatlangDetector))
        .build()?;

    let scope = ScopeId::new("tenant-42");

    let outcome = engine
        .ingest(
            &scope,
            SignalInput::new("Payment fails with a 500 error")
                .with_source(SignalSource::Support),
        )
        .await?;

    assert!(outcome.accepted);
    println!("categoria: {:?}", outcome.signal.category);
    println!("severidade: {:?}", outcome.signal.severity);
    println!("embedding: {} dimensões", outcome.signal.embedding.len());

    Ok(())
}
```

## 4. Trocar adapters

O host escolhe o que injetar:

| Necessidade | Adapter |
|---|---|
| rodar offline / testes / demo | `HashEmbedding` + `WhatlangDetector` + `NoopLlm` |
| embeddings reais | implemente `EmbeddingProvider` chamando seu modelo/sidecar |
| LLM | implemente `LlmProvider` (OpenAI-compatible, Ollama, etc.) |
| persistência | implemente `SignalStore` (Postgres, SQLite, arquivo, etc.) |

Exemplo de porta de embedding:

```rust
use async_trait::async_trait;
use quickbit_engine::error::ProviderError;
use quickbit_engine::ports::EmbeddingProvider;

struct MyEmbedder;

#[async_trait]
impl EmbeddingProvider for MyEmbedder {
    async fn embed(&self, text: &str) -> Result<Vec<f32>, ProviderError> {
        let _ = text;
        Ok(vec![0.0; 384])
    }

    fn dimensions(&self) -> usize {
        384
    }
}
```

## 5. Garantias

- Nenhum acesso de rede é feito pela engine.
- Nenhuma variável de ambiente é lida pelo núcleo.
- Nenhum estado global mutável.
- IDs e tempo são injetáveis, então testes e replays são determinísticos.
