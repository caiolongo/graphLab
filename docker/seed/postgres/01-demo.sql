-- Banco de demonstração para desenvolvimento e testes de integração.
-- demo_owner: dono das tabelas (pode escrever; o app deve avisar).
-- demo_reader: só SELECT (o usuário recomendado para o app).

CREATE ROLE demo_owner LOGIN PASSWORD 'demo_owner';
CREATE ROLE demo_reader LOGIN PASSWORD 'demo_reader';

GRANT CONNECT ON DATABASE graphlab_demo TO demo_owner, demo_reader;
GRANT USAGE, CREATE ON SCHEMA public TO demo_owner;
GRANT USAGE ON SCHEMA public TO demo_reader;
ALTER DEFAULT PRIVILEGES FOR ROLE demo_owner IN SCHEMA public GRANT SELECT ON TABLES TO demo_reader;

SET ROLE demo_owner;

CREATE TABLE clientes (
  id     serial PRIMARY KEY,
  nome   text NOT NULL,
  cidade text NOT NULL
);

INSERT INTO clientes (nome, cidade)
SELECT 'Cliente ' || i,
       (ARRAY['São Paulo', 'Rio de Janeiro', 'Belo Horizonte', 'Curitiba', 'Recife'])[1 + i % 5]
FROM generate_series(1, 40) AS i;

CREATE TABLE vendas (
  id         serial PRIMARY KEY,
  cliente_id integer NOT NULL REFERENCES clientes(id),
  cliente    text NOT NULL,
  total      numeric(12, 2) NOT NULL,
  pago       boolean NOT NULL,
  criado_em  timestamptz NOT NULL,
  extra      jsonb NOT NULL DEFAULT '{}'
);

INSERT INTO vendas (cliente_id, cliente, total, pago, criado_em, extra)
SELECT c.id,
       c.nome,
       round((50 + random() * 950)::numeric, 2),
       random() > 0.2,
       now() - (i || ' hours')::interval * 7,
       jsonb_build_object('canal', (ARRAY['loja', 'site', 'app'])[1 + i % 3])
FROM generate_series(1, 1500) AS i
JOIN clientes c ON c.id = 1 + i % 40;

RESET ROLE;
