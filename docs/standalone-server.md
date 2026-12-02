# Servidor standalone

O `quickbit-engine-server` expõe a engine por HTTP e serve o widget. Ele pode
usar tenants estáticos para self-hosting ou resolver projetos dinamicamente no
QuickBit Live.

## Rodar

```bash
cd quickbit_live_rust_api
cargo run -p quickbit-engine-server
```

Sem variáveis de ambiente:

- bind em `127.0.0.1:8080`;
- storage em memória (dados somem ao reiniciar);
- tenant demo `demo` com chave de servidor `qb_demo_server` e chave de widget
  `qb_demo_widget`;
- LLM desligado;
- threshold de clusterização `0.35` (embedding hash).

Abra `http://127.0.0.1:8080/demo`.

## Variáveis de ambiente

| Variável | Default | Descrição |
|---|---|---|
| `BIND` | `127.0.0.1:8080` | endereço `host:porta` |
| `DATABASE_URL` | — | se definida, usa Postgres e aplica migrations no boot |
| `QUICKBIT_TENANTS` | `tenants.json` | caminho do arquivo de tenants; se não existir, usa o tenant demo |
| `QUICKBIT_DEMO_SERVER_KEY` | `qb_demo_server` | chave de servidor do tenant demo |
| `QUICKBIT_DEMO_WIDGET_KEY` | `qb_demo_widget` | chave pública de widget do tenant demo |
| `QUICKBIT_LIVE_API_URL` | — | URL base da API QuickBit Live; ativa resolução dinâmica |
| `QUICKBIT_LIVE_API_CACHE_TTL_SECONDS` | `60` | cache de resolução, entre 1 e 300 segundos |
| `QUICKBIT_CLUSTERING_THRESHOLD` | `0.35` | similaridade mínima para agrupar sinais |
| `QUICKBIT_LLM_BASE_URL` | — | base OpenAI-compatible, ex. `https://api.openai.com/v1` |
| `QUICKBIT_LLM_API_KEY` | — | chave do provedor |
| `QUICKBIT_LLM_MODEL` | — | modelo, ex. `gpt-4o-mini` |
| `RUST_LOG` | `info,actix_web=info` | filtro de logs |

O LLM só é ativado quando as três variáveis `QUICKBIT_LLM_*` estão preenchidas.
Sem ele, chat e narrativa usam os textos determinísticos do tenant.

## Tenants

Crie `tenants.json` (ou aponte `QUICKBIT_TENANTS` para outro caminho):

```json
{
  "tenants": [
    {
      "scope": "acme",
      "name": "Acme",
      "api_key": "qb_srv_replace_me",
      "widget_key": "qb_pub_replace_me",
      "allowed_origins": ["https://app.acme.com", "https://acme.com"],
      "widget": {
        "enabled": true,
        "theme": {
          "accent": "#6d5efc",
          "position": "right",
          "show_launcher": true
        },
        "texts": {
          "title": "Acme Feedback",
          "subtitle": "Tell us what went wrong",
          "placeholder": "Describe what happened...",
          "send": "Send feedback",
          "thanks": "Thanks — we received your feedback.",
          "error_prompt": "Something went wrong. Want to tell us more?",
          "chat_thanks": "Thanks — I recorded your message.",
          "launcher": "Feedback"
        }
      }
    }
  ]
}
```

Regras validadas no boot: pelo menos um tenant, `scope` e `name` não vazios,
`api_key` e `widget_key` com 8+ caracteres, sem escopos ou chaves duplicados.
Também é aceito um array JSON puro de tenants.

Cada tenant mapeia chaves distintas para um escopo. `api_key` fica em chamadas
de servidor; `widget_key` pode ficar no navegador e é restrita por
`allowed_origins`.

### QuickBit Live

Defina `QUICKBIT_LIVE_API_URL` para ativar a resolução dinâmica. Nesse modo, o
servidor não carrega `QUICKBIT_TENANTS` nem cria o tenant demo:

- `X-Widget-Key: qb_pub_...` é validada por `POST /v1/widget/verify`, junto da
  Origin exata. O servidor só habilita CORS para rotas de widget e confirma a
  origem com a API antes de processar a requisição.
- `X-QuickBit-Server-Key: qb_srv_...` é validada por `POST /v1/server/resolve`.
  Também são aceitos `X-API-Key` e `Authorization: Bearer` para compatibilidade.
- Resoluções bem-sucedidas ficam em cache por 60 segundos por padrão
  (configurável entre 1 e 300). Uma rotação ou revogação passa a valer na
  engine depois que o cache expira. Se a API estiver indisponível e não houver
  resolução válida em cache, a engine responde `503`.

Configure o endereço alcançável pela rede da engine, por exemplo
`http://quickbit-live-api:8081` na mesma rede Docker. Não coloque `qb_srv_...`
no widget ou em código de navegador.

## Auth e CORS

- `X-API-Key: <chave>` ou `Authorization: Bearer <chave>`.
- Comparação em tempo constante.
- Em modo estático, CORS libera a origem se qualquer tenant tiver
  `allowed_origins` com `*` ou a origem exata. Em modo QuickBit Live, somente
  rotas de widget aceitam preflight de origens HTTP(S); a API Live faz a
  validação exata por projeto.

## Demo

`GET /demo` injeta a chave de widget do tenant de escopo `demo` na página. Se o
arquivo de tenants não tiver esse escopo, use `?key=<chave>`; em modo QuickBit
Live, passe a chave pública do projeto. Em produção, sirva sua própria página e
nunca exponha chaves `qb_srv_...` no HTML.

## Postgres

Com `DATABASE_URL` definida, o servidor conecta, aplica as migrations embutidas
e usa `PgStore` para sinais, inteligência e outcomes. Detalhes em
[`postgres.md`](postgres.md).

```bash
DATABASE_URL=postgres://quickbit:quickbit@localhost:5432/quickbit \
  cargo run -p quickbit-engine-server
```

## Threshold

O `HashEmbedding` produz vetores de escala diferente de um modelo real. Por isso
o servidor usa `0.35` por padrão. Ao plugar um embedding de produção, use
`0.72` para paridade com a engine Python:

```bash
QUICKBIT_CLUSTERING_THRESHOLD=0.72 cargo run -p quickbit-engine-server
```

## Checklist de produção

- [ ] `QUICKBIT_LIVE_API_URL` configurada para provisionamento dinâmico, ou
      `QUICKBIT_TENANTS` apontando para um arquivo com origens restritas (sem `*`).
- [ ] `DATABASE_URL` configurada e backup do banco.
- [ ] TLS terminado em um proxy reverso (o servidor fala HTTP simples).
- [ ] `BIND` restrito à interface interna quando atrás do proxy.
- [ ] `QUICKBIT_DEMO_KEY` trocada ou tenant demo removido.
- [ ] `RUST_LOG` ajustado e logs coletados.
- [ ] Limites de ingestão e retenção definidos no proxy/banco.
