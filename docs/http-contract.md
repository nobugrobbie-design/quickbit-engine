# Contrato HTTP

Base local: `http://127.0.0.1:8080`. Todas as rotas de dados ficam em `/v1` e
exigem a chave do tenant.

## Autenticação

Envie uma das opções:

```http
X-API-Key: qb_demo
```

```http
Authorization: Bearer qb_demo
```

A chave identifica o tenant e, portanto, o `ScopeId`. Não existe parâmetro de
escopo no corpo ou na URL: um tenant nunca lê dados de outro.

## Erros

Formato único:

```json
{ "error": "missing or invalid API key" }
```

| Status | Quando |
|---|---|
| `400` | corpo inválido ou mensagem de chat vazia |
| `401` | chave ausente/incorreta |
| `404` | sinal ou decisão inexistente no escopo |
| `500` | falha de storage ou engine |

## Rotas públicas

| Método | Rota | Descrição |
|---|---|---|
| `GET` | `/` | redireciona para `/demo` |
| `GET` | `/health` | status, versão, store (`memory`/`postgres`), LLM e uptime |
| `GET` | `/demo` | página de demonstração (aceita `?key=`) |
| `GET` | `/widget.js` | widget embutível |
| `GET` | `/widget.css` | estilos do widget |

## Rotas autenticadas

### `GET /v1/me`

```json
{
  "scope": "demo",
  "name": "QuickBit Demo",
  "widget": { "enabled": true, "theme": {}, "texts": {} }
}
```

### `POST /v1/signals`

```json
{
  "content": "The checkout page is broken",
  "source": "api",
  "metadata": {},
  "id": "opcional-uuid",
  "received_at": "2026-01-01T00:00:00Z"
}
```

Resposta:

```json
{
  "accepted": true,
  "signal": { "id": "…", "valid": true, "category": "…", "signal_type": "…" },
  "decision": { "id": "…", "rank": 1, "score": 0.82, "priority": "high" }
}
```

Sinais inválidos (texto curto/longo) são persistidos com `valid: false` e
`validation_errors`; a resposta vem com `accepted: false` e `decision: null`.

### `GET /v1/signals?limit=50&offset=0`

`limit` é limitado a `1..500`. Retorna `{ "total": N, "signals": [...] }`.

### `GET /v1/signals/{id}`

Retorna o `Signal` completo ou `404`.

### `GET /v1/intelligence`

Retorna o `IntelligenceState`:

```json
{
  "clusters": [],
  "cases": [],
  "insights": [],
  "recommendations": [],
  "decisions": [],
  "snapshot": {},
  "events": [],
  "memories": []
}
```

As decisões vêm ranqueadas. Cada decisão contém a recommendation, o insight, o
case e o cluster aninhados, além de `root_cause`, `narrative` (JSON
determinístico com `source: "deterministic"`), `rationale` e `evidence`.

### `GET /v1/snapshot`

```json
{ "snapshot": { "total_signals": 1, "total_decisions": 1, "decisions": [], "trends": [] } }
```

### `POST /v1/refresh`

Reconstrói a inteligência a partir dos sinais e retorna `{ "snapshot": {...} }`.

### `POST /v1/decisions/{id}/outcome`

```json
{ "solved": true, "outcome": "fixed in release 1.2" }
```

Resposta:

```json
{ "memory": { "attempts": 1, "successes": 1, "success_rate": 1.0, "confidence": 0.5 } }
```

O outcome é salvo na memória do escopo e, quando há Postgres, também em
`qb_decision_outcomes`. `404` se a decisão não existir no escopo atual.

### `GET /v1/outcomes?limit=50`

Histórico durável, mais recente primeiro. Sem Postgres retorna
`{ "outcomes": [] }`.

```json
{
  "outcomes": [
    {
      "id": "…",
      "decision_id": "…",
      "problem_key": "Checkout is broken",
      "action": "Fix the checkout flow",
      "solved": true,
      "outcome": "fixed in release 1.2",
      "created_at": "2026-01-01T00:00:00Z"
    }
  ]
}
```

## Rotas do widget

### `POST /v1/widget/verify`

```json
{ "url": "https://example.com/pricing" }
```

```json
{
  "ok": true,
  "tenant": { "scope": "demo", "name": "QuickBit Demo" },
  "widget": { "enabled": true, "theme": {}, "texts": {} }
}
```

### `POST /v1/widget/events`

```json
{
  "events": [
    {
      "type": "error",
      "data": { "message": "boom", "filename": "app.js", "lineno": 12 },
      "url": "https://example.com/pricing",
      "timestamp": 1767225600000
    }
  ],
  "session_id": "s-1",
  "anonymous_id": "a-1",
  "url": "https://example.com/pricing"
}
```

Tipos aceitos: `error`, `fetch_error`, `network_error`, `rage_click`,
`unresponsive_click`, `mouse_shake`, `text_feedback`, `idle`. Qualquer outro
tipo é contado em `rejected`.

```json
{
  "accepted": [{ "type": "error", "signal_id": "…", "accepted": true }],
  "rejected": 0,
  "decision": { "id": "…", "priority": "high" },
  "widget": {
    "show_iris": true,
    "mode": "mascot",
    "expression": "concerned",
    "message": "Something went wrong. Want to tell us more?",
    "options": ["Tell us what happened", "Not now"],
    "duration_ms": 0
  }
}
```

Erros repetidos são deduplicados por assinatura (`message|filename|line`) até
10 vezes em 24 horas. `text_feedback` responde com toast de agradecimento.

### `POST /v1/widget/chat`

```json
{
  "message": "The invoice export is broken",
  "history": [{ "role": "user", "content": "hi" }],
  "context": {},
  "session_id": "s-1",
  "anonymous_id": "a-1"
}
```

```json
{
  "reply": "Thanks — I recorded your message. A teammate can follow up.",
  "signal_id": "…",
  "decision": { "id": "…" }
}
```

A mensagem sempre vira um sinal. Com LLM configurado, a resposta vem do modelo
em JSON estrito (`{"reply": "..."}`); sem LLM, vem de `widget.texts.chat_thanks`.

## CORS

O servidor libera a origem se qualquer tenant tiver `allowed_origins` com `*`
ou com a origem exata. Métodos e headers são liberados; a autenticação continua
obrigatória.
