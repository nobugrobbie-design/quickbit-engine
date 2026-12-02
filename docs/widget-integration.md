# Integração do widget

O widget é um script único servido pelo próprio servidor. Ele usa Shadow DOM,
não colide com o CSS da página e envia feedback/telemetria para o escopo do
projeto associado à chave pública.

## Instalação

```html
<script
  src="https://quickbit.example.com/widget.js"
  data-widget-key="qb_pub_..."
  data-api-url="https://quickbit.example.com"
  data-position="right"
></script>
```

| Atributo | Obrigatório | Default | Descrição |
|---|---|---|---|
| `data-widget-key` | sim | — | credencial pública do widget |
| `data-api-url` | não | origem do script | base do servidor |
| `data-position` | não | `right` | `right` ou `left` (o tema do tenant vence) |

O script pode ficar no `<head>` ou antes de `</body>`. Com QuickBit Live
habilitado na engine, `POST /v1/widget/verify` confere a chave e a Origin
configurada para o projeto antes de montar a interface.

## O que ele captura

| Evento | Gatilho |
|---|---|
| `error` | `window.onerror` (mensagem, arquivo, linha, coluna, stack) |
| `error` | `unhandledrejection` (promise rejeitada sem tratamento) |
| `rage_click` | 3 cliques no mesmo elemento em até 1,2 s |
| `mouse_shake` | 6 mudanças de direção do mouse em até 700 ms |
| `text_feedback` | texto enviado pelo formulário do widget |

O servidor também aceita `fetch_error`/`network_error`, `unresponsive_click` e
`idle` para integrações que queiram enviá-los manualmente via
`POST /v1/widget/events`. Telemetria desconhecida (scroll, mousemove, etc.) é
descartada antes de chegar à engine.

## Comportamento

- A fila fica em `localStorage` (`quickbit_queue`, últimos 50 eventos) e é
  enviada em lotes de até 20, 1,2 s após o primeiro evento.
- Se o envio falhar, os eventos permanecem na fila e há retry após 5 s.
- `anonymous_id` fica em `localStorage`; `session_id` fica em `sessionStorage`.
- Erros repetidos são deduplicados no servidor por `message|filename|line` até
  10 vezes em 24 h.
- Quando chega um erro de página, o servidor responde com
  `widget.show_iris: true` e o widget mostra a mensagem/opções configuradas.
- Feedback de texto mostra um toast de agradecimento.
- O widget não usa cookies e não envia o conteúdo de inputs que não sejam o
  próprio formulário.

## Aparência e textos

Tudo vem do tenant (`GET /v1/me` ou `/v1/widget/verify`):

```json
{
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
```

Para esconder o launcher e abrir o painel por conta própria, use
`show_launcher: false`. O painel continua acessível pelo host do widget.

## Chat

O widget atual expõe o formulário de feedback. O endpoint de chat está pronto
para integrações que queiram uma conversa:

```js
fetch('https://quickbit.example.com/v1/widget/chat', {
  method: 'POST',
  headers: {
    'Content-Type': 'application/json',
    'X-Widget-Key': 'qb_pub_...'
  },
  body: JSON.stringify({ message: 'The invoice export is broken' })
})
  .then((response) => response.json())
  .then((data) => console.log(data.reply, data.decision));
```

Sem LLM, a resposta é determinística. Com LLM, o modelo recebe o contexto das
principais decisões e devolve JSON estrito.

## Teste local

```bash
cargo run -p quickbit-engine-server
# abra http://127.0.0.1:8080/demo
```

A página de demo já injeta a chave do tenant demo e inclui botões para simular
erros, rage click e feedback.

## Troubleshooting

- **Nada aparece:** confira o console por `[QuickBit]`; a chave pode estar
  errada ou o tenant desabilitado.
- **CORS bloqueado:** adicione a origem exata em `allowed_origins` do tenant.
- **Eventos somem:** verifique `localStorage` desabilitado, rede e o status de
  `/v1/widget/events`; a fila é mantida para retry.
- **Widget duplicado:** o script só monta um host por página; não inclua duas
  cópias.
