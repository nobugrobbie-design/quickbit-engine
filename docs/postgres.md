# Postgres

O adapter `quickbit-engine-postgres` guarda sinais normalizados, a inteligência
derivada por escopo e o histórico de outcomes. As migrations são embutidas no
binário; o servidor aplica tudo no boot.

## Subir localmente

```bash
docker run --rm -d \
  --name quickbit-postgres \
  -e POSTGRES_USER=quickbit \
  -e POSTGRES_PASSWORD=quickbit \
  -e POSTGRES_DB=quickbit \
  -p 5432:5432 \
  postgres:16
```

```bash
export DATABASE_URL=postgres://quickbit:quickbit@localhost:5432/quickbit
cargo run -p quickbit-engine-server
```

Sem `DATABASE_URL`, o servidor usa `MemoryStore` e avisa no log. Com a variável,
ele conecta, roda as migrations e passa a usar `PgStore`.

## Schema

### `qb_signals`

| Coluna | Tipo | Nota |
|---|---|---|
| `scope_id` | `TEXT` | escopo opaco; parte da PK |
| `id` | `UUID` | id do sinal; parte da PK |
| `data` | `JSONB` | `Signal` completo |
| `created_at` | `TIMESTAMPTZ` | criação |
| `seq` | `BIGSERIAL` | ordem de inserção por escopo |

PK composta `(scope_id, id)`; índice `(scope_id, seq)` para listagens estáveis.

### `qb_intelligence`

| Coluna | Tipo | Nota |
|---|---|---|
| `scope_id` | `TEXT` | PK |
| `data` | `JSONB` | `IntelligenceState` completo |
| `updated_at` | `TIMESTAMPTZ` | última reconstrução |

A inteligência é reconstruída a partir dos sinais e regravada atomicamente como
um documento por escopo. Isso mantém o caminho de escrita simples e permite ler
o estado inteiro com uma query. Operadores JSONB continuam disponíveis para
consultas internas.

### `qb_decision_outcomes`

| Coluna | Tipo | Nota |
|---|---|---|
| `id` | `UUID` | PK |
| `scope_id` | `TEXT` | escopo |
| `decision_id` | `UUID` | decisão avaliada |
| `problem_key` | `TEXT` | título do cluster/problema |
| `action` | `TEXT` | ação recomendada |
| `solved` | `BOOLEAN` | resultado |
| `outcome` | `TEXT` | observação opcional |
| `created_at` | `TIMESTAMPTZ` | criação |

As decisões são recriadas a cada rebuild; esta tabela é o registro durável para
histórico e aprendizado. Índices por `(scope_id, created_at DESC)` e
`(scope_id, problem_key)`.

## Consultas úteis

```sql
-- últimos sinais de um tenant
SELECT data->>'content', created_at
FROM qb_signals
WHERE scope_id = 'acme'
ORDER BY seq DESC
LIMIT 20;

-- decisões atuais
SELECT data->'decisions'
FROM qb_intelligence
WHERE scope_id = 'acme';

-- taxa de sucesso por problema
SELECT problem_key,
       COUNT(*) AS attempts,
       AVG(solved::int)::numeric(4,2) AS success_rate
FROM qb_decision_outcomes
WHERE scope_id = 'acme'
GROUP BY problem_key
ORDER BY attempts DESC;
```

## Migrations

- Ficam em `crates/quickbit-engine-postgres/migrations/`.
- São embutidas com `sqlx::migrate!` e aplicadas por `PgStore::migrate()`.
- Nunca edite uma migration já aplicada: adicione um novo arquivo
  `000N_descricao.sql`.
- O servidor chama `migrate()` no boot; é seguro rodar em cada instância.
- Para criar o banco do zero, basta definir `DATABASE_URL` e iniciar o servidor.

## Operação

- Faça backup lógico (`pg_dump`) ou use PITR do provedor.
- Sinais crescem com o tráfego; defina retenção/particionamento por
  `created_at` quando necessário.
- A inteligência é derivada e pode ser reconstruída com `POST /v1/refresh` ou
  apagando a linha de `qb_intelligence` e reiniciando com os sinais intactos.
- O histórico de outcomes não é reconstruível; trate como dado de negócio.
- Conexões: o pool usa no máximo 10 conexões por processo.
